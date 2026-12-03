//! 복원: 아카이브 → (복호화) → 압축 해제 → HOME 으로 복사.

use crate::i18n::{tr, trf, M};
use crate::manifest::{Manifest, MANIFEST_NAME};
use crate::paths::ensure_safe_relative;
use age::secrecy::SecretString;
use anyhow::{bail, Context, Result};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    /// 기존 파일이 있으면 건너뜀
    Skip,
    /// 기존 파일을 `<name>.macpack-bak-<ts>` 로 옮기고 덮어씀 (기본값 권장)
    BackupExisting,
    Overwrite,
}

pub struct RestoreOptions {
    pub passphrase: Option<SecretString>,
    pub conflict: Conflict,
    /// None 이면 아카이브의 모든 항목 복원, Some 이면 해당 item id 만
    pub only_ids: Option<HashSet<String>>,
    /// 복원하지 않을 HOME 기준 경로 (예: `.ssh/id_old`). 디렉터리면 하위 전체 제외.
    pub exclude: HashSet<PathBuf>,
}

#[derive(Debug, Default)]
pub struct RestoreResult {
    pub restored: usize,
    pub skipped: usize,
    pub moved_aside: usize,
    /// 쓰지 못해 건너뛴 경로 (권한 없음, 연결 안 된 디스크 등). 나머지는 계속 복원한다.
    pub failed: Vec<crate::backup::Skipped>,
    /// `Library/Preferences` 의 plist 를 복원했다 → cfprefsd 캐시 때문에 로그아웃 권장.
    pub prefs_restored: bool,
}

/// HOME 기준 경로가 `Library/Preferences` 의 plist 인가 (복원 전 앱 종료·복원 후 로그아웃 안내용).
pub fn is_pref_plist(rel: &Path) -> bool {
    rel.starts_with("Library/Preferences") && rel.extension().is_some_and(|e| e == "plist")
}

pub fn is_encrypted(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "age")
}

fn open_tar_stream(path: &Path, passphrase: Option<&SecretString>) -> Result<Box<dyn Read>> {
    let f = BufReader::new(File::open(path)?);
    let raw: Box<dyn Read> = if is_encrypted(path) {
        let pw = passphrase.context(tr(M::NeedPass))?;
        let dec = age::Decryptor::new(f)?;
        let ident = age::scrypt::Identity::new(pw.clone());
        let r = dec
            .decrypt(std::iter::once(&ident as &dyn age::Identity))
            .context(tr(M::DecryptFailed))?;
        Box::new(r)
    } else {
        Box::new(f)
    };
    Ok(Box::new(zstd::Decoder::new(raw)?))
}

/// 아카이브 안의 매니페스트만 읽어 항목 목록을 보여줄 때 사용.
pub fn read_manifest(path: &Path, passphrase: Option<&SecretString>) -> Result<Manifest> {
    let mut ar = tar::Archive::new(open_tar_stream(path, passphrase)?);
    for entry in ar.entries()? {
        let mut entry = entry?;
        if entry.path()?.as_ref() == Path::new(MANIFEST_NAME) {
            let mut s = String::new();
            entry.read_to_string(&mut s)?;
            return Ok(serde_json::from_str(&s)?);
        }
    }
    bail!("{}", tr(M::NoManifest))
}

/// git 과 같은 기준: 앞 8KB 에 NUL 이 있으면 바이너리. 바이너리 plist 는 앱 뷰어가 XML 로 보여 주므로 제외.
pub fn is_binary(data: &[u8]) -> bool {
    let head = &data[..data.len().min(8192)];
    !head.starts_with(b"bplist") && head.contains(&0)
}

/// `rels` 중 바이너리인 파일 (복원 탭 '보기'/'열기' 버튼 이름용). 다 찾으면 바로 멈춘다.
pub fn binary_files(archive: &Path, passphrase: Option<&SecretString>, rels: &HashSet<String>) -> Result<HashSet<String>> {
    let mut found = HashSet::new();
    let mut left = rels.len();
    let mut ar = tar::Archive::new(open_tar_stream(archive, passphrase)?);
    for entry in ar.entries()? {
        if left == 0 {
            break;
        }
        let entry = entry?;
        let rel = entry.path()?.to_string_lossy().into_owned();
        if !entry.header().entry_type().is_file() || !rels.contains(&rel) {
            continue;
        }
        left -= 1;
        let mut head = Vec::with_capacity(8192);
        entry.take(8192).read_to_end(&mut head)?;
        if is_binary(&head) {
            found.insert(rel);
        }
    }
    Ok(found)
}

/// 아카이브에서 파일 하나의 내용을 꺼낸다 (보기 / 다른 이름으로 저장용). HOME 에는 쓰지 않는다.
pub fn extract_file(archive: &Path, passphrase: Option<&SecretString>, rel: &str) -> Result<Vec<u8>> {
    let mut ar = tar::Archive::new(open_tar_stream(archive, passphrase)?);
    for entry in ar.entries()? {
        let mut entry = entry?;
        if entry.header().entry_type().is_file() && entry.path()?.as_ref() == Path::new(rel) {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf)?;
            return Ok(buf);
        }
    }
    bail!("{}", trf(M::NotInArchive, &[&rel]))
}

