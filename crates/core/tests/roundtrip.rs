use macpack_core::backup::{backup, backup_size, BackupOptions};
use macpack_core::catalog::{detect, Item};
use macpack_core::restore::{read_manifest, restore, Conflict, RestoreOptions};
use macpack_core::SecretString;
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn setup_home(home: &Path) {
    fs::create_dir_all(home.join(".ssh")).unwrap();
    fs::write(home.join(".ssh/id_ed25519"), "PRIVATE-KEY").unwrap();
    fs::set_permissions(home.join(".ssh/id_ed25519"), fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(home.join(".zshrc"), "export A=1\n").unwrap();
    fs::write(home.join(".vimrc"), "set number\n").unwrap();
}

fn pick(home: &Path, ids: &[&str]) -> Vec<Item> {
    detect(home).into_iter().filter(|i| ids.contains(&i.id)).collect()
}

fn opts(pw: Option<&str>, conflict: Conflict) -> RestoreOptions {
    RestoreOptions { passphrase: pw.map(|p| SecretString::from(p.to_string())), conflict, only_ids: None, exclude: Default::default() }
}

#[test]
fn plain_roundtrip_preserves_content_and_mode() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    setup_home(src.path());

    let items = pick(src.path(), &["ssh", "zshrc"]);
    assert_eq!(items.len(), 2);
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();
    assert_eq!(r.file_count, 2);
    assert!(!r.encrypted);

    let res = restore(&r.path, dst.path(), &opts(None, Conflict::BackupExisting)).unwrap();
    assert_eq!(res.restored, 2);
    assert_eq!(fs::read_to_string(dst.path().join(".zshrc")).unwrap(), "export A=1\n");
    let mode = fs::metadata(dst.path().join(".ssh/id_ed25519")).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    // 선택하지 않은 항목은 포함되지 않음
    assert!(!dst.path().join(".vimrc").exists());
}

#[test]
fn encrypted_roundtrip_and_wrong_password() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    setup_home(src.path());
    let items = pick(src.path(), &["ssh"]);
    let r = backup(src.path(), &items, &BackupOptions {
        output_dir: out.path().into(),
        passphrase: Some(SecretString::from("hunter2".to_string())),
        exclude: Default::default(),
    }).unwrap();
    assert!(r.encrypted && r.path.to_string_lossy().ends_with(".tar.zst.age"));

    // 평문이 파일에 노출되지 않아야 함
    let bytes = fs::read(&r.path).unwrap();
    assert!(!bytes.windows(11).any(|w| w == b"PRIVATE-KEY"));

    assert!(restore(&r.path, dst.path(), &opts(Some("wrong"), Conflict::Skip)).is_err());
    assert!(restore(&r.path, dst.path(), &opts(None, Conflict::Skip)).is_err());
    let res = restore(&r.path, dst.path(), &opts(Some("hunter2"), Conflict::Skip)).unwrap();
    assert_eq!(res.restored, 1);
    assert_eq!(read_manifest(&r.path, Some(&SecretString::from("hunter2".to_string()))).unwrap().items.len(), 1);
}

#[test]
fn conflict_policies() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    setup_home(src.path());
    let items = pick(src.path(), &["zshrc"]);
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();

    fs::write(dst.path().join(".zshrc"), "OLD").unwrap();
    let res = restore(&r.path, dst.path(), &opts(None, Conflict::Skip)).unwrap();
    assert_eq!((res.skipped, res.restored), (1, 0));
    assert_eq!(fs::read_to_string(dst.path().join(".zshrc")).unwrap(), "OLD");

    let res = restore(&r.path, dst.path(), &opts(None, Conflict::BackupExisting)).unwrap();
    assert_eq!((res.moved_aside, res.restored), (1, 1));
    assert_eq!(fs::read_to_string(dst.path().join(".zshrc")).unwrap(), "export A=1\n");
    let aside = fs::read_dir(dst.path()).unwrap()
        .filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().contains(".macpack-bak-"));
    assert!(aside);
}

#[test]
fn restore_subset_only() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    setup_home(src.path());
    let items = pick(src.path(), &["zshrc", "vimrc"]);
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();
    let mut o = opts(None, Conflict::Skip);
    o.only_ids = Some(HashSet::from(["vimrc".to_string()]));
    restore(&r.path, dst.path(), &o).unwrap();
    assert!(dst.path().join(".vimrc").exists());
    assert!(!dst.path().join(".zshrc").exists());
}

