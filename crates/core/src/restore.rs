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
        let dest = home.join(&rel);
        let kind = entry.header().entry_type();

        if kind.is_dir() {
            fs::create_dir_all(&dest)?;
            continue;
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        if dest.symlink_metadata().is_ok() {
            match opts.conflict {
                Conflict::Skip => {
                    res.skipped += 1;
                    continue;
                }
                Conflict::BackupExisting => {
                    let mut aside = dest.as_os_str().to_owned();
                    aside.push(format!(".macpack-bak-{ts}"));
                    fs::rename(&dest, PathBuf::from(aside))?;
                    res.moved_aside += 1;
                }
                Conflict::Overwrite => {
                    fs::remove_file(&dest)?;
                }
            }
        }
        // unpack 은 모드(0600 등)를 보존한다. 경로는 위에서 검증했고 dest 는 home 아래.
        entry.unpack(&dest)?;
        res.restored += 1;
        res.prefs_restored |= is_pref_plist(&rel);
    }
    Ok(res)
}
