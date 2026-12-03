//! 시리얼 키 보관함: (앱 이름, 시리얼 키) 목록을 JSON 으로 만들어 앱 암호(age 패스프레이즈)로 통째로 암호화한다.
//! 이 파일이 앱 암호 확인에도 쓰인다 (열리면 맞는 암호). HOME 아래라 일반 백업 항목으로 담긴다.

use crate::i18n::{tr, M};
use age::secrecy::SecretString;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;

/// HOME 기준 보관함 파일 (설정 폴더 안)
pub const VAULT_REL: &str = "Library/Application Support/MacPack/serials.age";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub app: String,
    pub key: String,
}

/// 복호화해 목록을 돌려준다. 암호가 틀리면 Err.
pub fn load(path: &Path, pw: &SecretString) -> Result<Vec<Entry>> {
    let f = std::io::BufReader::new(std::fs::File::open(path)?);
    let ident = age::scrypt::Identity::new(pw.clone());
    let mut r = age::Decryptor::new(f)?
        .decrypt(std::iter::once(&ident as &dyn age::Identity))
        .context(tr(M::DecryptFailed))?;
    let mut json = Vec::new();
    r.read_to_end(&mut json)?;
    Ok(serde_json::from_slice(&json)?)
}

/// 암호화해 저장한다 (0600, 임시 파일에 쓴 뒤 rename 해 도중에 실패해도 기존 파일은 그대로).
pub fn save(path: &Path, entries: &[Entry], pw: &SecretString) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("age.tmp");
    let f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp)?;
    let mut w = age::Encryptor::with_user_passphrase(pw.clone()).wrap_output(f)?;
    w.write_all(&serde_json::to_vec(entries)?)?;
    w.finish()?.sync_all()?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// 앱 암호를 잊어 재설정할 때: 열 수 없는 보관함을 `<이름>.bak-<시각>` 으로 옮겨 둔다 (지우지 않음).
pub fn set_aside(path: &Path) -> Result<std::path::PathBuf> {
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let mut to = path.as_os_str().to_owned();
    to.push(format!(".bak-{ts}"));
    std::fs::rename(path, &to)?;
    Ok(to.into())
}

/// 복원으로 덮인 보관함을 지금 앱 암호로 다시 잠그고 지금 목록과 합친다.
/// 복원된 파일은 지금 앱 암호나 `archive_pw`(백업을 만들 때의 앱 암호)로 연다.
/// 둘 다 안 되면 그 파일을 옆으로 옮기고 지금 목록만 저장한다 (옮긴 경로를 돌려줌).
pub fn adopt_restored(
    path: &Path,
    app_pw: &SecretString,
    archive_pw: Option<&SecretString>,
    current: &[Entry],
) -> Result<(Vec<Entry>, Option<std::path::PathBuf>)> {
    let restored = load(path, app_pw).or_else(|e| archive_pw.map_or(Err(e), |pw| load(path, pw)));
    let (mut list, aside) = match restored {
        Ok(l) => (l, None),
        Err(_) => (Vec::new(), Some(set_aside(path)?)),
    };
    for e in current {
        if !list.contains(e) {
            list.push(e.clone());
        }
    }
    list.sort_by_key(|e| e.app.to_lowercase());
    save(path, &list, app_pw)?;
    Ok((list, aside))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_wrong_password() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a/serials.age");
        let pw = SecretString::from("pw".to_string());
        let list = vec![Entry { app: "앱".into(), key: "ABCD-1234".into() }];
        save(&p, &list, &pw).unwrap();
        assert_eq!(load(&p, &pw).unwrap(), list);
        assert!(load(&p, &SecretString::from("x".to_string())).is_err());
        // 평문이 파일에 남지 않는다
        assert!(!String::from_utf8_lossy(&std::fs::read(&p).unwrap()).contains("ABCD"));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn adopt_restored_rekeys_and_merges() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("serials.age");
        let (old, new) = (SecretString::from("old".to_string()), SecretString::from("new".to_string()));
        let e = |a: &str| Entry { app: a.into(), key: "K".into() };
        // 이전 Mac 의 앱 암호로 잠긴 파일이 복원됐다
        save(&p, &[e("b"), e("a")], &old).unwrap();
        let (list, aside) = adopt_restored(&p, &new, Some(&old), &[e("a"), e("c")]).unwrap();
        assert_eq!(list, vec![e("a"), e("b"), e("c")]);
        assert!(aside.is_none());
        assert_eq!(load(&p, &new).unwrap(), list); // 이제 지금 앱 암호로 열린다
        // 어느 암호로도 안 열리면 옆으로 옮기고 지금 목록만 남긴다
        save(&p, &[e("x")], &SecretString::from("other".to_string())).unwrap();
        let (list, aside) = adopt_restored(&p, &new, Some(&old), &[e("a")]).unwrap();
        assert_eq!(list, vec![e("a")]);
        assert!(aside.unwrap().exists());
    }
}