#[test]
fn rejects_path_traversal_in_archive() {
    use std::io::Write;
    // 악성 아카이브: 매니페스트가 ../evil 을 가리킴
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let path = out.path().join("evil.tar.zst");
    let f = fs::File::create(&path).unwrap();
    let mut z = zstd::Encoder::new(f, 1).unwrap();
    {
        let mut tar = tar::Builder::new(&mut z);
        let m = br#"{"version":1,"created_at":"x","items":[{"id":"x","label":"x","rel_path":"../evil","sensitive":false,"files":[]}]}"#;
        let mut h = tar::Header::new_gnu();
        h.set_size(m.len() as u64); h.set_mode(0o600); h.set_cksum();
        tar.append_data(&mut h, ".macpack-manifest.json", &m[..]).unwrap();
        tar.finish().unwrap();
    }
    z.finish().unwrap().flush().unwrap();
    assert!(restore(&path, dst.path(), &opts(None, Conflict::Overwrite)).is_err());
}

#[test]
fn skips_sockets_and_fifos() {
    use std::os::unix::net::UnixListener;
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    setup_home(src.path());
    fs::create_dir_all(src.path().join(".ssh/agent")).unwrap();
    let _sock = UnixListener::bind(src.path().join(".ssh/agent/s.test.agent.X")).unwrap();
    fs::write(src.path().join(".ssh/.DS_Store"), "x").unwrap();

    let items = pick(src.path(), &["ssh"]);
    assert_eq!(backup_size(src.path(), &items, &Default::default()), "PRIVATE-KEY".len() as u64);
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();
    assert_eq!(r.file_count, 1); // id_ed25519 만 (.DS_Store 도 제외)
    restore(&r.path, dst.path(), &opts(None, Conflict::Skip)).unwrap();
    assert!(dst.path().join(".ssh/id_ed25519").exists());
    assert!(!dst.path().join(".ssh/agent/s.test.agent.X").exists());
}

#[test]
fn skips_unreadable_files_and_dirs() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    setup_home(src.path());
    let bad_file = src.path().join(".ssh/locked_key");
    let bad_dir = src.path().join(".ssh/locked_dir");
    fs::write(&bad_file, "x").unwrap();
    fs::create_dir(&bad_dir).unwrap();
    fs::write(bad_dir.join("inner"), "x").unwrap();
    fs::set_permissions(&bad_file, fs::Permissions::from_mode(0o000)).unwrap();
    fs::set_permissions(&bad_dir, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&bad_file).is_ok() {
        return; // root 로 실행 중이면 권한 제한이 안 걸린다
    }

    let items = pick(src.path(), &["ssh", "zshrc"]);
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();
    fs::set_permissions(&bad_dir, fs::Permissions::from_mode(0o700)).unwrap(); // tempdir 정리용

    assert_eq!(r.file_count, 2); // id_ed25519, .zshrc
    let mut skipped: Vec<_> = r.skipped.iter().map(|s| s.path.clone()).collect();
    skipped.sort();
    assert_eq!(skipped, vec![bad_dir, bad_file]);
}

#[test]
fn exclude_skips_chosen_paths() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    setup_home(src.path());
    fs::write(src.path().join(".ssh/id_old"), "OLD").unwrap();
    fs::create_dir(src.path().join(".ssh/sub")).unwrap();
    fs::write(src.path().join(".ssh/sub/k"), "K").unwrap();

    let items = pick(src.path(), &["ssh"]);
    let exclude = [".ssh/id_old", ".ssh/sub"].iter().map(std::path::PathBuf::from).collect();
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude }).unwrap();
    assert_eq!(r.file_count, 1);

    restore(&r.path, dst.path(), &opts(None, Conflict::BackupExisting)).unwrap();
    assert!(dst.path().join(".ssh/id_ed25519").exists());
    assert!(!dst.path().join(".ssh/id_old").exists());
    assert!(!dst.path().join(".ssh/sub").exists());
}