/// 아카이브에서 항목(`rel` 파일 또는 폴더 전체)을 `dest` 로 꺼낸다 (Finder 에서 보기용). HOME 에는 쓰지 않는다.
/// `dest` 에 있던 것은 지우고 새로 꺼낸다.
pub fn extract_tree(archive: &Path, passphrase: Option<&SecretString>, rel: &str, dest: &Path) -> Result<()> {
    let _ = fs::remove_dir_all(dest).or_else(|_| fs::remove_file(dest));
    let mut ar = tar::Archive::new(open_tar_stream(archive, passphrase)?);
    ar.set_preserve_permissions(true);
    let mut found = false;
    for entry in ar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let Ok(sub) = path.strip_prefix(rel) else { continue };
        ensure_safe_relative(&path)?;
        // 항목 자신은 dest 그대로 (빈 경로를 join 하면 끝에 / 가 붙는다)
        let target = if sub.as_os_str().is_empty() { dest.to_path_buf() } else { dest.join(sub) };
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        entry.unpack(&target)?;
        found = true;
    }
    if !found {
        bail!("{}", trf(M::NotInArchive, &[&rel]));
    }
    Ok(())
}

pub fn restore(archive: &Path, home: &Path, opts: &RestoreOptions) -> Result<RestoreResult> {
    // 매니페스트에서 허용 경로 집합을 먼저 만든다. (tar 만 믿지 않음)
    let manifest = read_manifest(archive, opts.passphrase.as_ref())?;
    let mut allowed: HashSet<PathBuf> = HashSet::new();
    for it in &manifest.items {
        if let Some(only) = &opts.only_ids {
            if !only.contains(&it.id) {
                continue;
            }
        }
        ensure_safe_relative(Path::new(&it.rel_path))?;
        allowed.insert(PathBuf::from(&it.rel_path));
    }

    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut res = RestoreResult::default();
    let mut ar = tar::Archive::new(open_tar_stream(archive, opts.passphrase.as_ref())?);
    ar.set_preserve_permissions(true);

    for entry in ar.entries()? {
        let mut entry = entry?;
        let rel = entry.path()?.into_owned();
        if rel == Path::new(MANIFEST_NAME) {
            continue;
        }
        ensure_safe_relative(&rel)?;
        if !allowed.iter().any(|root| rel.starts_with(root))
            || opts.exclude.iter().any(|x| rel.starts_with(x))
        {
            continue;
        }
        let dest = crate::catalog::source_path(home, &rel.to_string_lossy());
        // 쓰기 실패(권한 등)는 그 파일만 건너뛰고 기록한다. 아카이브 읽기 실패는 위에서 그대로 에러.
        match unpack_one(&mut entry, &dest, opts.conflict, &ts) {
            Ok(Unpacked::Dir) => {}
            Ok(Unpacked::Skipped) => res.skipped += 1,
            Ok(Unpacked::File { moved_aside }) => {
                res.restored += 1;
                res.moved_aside += moved_aside as usize;
                res.prefs_restored |= is_pref_plist(&rel);
            }
            Err(reason) => res.failed.push(crate::backup::Skipped { path: dest, reason }),
        }
    }
    Ok(res)
}

enum Unpacked {
    Dir,
    Skipped,
    File { moved_aside: bool },
}

/// 아카이브 항목 하나를 `dest` 에 쓴다.
fn unpack_one<R: Read>(entry: &mut tar::Entry<R>, dest: &Path, conflict: Conflict, ts: &str) -> std::result::Result<Unpacked, String> {
    let e = |e: std::io::Error| e.to_string();
    // `/Volumes/<디스크>` 가 없으면 연결 안 된 외장 디스크: 만들면 디스크가 아닌 가짜 폴더가 되므로 건너뜀
    if let Ok(sub) = dest.strip_prefix("/Volumes") {
        if let Some(disk) = sub.components().next() {
            if !Path::new("/Volumes").join(disk).exists() {
                return Err(tr(M::DiskNotMounted).to_string());
            }
        }
    }
    if entry.header().entry_type().is_dir() {
        fs::create_dir_all(dest).map_err(e)?;
        return Ok(Unpacked::Dir);
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(e)?;
    }
    let mut moved_aside = false;
    if dest.symlink_metadata().is_ok() {
        match conflict {
            Conflict::Skip => return Ok(Unpacked::Skipped),
            Conflict::BackupExisting => {
                let mut aside = dest.as_os_str().to_owned();
                aside.push(format!(".macpack-bak-{ts}"));
                fs::rename(dest, PathBuf::from(aside)).map_err(e)?;
                moved_aside = true;
            }
            Conflict::Overwrite => fs::remove_file(dest).map_err(e)?,
        }
    }
    // unpack 은 모드(0600 등)를 보존한다. 경로는 호출 전에 검증했고 dest 는 home 아래 (홈 밖 사용자 지정 항목은 / 아래).
    entry.unpack(dest).map_err(e)?;
    Ok(Unpacked::File { moved_aside })
}
