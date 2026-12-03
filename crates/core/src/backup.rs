//! 백업: 선택 항목 → tar → zstd → (선택) age 암호화.

use crate::catalog::{brew_bin, is_generated, Item, BREWFILE_ID, SIGNING_ID};
use crate::manifest::{Manifest, ManifestItem, MANIFEST_NAME};
use anyhow::{Context, Result};
use age::secrecy::SecretString;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// 원본 경로 `p`(항목 원본 `abs` 아래)의 아카이브 안 경로: 항목 rel_path + 하위 경로.
fn arc_rel(item: &Item, abs: &Path, p: &Path) -> PathBuf {
    match p.strip_prefix(abs) {
        Ok(sub) if !sub.as_os_str().is_empty() => Path::new(item.rel_path).join(sub),
        _ => PathBuf::from(item.rel_path), // 항목 자신 (키체인은 원본 이름 대신 별도 이름)
    }
}

/// 백업에 넣을 항목인가: .DS_Store(Finder 메타데이터)와 사용자가 뺀 경로(아카이브 경로)는 제외.
fn keep(e: &walkdir::DirEntry, item: &Item, abs: &Path, exclude: &HashSet<PathBuf>) -> bool {
    e.file_name() != ".DS_Store" && !exclude.contains(&arc_rel(item, abs, e.path()))
}

/// 백업될 일반 파일 크기 합 (압축 전, `backup` 과 같은 제외 기준). 백업 전 확인용.
pub fn backup_size(home: &Path, items: &[Item], exclude: &HashSet<PathBuf>) -> u64 {
    items
        .iter()
        .flat_map(|i| {
            let abs = i.abs_path(home);
            WalkDir::new(&abs).follow_links(false).into_iter().filter_entry(move |e| keep(e, i, &abs, exclude))
        })
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

pub struct BackupOptions {
    pub output_dir: PathBuf,
    /// Some 이면 age 패스프레이즈로 암호화 (확장자 .tar.zst.age)
    pub passphrase: Option<SecretString>,
    /// 제외할 HOME 기준 상대 경로 (예: `.ssh/id_old`). 디렉터리면 하위 전체 제외.
    pub exclude: HashSet<PathBuf>,
}

pub struct BackupResult {
    pub path: PathBuf,
    pub file_count: usize,
    pub encrypted: bool,
    /// 읽을 수 없어 건너뛴 경로(권한 부족 등)와 사유
    pub skipped: Vec<Skipped>,
}

#[derive(Debug, Clone)]
pub struct Skipped {
    pub path: PathBuf,
    pub reason: String,
}

/// 백업 진행 단계 (UI 상태줄용). 생성 항목은 외부 명령·macOS 대화상자를 기다려 오래 걸릴 수 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// 생성 항목(Brewfile, 서명 인증서 .p12)을 만드는 중
    Generating(&'static str),
    /// 파일을 묶고 압축·암호화하는 중
    Archiving,
}

pub fn backup(home: &Path, items: &[Item], opts: &BackupOptions) -> Result<BackupResult> {
    backup_with_progress(home, items, opts, &|_| {})
}

/// `backup` 과 같고, 단계가 바뀔 때마다 `progress` 를 부른다 (백업 스레드에서).
pub fn backup_with_progress(home: &Path, items: &[Item], opts: &BackupOptions, progress: &dyn Fn(Step)) -> Result<BackupResult> {
    fs::create_dir_all(&opts.output_dir)?;
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let ext = if opts.passphrase.is_some() { "tar.zst.age" } else { "tar.zst" };
    let out_path = opts.output_dir.join(format!("macpack-{ts}.{ext}"));

    let file = File::create(&out_path).with_context(|| crate::i18n::trf(crate::i18n::M::CreateFailed, &[&out_path.display()]))?;
    // 비밀키가 들어갈 수 있으므로 결과 파일은 소유자만 읽기/쓰기
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&out_path, fs::Permissions::from_mode(0o600))?;
    }
    let buf = BufWriter::new(file);

    let mut skipped = Vec::new();
    // Brewfile 은 HOME 의 파일을 덮어쓰지 않도록 임시 폴더에 만들어 담는다.
    let gen_dir = items.iter().any(|i| is_generated(i.id)).then(|| make_generated(items, &mut skipped, progress));
    progress(Step::Archiving);
    let roots = Roots { home, gen_dir: gen_dir.as_deref() };
    let res: Result<usize> = match &opts.passphrase {
        Some(pw) => (|| -> Result<usize> {
            let enc = age::Encryptor::with_user_passphrase(pw.clone());
            let w = enc.wrap_output(buf)?;
            let (count, w) = write_tar_zst(&roots, items, &opts.exclude, w, &mut skipped)?;
            w.finish()?.flush()?;
            Ok(count)
        })(),
        None => (|| -> Result<usize> {
            let (count, mut w) = write_tar_zst(&roots, items, &opts.exclude, buf, &mut skipped)?;
            w.flush()?;
            Ok(count)
        })(),
    };
    if let Some(d) = &gen_dir {
        let _ = fs::remove_dir_all(d);
    }
    let count: usize = res?;

    Ok(BackupResult { path: out_path, file_count: count, encrypted: opts.passphrase.is_some(), skipped })
}

struct Roots<'a> {
    home: &'a Path,
    gen_dir: Option<&'a Path>,
}