#[test]
fn restore_exclude_skips_chosen_paths() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    setup_home(src.path());
    fs::write(src.path().join(".ssh/id_old"), "OLD").unwrap();

    let items = pick(src.path(), &["ssh"]);
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();

    let mut o = opts(None, Conflict::BackupExisting);
    o.exclude.insert(".ssh/id_old".into());
    let res = restore(&r.path, dst.path(), &o).unwrap();
    assert_eq!(res.restored, 1);
    assert!(dst.path().join(".ssh/id_ed25519").exists());
    assert!(!dst.path().join(".ssh/id_old").exists());
}

#[test]
fn brewfile_dumped_into_archive_without_touching_home() {
    if macpack_core::catalog::brew_bin().is_none() {
        return; // brew 없는 환경(Linux CI)에서는 건너뜀
    }
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let items = pick(src.path(), &["brewfile"]);
    assert_eq!(items.len(), 1);
    use macpack_core::backup::{backup_with_progress, Step};
    let steps = std::sync::Mutex::new(Vec::new());
    let r = backup_with_progress(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }, &|s| steps.lock().unwrap().push(s)).unwrap();
    assert_eq!(*steps.lock().unwrap(), [Step::Generating("brewfile"), Step::Archiving]);
    assert!(r.skipped.is_empty(), "{}", r.skipped.iter().map(|s| s.reason.clone()).collect::<String>());
    assert!(!src.path().join(".Brewfile").exists());
    restore(&r.path, dst.path(), &opts(None, Conflict::BackupExisting)).unwrap();
    assert!(fs::metadata(dst.path().join(".Brewfile")).unwrap().len() > 0);
}

#[test]
fn extract_single_file_from_encrypted_archive() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    setup_home(src.path());
    let items = pick(src.path(), &["zshrc"]);
    let pw = SecretString::from("pw".to_string());
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: Some(pw.clone()), exclude: Default::default() }).unwrap();
    let data = macpack_core::restore::extract_file(&r.path, Some(&pw), ".zshrc").unwrap();
    assert_eq!(data, b"export A=1\n");
    assert!(macpack_core::restore::extract_file(&r.path, Some(&pw), ".vimrc").is_err());
}

#[test]
fn detects_binary_files_in_archive() {
    use macpack_core::catalog::custom_item;
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    setup_home(src.path());
    fs::write(src.path().join("pic.png"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
    let mut items = pick(src.path(), &["zshrc"]);
    items.push(custom_item("pic.png", ""));
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();
    let rels = [".zshrc", "pic.png"].map(String::from).into();
    let bin = macpack_core::restore::binary_files(&r.path, None, &rels).unwrap();
    assert_eq!(bin, ["pic.png".to_string()].into());
}

#[test]
fn custom_item_roundtrip() {
    use macpack_core::catalog::{category_of, custom_item, Category};
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    let rel = "Library/Application Support/JetBrains/PyCharm2025.1";
    fs::create_dir_all(src.path().join(rel)).unwrap();
    fs::write(src.path().join(rel).join("pycharm.key"), "LICENSE").unwrap();

    let item = custom_item(rel, "PyCharm");
    assert_eq!(category_of(item.id), Category::Custom);
    assert!(!item.sensitive);
    assert_eq!(custom_item(rel, " ").label, format!("~/{rel}"));
    let r = backup(src.path(), &[item], &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();
    let m = read_manifest(&r.path, None).unwrap();
    assert_eq!(m.items[0].label, "PyCharm");
    let res = restore(&r.path, dst.path(), &opts(None, Conflict::BackupExisting)).unwrap();
    assert_eq!(res.restored, 1);
    assert_eq!(fs::read_to_string(dst.path().join(rel).join("pycharm.key")).unwrap(), "LICENSE");
}

#[test]
fn restoring_preference_plist_is_flagged() {
    use macpack_core::catalog::custom_item;
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    setup_home(src.path());
    fs::create_dir_all(src.path().join("Library/Preferences")).unwrap();
    fs::write(src.path().join("Library/Preferences/com.example.plist"), "P").unwrap();
    let bo = || BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() };

    let r = backup(src.path(), &pick(src.path(), &["zshrc"]), &bo()).unwrap();
    assert!(!restore(&r.path, dst.path(), &opts(None, Conflict::Overwrite)).unwrap().prefs_restored);

    let item = custom_item("Library/Preferences/com.example.plist", "Example");
    let r = backup(src.path(), &[item], &bo()).unwrap();
    assert!(restore(&r.path, dst.path(), &opts(None, Conflict::Overwrite)).unwrap().prefs_restored);
    let m = read_manifest(&r.path, None).unwrap();
    assert!(m.items[0].files.iter().any(|f| macpack_core::restore::is_pref_plist(Path::new(f))));
    assert!(!macpack_core::restore::is_pref_plist(Path::new("Library/Preferences.plist")));
    assert!(!macpack_core::restore::is_pref_plist(Path::new(".config/x.plist")));
}

#[test]
fn keychain_restored_beside_live_keychain() {
    let src = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let dst = tempfile::tempdir().unwrap();
    fs::create_dir_all(src.path().join("Library/Keychains")).unwrap();
    fs::write(src.path().join("Library/Keychains/login.keychain-db"), "OLD-KEYCHAIN").unwrap();
    fs::create_dir_all(dst.path().join("Library/Keychains")).unwrap();
    fs::write(dst.path().join("Library/Keychains/login.keychain-db"), "LIVE").unwrap();

    let items = pick(src.path(), &["login_keychain"]);
    assert_eq!(items.len(), 1);
    let r = backup(src.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();
    assert_eq!(r.file_count, 1);
    restore(&r.path, dst.path(), &opts(None, Conflict::BackupExisting)).unwrap();
    // 사용 중인 키체인은 그대로, 백업본은 별도 이름으로
    assert_eq!(fs::read_to_string(dst.path().join("Library/Keychains/login.keychain-db")).unwrap(), "LIVE");
    assert_eq!(fs::read_to_string(dst.path().join("Library/Keychains/MacPack-login.keychain-db")).unwrap(), "OLD-KEYCHAIN");
}

#[test]
fn empty_dir_is_not_detected() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("Library/Developer/Xcode/UserData/Provisioning Profiles");
    fs::create_dir_all(&dir).unwrap();
    assert!(pick(home.path(), &["prov_profiles"]).is_empty());
    fs::write(dir.join("a.mobileprovision"), "x").unwrap();
    assert_eq!(pick(home.path(), &["prov_profiles"]).len(), 1);
}

#[test]
fn manual_export_items_have_guides_and_back_up_when_exported() {
    use macpack_core::catalog::{default_catalog, export_guide, Category};
    for it in default_catalog() {
        let g = export_guide(it.id);
        assert_eq!(g.is_some(), it.category == Category::Manual, "{}", it.id);
        assert!(g.is_none_or(|g| g.contains("{0}")), "{}", it.id);
    }
    // 내보낸 파일이 생기기 전엔 백업 대상이 아니고, 생기면 일반 항목처럼 잡힌다
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let dir = home.join("Documents/MacPack/Exports/JetBrains");
    fs::create_dir_all(&dir).unwrap();
    assert!(!detect(home).iter().any(|i| i.id == "export_jetbrains"));
    // Finder 로 열면 생기는 .DS_Store 만 있어도 아직 내보내지 않은 것
    fs::write(dir.join(".DS_Store"), b"x").unwrap();
    assert!(!detect(home).iter().any(|i| i.id == "export_jetbrains"));
    fs::write(dir.join("settings.zip"), b"zip").unwrap();
    assert!(detect(home).iter().any(|i| i.id == "export_jetbrains"));
}

#[test]
fn btt_export_needs_bttpreset_file() {
    let home = tempfile::tempdir().unwrap();
    let it = macpack_core::catalog::default_catalog().into_iter().find(|i| i.id == "export_btt").unwrap();
    let dir = home.path().join(it.rel_path);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("bettertouchtool.bttlicense"), "x").unwrap();
    fs::write(dir.join(".DS_Store"), "x").unwrap();
    assert!(!it.exists(home.path()));
    fs::write(dir.join("Default.bttpreset"), "{}").unwrap();
    assert!(it.exists(home.path()));
}

#[test]
fn signing_p12_is_generated_sensitive_and_beside_keychain() {
    use macpack_core::catalog::{default_catalog, is_generated, SIGNING_ID};
    let it = default_catalog().into_iter().find(|i| i.id == SIGNING_ID).unwrap();
    assert!(is_generated(it.id) && it.sensitive);
    // 사용 중인 키체인 파일과 겹치지 않는 이름
    assert_eq!(it.rel_path, "Library/Keychains/MacPack-identities.p12");
}

#[test]
fn custom_item_outside_home_roundtrip() {
    use macpack_core::catalog::{archive_rel, custom_item};
    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let ext = tempfile::tempdir().unwrap(); // 홈 밖 폴더
    let dir = ext.path().join("conf");
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("a.txt"), "A").unwrap();
    fs::write(dir.join("sub/skip.txt"), "S").unwrap();

    let rel = archive_rel(home.path(), &dir).unwrap();
    assert!(rel.starts_with(".macpack-root/"));
    let item = custom_item(&rel, "");
    assert_eq!(item.label, dir.display().to_string());
    assert!(item.exists(home.path()));
    let exclude = [Path::new(&rel).join("sub/skip.txt")].into_iter().collect();
    let r = backup(home.path(), &[item], &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude }).unwrap();
    assert_eq!(r.file_count, 1);

    // 원래 절대 경로로 복원되고, 홈에는 아무것도 생기지 않는다
    fs::remove_dir_all(&dir).unwrap();
    let res = restore(&r.path, home.path(), &opts(None, Conflict::BackupExisting)).unwrap();
    assert_eq!(res.restored, 1);
    assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "A");
    assert!(!dir.join("sub/skip.txt").exists());
    assert!(!home.path().join(".macpack-root").exists());
}