/// 생성 항목들을 임시 폴더 아래 rel_path 에 만든다. 실패한 항목은 skipped 에 기록 (파일이 없으니 백업에서 빠짐).
fn make_generated(items: &[Item], skipped: &mut Vec<Skipped>, progress: &dyn Fn(Step)) -> PathBuf {
    // 호출마다 다른 폴더 (같은 프로세스에서 백업이 겹쳐도 서로 지우지 않게)
    static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("macpack-gen-{}-{seq}", std::process::id()));
    for i in items.iter().filter(|i| is_generated(i.id)) {
        progress(Step::Generating(i.id));
        let file = dir.join(i.rel_path);
        let r = fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string()).and_then(|_| generate(i.id, &file));
        if let Err(reason) = r {
            skipped.push(Skipped { path: PathBuf::from(i.rel_path), reason });
        }
    }
    dir
}

/// 생성 항목(`is_generated`)의 내용을 `file` 에 쓴다 (덮어씀).
pub fn generate(id: &str, file: &Path) -> std::result::Result<(), String> {
    match id {
        BREWFILE_ID => brew_dump(file),
        SIGNING_ID => export_identities(file),
        _ => Err(format!("not generated: {id}")),
    }
}

/// 로그인 키체인의 인증서+개인 키 전부를 .p12 로 `file` 에 쓴다.
/// -P 를 주지 않아 .p12 암호는 macOS 보안 대화상자에서 사용자가 정한다 (암호가 인자·메모리에 안 남음).
/// 개인 키마다 키체인이 내보내기 허용을 물을 수 있다.
pub fn export_identities(file: &Path) -> std::result::Result<(), String> {
    let _ = fs::remove_file(file); // security export 는 기존 파일이 있으면 실패
    let o = std::process::Command::new("/usr/bin/security")
        .args(["export", "-k", "login.keychain", "-t", "identities", "-f", "pkcs12", "-o"])
        .arg(file)
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

/// `brew bundle dump` 결과를 `file` 에 쓴다 (덮어씀).
pub fn brew_dump(file: &Path) -> std::result::Result<(), String> {
    let brew = brew_bin().ok_or(crate::i18n::tr(crate::i18n::M::BrewNotFound))?;
    let o = std::process::Command::new(brew)
        .args(["bundle", "dump", "--force", "--file"])
        .arg(file)
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .output()
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(crate::i18n::trf(crate::i18n::M::BrewDumpFailed, &[&String::from_utf8_lossy(&o.stderr).trim()]))
    }
}

fn write_tar_zst<W: Write>(
    roots: &Roots,
    items: &[Item],
    exclude: &HashSet<PathBuf>,
    w: W,
    skipped: &mut Vec<Skipped>,
) -> Result<(usize, W)> {
    let mut zw = zstd::Encoder::new(w, 3)?;
    let mut tar = tar::Builder::new(&mut zw);
    tar.follow_symlinks(false);

    let mut manifest = Manifest::new();
    let mut count = 0usize;

    for item in items {
        // 생성 항목만 임시 폴더 기준, 나머지는 HOME(홈 밖 항목은 /) 기준. 아카이브 내 경로는 모두 rel_path 아래.
        let home = match (is_generated(item.id), roots.gen_dir) {
            (true, Some(d)) => d,
            (true, None) => continue,
            _ => roots.home,
        };
        let abs = item.abs_path(home);
        if !abs.exists() {
            continue;
        }
        let mut files = Vec::new();
        let walk = WalkDir::new(&abs)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| keep(e, item, &abs, exclude));
        for entry in walk {
            // 원본 쪽 읽기 실패(권한 등)는 건너뛰고 기록한다. 아카이브 쓰기 실패는 그대로 에러.
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    let path = e.path().unwrap_or(&abs).to_path_buf();
                    skipped.push(Skipped { path, reason: e.to_string() });
                    continue;
                }
            };
            let rel = arc_rel(item, &abs, entry.path());
            let ft = entry.file_type();
            // 소켓(ssh-agent 등), FIFO, 디바이스 파일은 아카이브할 수 없고 백업 가치도 없다.
            if !(ft.is_dir() || ft.is_file() || ft.is_symlink()) {
                continue;
            }
            if ft.is_dir() {
                tar.append_dir(&rel, entry.path())?;
            } else if ft.is_symlink() {
                // 심볼릭 링크는 링크 자체로 저장
                tar.append_path_with_name(entry.path(), &rel)?;
                files.push(rel.to_string_lossy().into_owned());
                count += 1;
            } else {
                // 먼저 열어 보고 실패하면 건너뜀. 연 뒤의 에러는 아카이브 손상이므로 전파.
                let mut f = match File::open(entry.path()) {
                    Ok(f) => f,
                    Err(e) => {
                        skipped.push(Skipped { path: entry.path().to_path_buf(), reason: e.to_string() });
                        continue;
                    }
                };
                tar.append_file(&rel, &mut f)?;
                files.push(rel.to_string_lossy().into_owned());
                count += 1;
            }
        }
        manifest.items.push(ManifestItem {
            id: item.id.to_string(),
            label: item.label.to_string(),
            rel_path: item.rel_path.to_string(),
            sensitive: item.sensitive,
            files,
        });
    }

    let json = serde_json::to_vec_pretty(&manifest)?;
    let mut header = tar::Header::new_gnu();
    header.set_size(json.len() as u64);
    header.set_mode(0o600);
    header.set_cksum();
    tar.append_data(&mut header, MANIFEST_NAME, json.as_slice())?;

    tar.finish()?;
    drop(tar);
    Ok((count, zw.finish()?))
}