#[test]
fn unwritable_destination_is_skipped_and_rest_restored() {
    use macpack_core::catalog::{archive_rel, custom_item};
    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let ext = tempfile::tempdir().unwrap();
    setup_home(home.path());
    let dir = ext.path().join("locked/conf");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.txt"), "A").unwrap();

    let mut items = pick(home.path(), &["zshrc"]);
    items.push(custom_item(&archive_rel(home.path(), &dir).unwrap(), ""));
    let r = backup(home.path(), &items, &BackupOptions { output_dir: out.path().into(), passphrase: None, exclude: Default::default() }).unwrap();

    // 새 Mac 흉내: 원래 경로가 없고 상위 폴더에 쓸 수 없다
    fs::remove_dir_all(ext.path().join("locked")).unwrap();
    fs::set_permissions(ext.path(), fs::Permissions::from_mode(0o500)).unwrap();
    fs::remove_file(home.path().join(".zshrc")).unwrap();
    let res = restore(&r.path, home.path(), &opts(None, Conflict::BackupExisting));
    fs::set_permissions(ext.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let res = res.unwrap();

    assert_eq!(res.restored, 1);
    assert_eq!(fs::read_to_string(home.path().join(".zshrc")).unwrap(), "export A=1\n");
    assert!(!res.failed.is_empty());
    assert!(res.failed.iter().all(|f| f.path.starts_with(ext.path())));
}

#[test]
fn extract_tree_copies_item_without_touching_home() {
    use macpack_core::catalog::{archive_rel, custom_item};
    use macpack_core::restore::extract_tree;
    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let ext = tempfile::tempdir().unwrap();
    let view = tempfile::tempdir().unwrap();
    let dir = ext.path().join("conf");
    fs::create_dir_all(dir.join("sub")).unwrap();
    fs::write(dir.join("a.txt"), "A").unwrap();
    fs::write(dir.join("sub/b.txt"), "B").unwrap();
    let rel = archive_rel(home.path(), &dir).unwrap();
    let r = backup(home.path(), &[custom_item(&rel, "")], &BackupOptions { output_dir: out.path().into(), passphrase: Some(SecretString::from("pw".to_string())), exclude: Default::default() }).unwrap();

    let dest = view.path().join("conf");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("stale"), "old").unwrap();
    extract_tree(&r.path, Some(&SecretString::from("pw".to_string())), &rel, &dest).unwrap();
    assert_eq!(fs::read_to_string(dest.join("a.txt")).unwrap(), "A");
    assert_eq!(fs::read_to_string(dest.join("sub/b.txt")).unwrap(), "B");
    assert!(!dest.join("stale").exists());
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
    // 파일 하나짜리
    let file = view.path().join("one.txt");
    extract_tree(&r.path, Some(&SecretString::from("pw".to_string())), &format!("{rel}/a.txt"), &file).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "A");
    assert!(extract_tree(&r.path, Some(&SecretString::from("pw".to_string())), "nope", &file).is_err());
}
