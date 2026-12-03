mod highlight;
mod input;
mod mac;
mod theme;

use gpui::{
    actions, div, prelude::*, rgba, ClipboardItem, ExternalPaths, FontWeight, px, rgb, size, App, Application, Bounds, Context, Div, Entity, KeyBinding,
    Menu, MenuItem, ScrollHandle, SharedString, Stateful, StyledText, FocusHandle, KeyDownEvent, PathPromptOptions, TitlebarOptions, Window, WindowBounds, WindowOptions,
};
use macpack_core::{
    backup::{backup_size, backup_with_progress, generate, BackupOptions, Step},
    catalog::{archive_rel, category_of, custom_item, display_path, source_path, default_catalog, detect, export_app_installed, export_guide, label_of, Category, Item, is_generated, BREWFILE_ID, CUSTOM_PREFIX},
    paths::ensure_safe_relative,
    selection,
    i18n::{set_lang, tr, trf, Lang, M},
    manifest::ManifestItem,
    restore::{extract_file, is_encrypted, is_pref_plist, read_manifest, restore, Conflict, RestoreOptions},
    vault::{self, Entry, VAULT_REL},
    SecretString,
};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use input::TextInput;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Backup,
    Restore,
    Serials,
    Help,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Backup, Tab::Restore, Tab::Serials, Tab::Help];

    /// 옆 탭 (끝에서 반대쪽 끝으로 돈다)
    fn step(self, d: isize) -> Tab {
        let i = Self::ALL.iter().position(|&t| t == self).unwrap() as isize;
        Self::ALL[(i + d).rem_euclid(Self::ALL.len() as isize) as usize]
    }
}

struct RestoreState {
    archive: PathBuf,
    passphrase: Option<SecretString>,
    items: Vec<ManifestItem>,
    selected: HashSet<String>,
    /// 복원하지 않을 HOME 기준 경로 (SSH 키·폰트 개별 선택)
    excluded: HashSet<PathBuf>,
    /// 하위 파일 목록을 펼친 항목 id
    open: HashSet<String>,
    /// 사이드바에서 고른 그룹 (None = 전체)
    group: Option<Category>,
    /// 파일 하나짜리 비민감 항목 중 바이너리인 파일 → '보기' 대신 '열기'
    binary: HashSet<String>,
}

struct MacPack {
    home: PathBuf,
    tab: Tab,
    items: Vec<Item>,
    selected: HashSet<&'static str>,
    /// 펼쳐서 개별 선택할 수 있는 항목(SSH, 폰트)의 바로 아래 파일 이름
    sub_files: HashMap<&'static str, Vec<(String, u64)>>,
    /// 백업 탭 단일 파일 항목의 바이너리 여부 ('보기' / '열기' 버튼 이름).
    /// ponytail: 처음 그릴 때 한 번만 읽는다. 실행 중 파일이 텍스트↔바이너리로 바뀌면 반영 안 됨
    binary: HashMap<PathBuf, bool>,
    /// 사용자 지정 항목 크기 (폴더는 하위 합계). 같은 이유로 처음 그릴 때 한 번만 잰다.
    custom_sizes: HashMap<&'static str, u64>,
    /// 백업에서 뺄 HOME 기준 경로 (예: .ssh/id_old, Library/LaunchAgents/foo.plist)
    excluded: HashSet<PathBuf>,
    /// 마지막으로 파일에 쓴 선택 상태 (바뀔 때만 다시 쓴다)
    saved_selection: String,
    /// 사용자가 추가한 항목 (설정 파일 `custom_paths`)
    custom: Vec<Item>,
    /// 사용자 지정 항목의 이름 입력란. 사용자 지정 그룹을 처음 그릴 때 만든다.
    inputs: HashMap<&'static str, Entity<TextInput>>,
    /// 하위 파일 목록을 펼친 항목 id
    open: HashSet<&'static str>,
    /// 사이드바에서 고른 그룹 (None = 전체)
    backup_group: Option<Category>,
    /// 백업 탭: 이 Mac 에 없는 카탈로그 항목도 회색으로 보이기
    show_missing: bool,
    restore: Option<RestoreState>,
    busy: bool,
    /// (앱 암호, 시리얼 키 목록). None = 잠금 화면 (앱을 열 때 앱 암호를 입력해야 풀린다).
    /// 앱 암호로 백업을 암호화하고 시리얼 키 보관함을 연다.
    /// ponytail: 앱이 켜져 있는 동안 암호·목록이 메모리에 있다 (남은 작업 5 와 같은 한계)
    vault: Option<(SecretString, Vec<Entry>)>,
    /// 시리얼 탭에서 '보기'로 펼친 행 (목록이 바뀌거나 다른 탭으로 가면 다시 가린다)
    revealed: HashSet<usize>,
    serials_status: SharedString,
    lock_status: SharedString,
    /// 탭별 상태 메시지 (상태표시줄은 현재 탭 것만 표시)
    backup_status: SharedString,
    /// 마지막 백업 완료 메시지와 파일: 상태줄이 이 메시지일 때 Finder 버튼을 보인다
    backup_done: Option<(SharedString, PathBuf)>,
    /// 잠금 화면에서 '암호 힌트'를 눌러 힌트를 펼쳤는지
    show_hint: bool,
    restore_status: SharedString,
    help_status: SharedString,
    /// 도움말 사이드바에서 고른 그룹 (None = 전체)
    help_group: Option<usize>,
    /// 앱 내 파일 보기 (열려 있으면 본문 대신 표시)
    viewer: Option<highlight::Viewer>,
    /// 보기를 닫고 목록으로 돌아올 때 스크롤 위치 유지 (보기 중엔 목록이 그려지지 않아 요소 상태가 사라진다)
    backup_scroll: ScrollHandle,
    restore_scroll: ScrollHandle,
    /// 창 키 입력(Esc) 수신용
    focus: FocusHandle,
}

impl MacPack {
    fn new(cx: &mut Context<Self>) -> Self {
        let home = dirs::home_dir().expect("HOME 을 찾을 수 없습니다");
        // 설치된 앱의 내보내기 폴더를 미리 만들어 둔다 (빈 폴더는 '아직 내보내지 않음'으로 보임)
        for i in default_catalog().iter().filter(|i| i.category == Category::Manual) {
            if export_app_installed(i.id, &home) {
                let _ = std::fs::create_dir_all(home.join(i.rel_path));
            }
        }
        let custom = load_custom();
        let items = all_items(&home, &custom);
        // 다른 앱에서 내보내는 동안 MacPack 이 활성화되지 않아도 반영되게 내보내기 폴더를 주기적으로 확인
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(std::time::Duration::from_millis(1500)).await;
            if this.update(cx, |this, cx| this.poll_exports(cx)).is_err() {
                break;
            }
        })
        .detach();
        // 지난번 선택을 되살린다. 읽을 수 없거나 이 버전에 없는 항목이 있으면 상태줄에 안내 (종료하지 않음)
        let (selected, excluded, sel_note) = load_selection(&items);
        let sub_files = items
            .iter()
            .filter(|i| EXPANDABLE.contains(&i.id))
            .map(|i| (i.id, list_dir(&i.abs_path(&home))))
            .collect();
        Self {
            custom,
            inputs: HashMap::new(),
            sub_files,
            binary: HashMap::new(),
            custom_sizes: HashMap::new(),
            excluded,
            saved_selection: String::new(),
            open: HashSet::new(),
            backup_group: None,
            home,
            tab: Tab::Backup,
            items,
            selected,
            show_missing: false,
            restore: None,
            busy: false,
            vault: None,
            serials_status: "".into(),
            revealed: HashSet::new(),
            lock_status: "".into(),
            backup_status: sel_note.unwrap_or_else(|| tr(M::StatusPickItems).to_string()).into(),
            backup_done: None,
            show_hint: false,
            restore_status: tr(M::StatusOpenArchive).into(),
            help_status: "".into(),
            help_group: None,
            viewer: None,
            backup_scroll: ScrollHandle::new(),
            restore_scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
        }
    }

    /// 언어가 바뀐 뒤 라벨·상태를 새 언어로 다시 만든다.
    fn relabel(&mut self, cx: &mut Context<Self>) {
        self.inputs.clear(); // 자리표시 문구도 새 언어로
        self.items = all_items(&self.home, &self.custom); // 항목 라벨은 생성 시점 언어라 다시 만든다 (선택은 id 라 유지)
        if !self.busy {
            self.backup_status = tr(M::StatusPickItems).into();
            if self.restore.is_none() {
                self.restore_status = tr(M::StatusOpenArchive).into();
            }
        }
        cx.notify();
    }

    /// '항목 추가…': 파일·폴더를 골라 사용자 정의 항목으로 (홈 밖이면 아카이브에 `.macpack-root/` 아래로).
    fn add_custom(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: Some(tr(M::AddCustom).into()),
        });
        cx.spawn(async move |this, cx| {
            let Some(paths) = picked.await.ok().and_then(Result::ok).flatten() else { return };
            this.update(cx, |this, cx| {
                this.add_custom_paths(paths);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 고른 경로 중 중복 아닌 것을 추가하고, 이름·설명을 적을 수 있게 사용자 지정 그룹으로 옮긴다.
    fn add_custom_paths(&mut self, paths: Vec<PathBuf>) {
        let (mut added, mut bad) = (0, None);
        for p in paths {
            let Some(rel) = archive_rel(&self.home, &p) else {
                bad = Some(p);
                continue;
            };
            // 이미 목록에 있는 경로(기본 항목 포함)는 건너뜀
            if self.items.iter().chain(&self.custom).any(|i| i.rel_path == rel) {
                continue;
            }
            let it = custom_item(&rel, "");
            self.selected.insert(it.id);
            self.custom.push(it);
            added += 1;
        }
        save_custom(&self.custom);
        self.items = all_items(&self.home, &self.custom);
        self.backup_group = Some(Category::Custom);
        self.backup_status = match bad {
            Some(p) => trf(M::CannotAddPath, &[&p.display()]),
            None => trf(M::CustomAdded, &[&added]),
        }
        .into();
    }

    /// 사용자 지정 항목의 이름 입력란 (없으면 만들고, 바뀔 때마다 저장하게 구독)
    /// 선택(끈 항목·뺀 하위 파일)이 바뀌었으면 설정 파일에 쓴다. 선택을 바꾸는 곳이 많아 그릴 때 한 번에 확인한다.
    /// ponytail: 그릴 때마다 작은 글을 만들어 비교. 항목이 수천 개가 되면 바꾸는 곳에서 표시하는 방식으로
    fn save_selection(&mut self) {
        let off = self.items.iter().map(|i| i.id).filter(|id| !self.selected.contains(id));
        let text = selection::format(off, self.excluded.iter().map(PathBuf::as_path));
        if text != self.saved_selection {
            if let Some(f) = settings_file("selection") {
                let _ = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, &text));
            }
            self.saved_selection = text;
        }
    }

    fn custom_input(&mut self, it: &Item, cx: &mut Context<Self>) -> Entity<TextInput> {
        if let Some(e) = self.inputs.get(it.id) {
            return e.clone();
        }
        let name0 = if it.label == display_path(it.rel_path) { "" } else { it.label };
        let name = cx.new(|cx| TextInput::new(name0, tr(M::CustomNamePh), cx));
        let id = it.id;
        cx.subscribe(&name, move |this, _, _: &input::Changed, cx| this.sync_custom(id, cx)).detach();
        self.inputs.insert(id, name.clone());
        name
    }

    fn sync_custom(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let Some(n) = self.inputs.get(id) else { return };
        let n = n.read(cx).text().to_string();
        if let Some(slot) = self.custom.iter_mut().find(|i| i.id == id) {
            *slot = custom_item(slot.rel_path, &n); // id 는 경로로 정해져 선택 상태가 유지된다
        }
        save_custom(&self.custom);
        self.items = all_items(&self.home, &self.custom);
        cx.notify();
    }

    /// 확인 대화상자 후 목록에서 뺀다 (파일은 그대로).
    fn confirm_remove_custom(&mut self, id: &'static str, label: &'static str, cx: &mut Context<Self>) {
        let task = cx.background_spawn(async move { mac::confirm(&trf(M::RemoveCustomConfirm, &[&label]), tr(M::Remove)) });
        cx.spawn(async move |this, cx| {
            if task.await {
                this.update(cx, |this, cx| {
                    this.remove_custom(id);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// 항목 다시 감지. 그사이 생긴 항목(직접 내보낸 파일 등)은 선택해 둔다.
    fn rescan(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let old: HashSet<&str> = self.items.iter().map(|i| i.id).collect();
        self.items = all_items(&self.home, &self.custom);
        for i in &self.items {
            if !old.contains(i.id) {
                self.selected.insert(i.id);
            }
        }
        cx.notify();
    }

    /// 직접 내보내기 폴더에 파일이 생기거나 비면 다시 감지. 폴더 몇 개만 읽어 가볍다.
    fn poll_exports(&mut self, cx: &mut Context<Self>) {
        let changed = default_catalog()
            .iter()
            .filter(|i| i.category == Category::Manual)
            .any(|i| i.exists(&self.home) != self.items.iter().any(|x| x.id == i.id));
        if changed {
            self.rescan(cx);
        }
    }

    /// 직접 내보내기 안내. '폴더 열기'면 내보낼 폴더를 만들고 Finder 로 연다.
    fn show_guide(&self, id: &str, rel: &str, cx: &mut Context<Self>) {
        let Some(g) = export_guide(id) else { return };
        let msg = g.replace("{0}", &format!("~/{rel}"));
        let dir = self.home.join(rel);
        // 텍스트 대치는 목록 화면을 보여 줘야 '모두 선택해 끌기'가 이해된다
        let image: Option<&'static [u8]> = match id {
            "export_text_replacements" => Some(include_bytes!("../assets/guides/text-replacements.png")),
            _ => None,
        };
        cx.defer(move |cx| GuideView::open(cx, msg, dir, image));
    }

    fn remove_custom(&mut self, id: &str) {
        self.custom.retain(|i| i.id != id);
        self.inputs.remove(id);
        self.selected.remove(id);
        save_custom(&self.custom);
        self.items = all_items(&self.home, &self.custom);
    }

    fn start_backup(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let items: Vec<Item> =
            self.items.iter().filter(|i| self.selected.contains(i.id)).cloned().collect();
        if items.is_empty() {
            self.backup_status = tr(M::NoSelection).into();
            cx.notify();
            return;
        }
        let Some((pw, _)) = &self.vault else { return };
        let (home, out_dir, passphrase) = (self.home.clone(), load_out_dir(), Some(pw.clone()));
        let exclude = self.excluded.clone();
        self.busy = true;
        self.backup_status = tr(M::BackingUp).into();
        cx.notify();

        // 백업 스레드가 단계를 적어 두면 아래 루프가 상태줄에 옮긴다 (Brewfile·.p12 는 오래 걸리거나 macOS 대화상자를 기다린다)
        let step = std::sync::Arc::new(std::sync::Mutex::new(None::<M>));
        let step2 = step.clone();
        let task = cx.background_spawn(async move {
            let progress = |s: Step| {
                *step2.lock().unwrap() = Some(match s {
                    Step::Generating(BREWFILE_ID) => M::StepBrewfile,
                    Step::Generating(_) => M::StepSigning,
                    Step::Archiving => M::StepArchiving,
                });
            };
            backup_with_progress(&home, &items, &BackupOptions { output_dir: out_dir, passphrase, exclude }, &progress)
                .map(|r| {
                    let done = if r.encrypted { M::BackupDoneEnc } else { M::BackupDone };
                    let mut msg = trf(done, &[&r.path.display(), &r.file_count]);
                    if !r.skipped.is_empty() {
                        let names: Vec<_> = r.skipped.iter().take(3)
                            .map(|s| s.path.strip_prefix(&home).unwrap_or(&s.path).display().to_string())
                            .collect();
                        let more = if r.skipped.len() > 3 { " …" } else { "" };
                        msg += &trf(M::Skipped, &[&r.skipped.len(), &format!("{}{more}", names.join(", "))]);
                    }
                    (msg, Some(r.path))
                })
                .map_err(|e| trf(M::Failed, &[&format!("{e:#}")]))
        });
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(std::time::Duration::from_millis(200)).await;
            let m = step.lock().unwrap().take();
            let busy = this
                .update(cx, |this, cx| {
                    if let (true, Some(m)) = (this.busy, m) {
                        this.backup_status = tr(m).into();
                        cx.notify();
                    }
                    this.busy
                })
                .unwrap_or(false);
            if !busy {
                break;
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let (msg, file) = task.await.unwrap_or_else(|e| (e, None));
            this.update(cx, |this, cx| {
                this.busy = false;
                let msg = SharedString::from(msg);
                this.backup_done = file.map(|f| (msg.clone(), f));
                this.backup_status = msg;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pick_archive(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr(M::Open).into()),
        });
        cx.spawn(async move |this, cx| {
            let path = picked.await.ok().and_then(Result::ok).flatten().and_then(|v| v.into_iter().next());
            let Some(path) = path else { return };
            this.update(cx, |this, cx| this.open_archive(path, cx)).ok();
        })
        .detach();
    }

    /// 백업 파일을 열어 복원할 항목을 보여 준다 ('백업 파일 열기…' 또는 Finder 에서 끌어 놓기).
    fn open_archive(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some((app_pw, _)) = &self.vault else { return };
        let app_pw = app_pw.clone();
        if self.busy {
            return;
        }
        self.busy = true;
        self.restore_status = tr(M::OpeningArchive).into();
        cx.notify();
        let task = cx.background_spawn(async move {
            // 앱 암호로 먼저 열어 보고, 다른 암호로 잠긴 백업(이전 Mac·암호 변경 전)이면 그때 묻는다
            let mut passphrase = is_encrypted(&path).then(|| app_pw.clone());
            let m = match read_manifest(&path, passphrase.as_ref()) {
                // 틀리면 취소할 때까지 다시 묻는다 (백업을 만들 때 쓰던 암호를 떠올리며 여러 번 시도할 수 있게)
                Err(e) if passphrase.is_some() && is_wrong_pass(&e) => {
                    let mut prompt = tr(M::AskOldPass);
                    loop {
                        let p = mac::ask_passphrase(prompt).ok_or(tr(M::Cancelled).to_string())?;
                        passphrase = Some(SecretString::from(p));
                        match read_manifest(&path, passphrase.as_ref()) {
                            Err(e) if is_wrong_pass(&e) => prompt = tr(M::AskOldPassRetry),
                            r => break r,
                        }
                    }
                }
                r => r,
            }
            .map_err(|e| trf(M::OpenFailed, &[&format!("{e:#}")]))?;
            // 지금 카탈로그에서 뺀 항목(예: 사용자 사전)은 예전 아카이브에 있어도 보이지 않고 복원하지 않는다
            let mut items: Vec<_> =
                m.items.into_iter().filter(|i| i.id.starts_with(CUSTOM_PREFIX) || label_of(&i.id).is_some()).collect();
            items.sort_by_key(|i| category_of(&i.id)); // 예전 아카이브도 그룹 순서대로 (안정 정렬)
            let selected = items.iter().map(|i| i.id.clone()).collect();
            let singles = items.iter().filter(|i| i.files.len() == 1 && !i.sensitive).map(|i| i.files[0].clone()).collect();
            // 버튼 이름용일 뿐이라 실패해도 '보기'로 둔다 (눌렀을 때 다시 판정)
            let binary = macpack_core::restore::binary_files(&path, passphrase.as_ref(), &singles).unwrap_or_default();
            Ok::<_, String>(RestoreState {
                binary,
                archive: path,
                passphrase,
                items,
                selected,
                excluded: HashSet::new(),
                open: HashSet::new(),
                group: None,
            })
        });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match res {
                    Ok(st) => {
                        this.restore_status = trf(M::PickRestoreItems, &[&st.archive.display()]).into();
                        this.restore = Some(st);
                    }
                    Err(e) => this.restore_status = e.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn start_restore(&mut self, cx: &mut Context<Self>) {
        let Some(st) = &self.restore else { return };
        if self.busy || st.selected.is_empty() {
            return;
        }
        let (archive, pw, only, exclude, home) = (
            st.archive.clone(),
            st.passphrase.clone(),
            st.selected.clone(),
            st.excluded.clone(),
            self.home.clone(),
        );
        let Some((app_pw, current)) = self.vault.clone() else { return };
        let serials = only.iter().any(|id| id == "serials");
        let prefs = st.items.iter().filter(|i| only.contains(&i.id)).flat_map(|i| &i.files).map(Path::new)
            .any(|f| is_pref_plist(f) && !exclude.iter().any(|x| f.starts_with(x)));
        self.busy = true;
        self.restore_status = tr(M::ConfirmingRestore).into();
        cx.notify();
        let task = cx.background_spawn(async move {
            let mut msg = trf(M::RestoreConfirm, &[&only.len(), &home.display()]);
            if prefs {
                msg = format!("{msg}\n\n{}", tr(M::RestoreQuitApps));
            }
            if !mac::confirm(&msg, tr(M::Restore)) {
                return Err(tr(M::Cancelled).to_string());
            }
            let r = restore(&archive, &home, &RestoreOptions {
                passphrase: pw.clone(),
                // 기존 파일은 지우지 않고 .macpack-bak-<시각> 으로 옮겨둔다.
                conflict: Conflict::BackupExisting,
                only_ids: Some(only),
                exclude,
            })
            .map_err(|e| trf(M::RestoreFailed, &[&format!("{e:#}")]))?;
            let mut msg = trf(M::RestoreDone, &[&r.restored, &r.moved_aside]);
            if !r.failed.is_empty() {
                let names: Vec<_> = r.failed.iter().take(3).map(|s| format!("{} ({})", s.path.display(), s.reason)).collect();
                let more = if r.failed.len() > 3 { " …" } else { "" };
                msg += &trf(M::RestoreFailedFiles, &[&r.failed.len(), &format!("{}{more}", names.join(", "))]);
            }
            if r.prefs_restored {
                msg = format!("{msg}\n{}", tr(M::RestoreLogout));
            }
            // 복원된 보관함은 이전 Mac 의 앱 암호로 잠겨 있을 수 있어 지금 앱 암호로 다시 잠그고 지금 목록과 합친다
            let mut list = None;
            if serials {
                match vault::adopt_restored(&home.join(VAULT_REL), &app_pw, pw.as_ref(), &current) {
                    Ok((l, aside)) => {
                        list = Some(l);
                        if let Some(a) = aside {
                            msg = format!("{msg}\n{}", trf(M::SerialAside, &[&a.display()]));
                        }
                    }
                    Err(e) => msg = format!("{msg}\n{e:#}"),
                }
            }
            Ok::<_, String>((msg, list))
        });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match res {
                    Ok((msg, list)) => {
                        if let (Some(l), Some(v)) = (list, &mut this.vault) {
                            v.1 = l;
                            this.revealed.clear();
                        }
                        this.restore_status = msg.into();
                    }
                    Err(e) => this.restore_status = e.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 아카이브 안의 파일 하나를 꺼내 텍스트 편집기로 열거나(view) 다른 이름으로 저장.
    fn export_file(&mut self, rel: String, view: bool, cx: &mut Context<Self>) {
        let Some(st) = &self.restore else { return };
        if self.busy {
            return;
        }
        let (archive, pw) = (st.archive.clone(), st.passphrase.clone());
        self.busy = true;
        cx.notify();
        // 점으로 시작하는 이름은 Finder 에서 숨겨지므로 앞의 점을 뗀다 (.Brewfile → Brewfile)
        let name = Path::new(&rel)
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().trim_start_matches('.').to_string());
        let ask = (!view).then(|| self.ask_save_path(&name, cx));
        // 민감 항목(SSH 등)의 바이너리는 임시 평문 사본을 남기지 않도록 기본 앱으로 열지 않는다
        let sensitive = st.items.iter().any(|i| i.sensitive && i.files.contains(&rel));
        let task = cx.background_spawn(async move {
            let dest = match ask {
                None => None,
                Some(rx) => Some(rx.await.ok_or(tr(M::Cancelled).to_string())?),
            };
            let data = extract_file(&archive, pw.as_ref(), &rel).map_err(|e| trf(M::ExtractFailed, &[&format!("{e:#}")]))?;
            let Some(dest) = dest else {
                return match highlight::view(&display_path(&rel), &name, data.clone()) {
                    Some(v) => Ok((String::new(), Some(v))),
                    None if sensitive => Err(trf(M::Binary, &[&rel])),
                    None => open_temp_copy(&rel, &data).map(|_| (String::new(), None)),
                };
            };
            write_private(&dest, &data).map_err(|e| trf(M::SaveFailed, &[&e]))?;
            Ok((trf(M::Saved, &[&dest.display()]), None))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match r {
                    Ok((_, Some(v))) => this.viewer = Some(v),
                    Ok((msg, None)) | Err(msg) => this.restore_status = msg.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 복원 탭 사용자 지정 항목의 폴더 버튼: 아카이브의 `rel`(파일·폴더)을 백업 위치 아래 폴더에 꺼내 Finder 에서 선택해 보여 준다.
    fn reveal_from_archive(&mut self, rel: String, cx: &mut Context<Self>) {
        let Some(st) = &self.restore else { return };
        if self.busy {
            return;
        }
        let (archive, pw) = (st.archive.clone(), st.passphrase.clone());
        // 백업 위치(기본 ~/Documents/MacPack) 아래 백업 이름 폴더에 꺼낸다 (macpack-….tar.zst.age → macpack-…/).
        // 백업 파일이 읽기 전용 디스크에 있어도 되도록 백업 파일 옆이 아니라 여기.
        let stem = archive.file_name().map_or(String::new(), |n| n.to_string_lossy().split('.').next().unwrap_or("").to_string());
        // 점으로 시작하는 이름은 Finder 에서 숨겨지므로 앞의 점을 뗀다
        let name = Path::new(&rel).file_name().map_or(String::new(), |n| n.to_string_lossy().trim_start_matches('.').to_string());
        let dest = load_out_dir().join(stem).join(name);
        self.busy = true;
        cx.notify();
        let task = cx.background_spawn(async move {
            macpack_core::restore::extract_tree(&archive, pw.as_ref(), &rel, &dest)
                .map(|_| mac::reveal_path(&dest))
                .map_err(|e| trf(M::ExtractFailed, &[&format!("{e:#}")]))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                if let Err(e) = r {
                    this.restore_status = e.into();
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 백업 탭 '보기': 원본 파일을 읽어 앱 안에서 보여준다. 생성 항목(Brewfile 등)은 임시로 만들어 읽는다.
    fn view_local(&mut self, item: Item, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let home = self.home.clone();
        self.busy = true;
        self.backup_status = trf(M::Opening, &[&item.label]).into();
        cx.notify();
        let task = cx.background_spawn(async move {
            let data = if is_generated(item.id) {
                let p = std::env::temp_dir().join(format!("macpack-view-{}-{}", std::process::id(), item.id));
                let r = generate(item.id, &p).and_then(|_| std::fs::read(&p).map_err(|e| e.to_string()));
                let _ = std::fs::remove_file(&p);
                r?
            } else {
                std::fs::read(item.abs_path(&home)).map_err(|e| trf(M::ReadFailed, &[&e]))?
            };
            let name = Path::new(item.rel_path).file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned());
            // 바이너리는 원본을 기본 앱으로 연다 (None)
            Ok::<_, String>(highlight::view(item.label, &name, data).or_else(|| {
                mac::open_path(&item.abs_path(&home));
                None
            }))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match r {
                    Ok(v) => {
                        this.viewer = v;
                        this.backup_status = "".into();
                    }
                    Err(e) => this.backup_status = e.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 네이티브 저장 패널 (앱 안에서 뜨므로 바로 활성 상태). 기본 위치는 백업 저장 폴더.
    /// 취소·오류는 None.
    fn ask_save_path(&self, name: &str, cx: &mut Context<Self>) -> impl std::future::Future<Output = Option<PathBuf>> + Send + 'static {
        let out_dir = load_out_dir();
        let dir = if out_dir.is_dir() { out_dir } else { self.home.clone() };
        let rx = cx.prompt_for_new_path(&dir, Some(name));
        async move { rx.await.ok()?.ok()? }
    }

    /// 뷰어에 열린 내용(원본 바이트)을 다른 이름으로 저장.
    fn save_viewer(&mut self, cx: &mut Context<Self>) {
        let Some(v) = &self.viewer else { return };
        if self.busy {
            return;
        }
        let data = v.data.clone();
        let rx = self.ask_save_path(&v.file_name.clone(), cx);
        self.busy = true;
        let task = cx.background_spawn(async move {
            let dest = rx.await.ok_or(tr(M::Cancelled).to_string())?;
            write_private(&dest, &data).map_err(|e| trf(M::SaveFailed, &[&e]))?;
            Ok::<_, String>(trf(M::Saved, &[&dest.display()]))
        });
        cx.spawn(async move |this, cx| {
            let msg: SharedString = task.await.unwrap_or_else(|e| e).into();
            this.update(cx, |this, cx| {
                this.busy = false;
                this.set_status(msg);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 현재 사이드바 그룹에 보이는 항목을 모두 선택/해제.
    fn select_visible(&mut self, restore: bool, on: bool) {
        if restore {
            let Some(st) = &mut self.restore else { return };
            for it in &st.items {
                if st.group.is_none_or(|g| category_of(&it.id) == g) {
                    if on {
                        st.selected.insert(it.id.clone());
                    } else {
                        st.selected.remove(&it.id);
                    }
                }
            }
        } else {
            for it in &self.items {
                if self.backup_group.is_none_or(|g| it.category == g) {
                    if on {
                        self.selected.insert(it.id);
                    } else {
                        self.selected.remove(it.id);
                    }
                }
            }
        }
    }

    /// 왼쪽 그룹 목록 ("전체" + 카테고리별, 선택 수/전체 수).
    fn sidebar(&self, groups: Vec<(Option<Category>, usize, usize)>, cur: Option<Category>, restore: bool,
               cx: &mut Context<Self>) -> Div {
        let mut col = div().flex().flex_col().gap_1().w(px(180.)).flex_none();
        for (i, (g, sel, total)) in groups.into_iter().enumerate() {
            let active = g == cur;
            col = col.child(
                side_row(format!("grp-{restore}-{i}"), g.map_or(tr(M::All), |c| c.label()), format!("{sel}/{total}"), active)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if restore {
                            if let Some(st) = &mut this.restore {
                                st.group = g;
                            }
                        } else {
                            this.backup_group = g;
                        }
                        cx.notify();
                    })),
            );
        }
        col
    }

    /// 현재 그룹에 보이는 항목의 (선택 수, 전체 수)
    fn visible_counts(&self, restore: bool) -> (usize, usize) {
        if restore {
            let Some(st) = &self.restore else { return (0, 0) };
            let v: Vec<_> = st.items.iter().filter(|it| st.group.is_none_or(|g| category_of(&it.id) == g)).collect();
            (v.iter().filter(|it| st.selected.contains(&it.id)).count(), v.len())
        } else {
            let v: Vec<_> = self.items.iter().filter(|it| self.backup_group.is_none_or(|g| it.category == g)).collect();
            (v.iter().filter(|it| self.selected.contains(it.id)).count(), v.len())
        }
    }

    /// 선택 체크박스 (현재 그룹에 적용). 모두 선택돼 있으면 체크, 누르면 전부 해제.
    /// "전체" 에서는 목록 맨 위 "전체 선택", 그룹에서는 그룹 제목 아래 "<그룹> 전체 선택".
    /// 개별 항목과 헷갈리지 않게 일부 선택(−) 상태, 선택 수, 아래 구분선으로 구별한다.
    fn select_bar(&self, restore: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let (sel, total) = self.visible_counts(restore);
        let all = total > 0 && sel == total;
        let group = if restore { self.restore.as_ref().and_then(|st| st.group) } else { self.backup_group };
        let label = group.map_or(tr(M::SelectAll).to_string(), |g| trf(M::SelectAllIn, &[&g.label()]));
        let mark = if all { "✓" } else if sel > 0 { "−" } else { "" };
        div()
            .id(SharedString::from(format!("sel-all-{restore}")))
            .tabbable()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .pt_1()
            .pb_2()
            .mb_2()
            .border_b_1()
            .border_color(theme::active())
            .text_sm()
            .text_color(theme::muted())
            .child(
                div()
                    .size_5()
                    .rounded_sm()
                    .border_1()
                    .border_color(theme::border())
                    .bg(if sel > 0 { rgb(0x1e40af) } else { theme::bg() })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(rgb(0xffffff))
                    .child(mark),
            )
            .child(label)
            .child(div().text_xs().child(trf(M::NSelected, &[&sel, &total])))
            // 백업 탭: 오른쪽 끝에 '없는 항목 보기'
            .when(!restore, |d| {
                d.child(div().flex_1()).child(
                    div()
                        .id("show-missing")
                        .tabbable()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(checkbox(self.show_missing))
                        .child(tr(M::ShowMissing))
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation(); // 전체 선택 토글로 번지지 않게
                            this.show_missing = !this.show_missing;
                            cx.notify();
                        })),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_visible(restore, !all);
                cx.notify();
            }))
    }
}

/// 하위 목록(예: SSH 키) 한 줄. 상위 항목이 꺼져 있으면 흐리게 표시.
fn sub_row(id: String, label: String, on: bool, dim: bool) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .tabbable()
        .flex()
        .items_center()
        .gap_2()
        .ml_8()
        .px_2()
        .py_0p5()
        .rounded_md()
        .text_sm()
        .hover(|s| s.bg(theme::panel()))
        .when(dim, |d| d.opacity(0.5))
        .child(checkbox(on))
        .child(label)
}

/// 펼침/접힘 버튼 ("파일 N개 ▼")
fn toggle_btn(id: SharedString, open: bool, count: usize) -> Stateful<Div> {
    div()
        .id(id)
        .tabbable()
        .ml_2()
        .px_2()
        .rounded_md()
        .text_sm()
        .text_color(theme::muted())
        .hover(|s| s.bg(theme::active()))
        .child(format!("{} {}", trf(M::NFiles, &[&count]), if open { "▲" } else { "▼" }))
}

fn key_label(name: &str) -> String {
    if name.ends_with(".pub") { format!("{name}  {}", tr(M::PublicKey)) } else { name.to_string() }
}

/// 펼쳐서 바로 아래 파일·폴더를 하나씩 고를 수 있는 항목
const EXPANDABLE: [&str; 4] = ["ssh", "launch_agents", "services", "colorsync"];

/// 폴더 바로 아래의 (이름, 파일 크기), 이름순. 소켓 등 백업 불가 항목과 .DS_Store 는 제외.
fn list_dir(dir: &Path) -> Vec<(String, u64)> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<_> = rd
        .flatten()
        .filter(|e| e.file_name() != ".DS_Store")
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file() || t.is_dir() || t.is_symlink()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.metadata().map_or(0, |m| m.len())))
        .collect();
    names.sort();
    names
}

/// 사람이 읽기 쉬운 크기 (1024 단위)
fn fmt_size(n: u64) -> String {
    match n {
        n if n < 1024 => format!("{n} B"),
        n if n < 1024 * 1024 => format!("{:.1} KB", n as f64 / 1024.0),
        n => format!("{:.1} MB", n as f64 / (1024.0 * 1024.0)),
    }
}

/// 사이드바용 그룹 집계: (None=전체, 선택 수, 전체 수) + 카테고리별 (등장 순서대로)
fn groups<T>(items: &[T], cat: impl Fn(&T) -> Category, sel: impl Fn(&T) -> bool)
    -> Vec<(Option<Category>, usize, usize)> {
    let mut v = vec![(None, items.iter().filter(|i| sel(i)).count(), items.len())];
    for it in items {
        let (c, s) = (Some(cat(it)), sel(it) as usize);
        match v.iter_mut().find(|g| g.0 == c) {
            Some(g) => {
                g.1 += s;
                g.2 += 1;
            }
            None => v.push((c, s, 1)),
        }
    }
    v
}

/// 소유자만 읽을 수 있게(0600) 파일 저장. 민감 파일을 꺼낼 수도 있으므로.
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?.write_all(data)
}

/// Safari 내보내기 항목 바로 아래 빨간 경고 (암호·카드가 평문으로 저장됨)
fn safari_warn<E: ParentElement>(list: E, id: &str) -> E {
    if id != "export_safari" {
        return list;
    }
    list.child(div().ml(px(40.)).px_2().text_xs().text_color(theme::danger()).child(tr(M::SafariPlainWarn)))
}

/// 직접 내보내기 '방법' 버튼 (물음표 아이콘, 말풍선 '방법')
/// 안내 문구 꾸미기: `…`(경로·파일명·키)는 배경색, **…**(눌러야 할 메뉴·버튼)은 굵게. 표시 문자는 지운다.
fn rich_text(text: &str) -> StyledText {
    let (mut plain, mut spans) = (String::new(), Vec::new());
    let (mut code, mut bold): (Option<usize>, Option<usize>) = (None, None);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let (mark, style, len) = if rest.starts_with("**") {
            (&mut bold, gpui::HighlightStyle { font_weight: Some(gpui::FontWeight::BOLD), ..Default::default() }, 2)
        } else if c == '`' {
            (&mut code, gpui::HighlightStyle { background_color: Some(theme::active().into()), ..Default::default() }, 1)
        } else {
            plain.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        };
        rest = &rest[len..];
        match mark.take() {
            Some(start) => spans.push((start..plain.len(), style)),
            None => *mark = Some(plain.len()),
        }
    }
    StyledText::new(plain).with_highlights(spans)
}

fn guide_btn(id: &str, rel: &str, cx: &mut Context<MacPack>) -> Stateful<Div> {
    let (id, rel) = (id.to_string(), rel.to_string());
    icon_btn(format!("guide-{id}"), "icons/help.svg", tr(M::HowTo)).on_click(cx.listener(move |this, _, _, cx| {
        cx.stop_propagation();
        this.show_guide(&id, &rel, cx);
    }))
}

fn mini_btn(id: impl Into<SharedString>, label: &'static str) -> Stateful<Div> {
    div()
        .id(id.into())
        .tabbable()
        .px_2()
        .rounded_md()
        .text_sm()
        .bg(theme::active())
        .hover(|s| s.opacity(0.85))
        .child(label)
}

/// 아이콘만 있는 둥근 버튼. 마우스를 올리면 `tip` 을 말풍선으로 보여준다.
fn icon_btn(id: impl Into<SharedString>, icon: &'static str, tip: &'static str) -> Stateful<Div> {
    div()
        .id(id.into())
        .tabbable()
        .size_7()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .hover(|s| s.bg(theme::active()))
        .child(gpui::svg().path(icon).size_4().text_color(theme::muted()))
        .tooltip(move |_, cx| cx.new(|_| Tooltip(tip)).into())
}

/// Finder 에서 열기 아이콘: 폴더는 열고, 파일은 선택한 채로 보여 준다.
fn finder_btn(id: String, p: PathBuf) -> Stateful<Div> {
    icon_btn(id, "icons/folder.svg", tr(M::OpenInFinder)).on_click(move |_, _, cx| {
        cx.stop_propagation(); // 행 클릭(체크 토글)으로 번지지 않게
        if p.is_dir() { mac::open_path(&p) } else { mac::reveal_path(&p) }
    })
}

struct Tooltip(&'static str);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_sm()
            .border_1()
            .border_color(theme::border())
            .bg(theme::panel())
            .text_color(theme::text())
            .text_xs()
            .shadow_sm()
            .child(self.0)
    }
}

/// 앱에 넣어 둔 아이콘 (gpui `svg().path(..)` 가 여기서 읽는다)
struct Assets;

impl gpui::AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        Ok(match path {
            "icons/folder.svg" => Some(include_bytes!("../assets/icons/folder.svg").as_slice().into()),
            "icons/help.svg" => Some(include_bytes!("../assets/icons/help.svg").as_slice().into()),
            "icons/eye.svg" => Some(include_bytes!("../assets/icons/eye.svg").as_slice().into()),
            "icons/eye-off.svg" => Some(include_bytes!("../assets/icons/eye-off.svg").as_slice().into()),
            "icons/copy.svg" => Some(include_bytes!("../assets/icons/copy.svg").as_slice().into()),
            "icons/trash.svg" => Some(include_bytes!("../assets/icons/trash.svg").as_slice().into()),
            _ => None,
        })
    }
    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(["folder", "help", "eye", "eye-off", "copy", "trash"].map(|n| format!("icons/{n}.svg").into()).to_vec())
    }
}

fn checkbox(on: bool) -> impl IntoElement {
    div()
        .size_5()
        .rounded_sm()
        .border_1()
        .border_color(theme::border())
        .bg(if on { rgb(0x3b82f6) } else { theme::panel() })
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(0xffffff))
        .child(if on { "✓" } else { "" })
}

fn radio(on: bool) -> impl IntoElement {
    div()
        .size_4()
        .rounded_full()
        .border_1()
        .border_color(theme::border())
        .flex()
        .items_center()
        .justify_center()
        .when(on, |d| d.border_color(rgb(0x3b82f6)).child(div().size_2().rounded_full().bg(rgb(0x3b82f6))))
}

fn button(id: &'static str, label: &'static str, primary: bool) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .tabbable()
        .px_4()
        .py_2()
        .rounded_md()
        .bg(if primary { rgb(0x2563eb) } else { theme::active() })
        .hover(|s| s.opacity(0.85))
        .text_color(if primary { rgb(0xffffff) } else { theme::text() })
        .child(label)
}

impl Render for MacPack {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply(cx);
        self.save_selection();
        // 포커스된 요소가 사라지면(예: '제거') 창 루트로 돌려 Tab·단축키가 계속 동작하게
        if w.focused(cx).is_none() {
            w.focus(&self.focus);
        }
        let tab_btn = |id: &'static str, label: &'static str, tab: Tab, cur: Tab, cx: &mut Context<Self>| {
            div()
                .id(id)
                .tabbable()
                .flex_1()
                .flex()
                .justify_center()
                .px_4()
                .py_1()
                .rounded_md()
                .when(tab == cur, |d| d.bg(theme::segment()).shadow_sm())
                .when(tab != cur, |d| d.hover(|s| s.bg(theme::active())))
                .text_color(if tab == cur { theme::text() } else { theme::muted() })
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = tab;
                    this.revealed.clear();
                    cx.notify();
                }))
        };

        if self.vault.is_none() {
            let lock = self.render_lock(w, cx);
            return tab_navigation(div(), cx)
                .size_full()
                .track_focus(&self.focus)
                .bg(theme::bg())
                .text_color(theme::text())
                .p_4()
                .child(lock)
                .into_any_element();
        }
        let body = match self.tab {
            _ if self.viewer.is_some() => self.render_viewer(cx).into_any_element(),
            Tab::Backup => self.render_backup(cx).into_any_element(),
            Tab::Restore => self.render_restore(cx).into_any_element(),
            Tab::Serials => self.render_serials(cx).into_any_element(),
            Tab::Help => self.render_help(cx).into_any_element(),
        };

        let modal = settings_open(cx);
        tab_navigation(div(), cx)
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if settings_open(cx) {
                    return; // 설정 창이 열려 있는 동안은 메인 창 단축키 무시
                }
                // ⌘⇧[ / ⌘⇧]: 자판·입력기에 따라 "[" 또는 "{" 로 들어오므로 키 이름으로 직접 판단
                let k = &e.keystroke;
                if k.modifiers.platform {
                    let d = match k.key.as_str() {
                        "[" | "{" => -1,
                        "]" | "}" => 1,
                        _ => 0,
                    };
                    if d != 0 {
                        this.tab = this.tab.step(d);
                        this.revealed.clear();
                        cx.notify();
                        return;
                    }
                }
                if e.keystroke.key == "escape" && this.viewer.take().is_some() {
                    cx.notify();
                }
            }))
            .bg(theme::bg())
            .text_color(theme::text())
            .flex()
            .flex_col()
            .p_4()
            .gap_3()
            .child(
                // 탭 묶음: macOS 세그먼트 컨트롤처럼 한 상자 안에서 선택된 탭만 떠 보이게
                div()
                    .flex()
                    .child(div()
                    .flex()
                    .w(px(480.))
                    .p(px(3.))
                    .gap(px(2.))
                    .rounded_lg()
                    .bg(theme::panel())
                    .child(tab_btn("tab-backup", tr(M::Backup), Tab::Backup, self.tab, cx))
                    .child(tab_btn("tab-restore", tr(M::Restore), Tab::Restore, self.tab, cx))
                    .child(tab_btn("tab-serials", tr(M::Serials), Tab::Serials, self.tab, cx))
                    .child(tab_btn("tab-help", tr(M::Help), Tab::Help, self.tab, cx))),
            )
            .child(div().flex_1().overflow_hidden().child(body))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .p_2()
                    .rounded_md()
                    .bg(theme::panel())
                    .text_sm()
                    .child(div().flex_1().min_w(px(0.)).child(match self.tab {
                        Tab::Backup => self.backup_status.clone(),
                        Tab::Restore => self.restore_status.clone(),
                        Tab::Serials => self.serials_status.clone(),
                        Tab::Help => self.help_status.clone(),
                    }))
                    // 백업 직후: 만든 백업 파일을 Finder 에서 보여 준다
                    .when_some(
                        self.backup_done.as_ref().filter(|(m, _)| self.tab == Tab::Backup && *m == self.backup_status),
                        |d, (_, f)| d.child(finder_btn("reveal-backup".into(), f.clone()).flex_none()),
                    ),
            )
            // 설정 창이 열려 있으면 메인 창을 덮어 클릭을 막고(모달), 누르면 설정 창을 앞으로
            .when(modal, |d| {
                d.child(
                    div()
                        .id("modal-cover")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .occlude()
                        .bg(rgba(0x0000_0030))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| SettingsView::open(cx)),
                )
            })
            .into_any_element()
    }
}

impl MacPack {
    fn render_viewer(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        // 설정에서 뷰어 테마를 바꿨거나 앱 테마가 바뀌었으면(자동일 때) 다시 강조한다
        if self.viewer.as_ref().is_some_and(|v| v.theme != highlight::current_theme()) {
            let v = self.viewer.take().unwrap();
            self.viewer = highlight::view(&v.title, &v.file_name, v.data);
        }
        let Some(v) = self.viewer.as_ref() else { return div() };
        let code = StyledText::new(v.text.clone()).with_highlights(v.highlights.clone());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .size_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    // 경로가 길면 제목만 줄이고 버튼은 늘 보이게
                    .child(div().flex_1().min_w(px(0.)).truncate().text_lg().child(v.title.clone()))
                    .child(button("viewer-save", tr(M::Save), false).flex_none().on_click(cx.listener(|this, _, _, cx| {
                        this.save_viewer(cx);
                    })))
                    .child(button("viewer-close", tr(M::Close), false).flex_none().on_click(cx.listener(|this, _, _, cx| {
                        this.viewer = None;
                        cx.notify();
                    }))),
            )
            .child(
                div()
                    .id("viewer-body")
                    .flex_1()
                    .overflow_y_scroll()
                    .p_3()
                    .rounded_md()
                    .bg(v.bg)
                    .font_family(highlight::font())
                    .text_size(px(highlight::font_size()))
                    .child(code),
            )
    }

    /// 사용자 지정 그룹의 한 항목: [체크] 경로 … [제거] / 그 아래 이름·설명 입력란
    fn custom_row(&mut self, item: &Item, cx: &mut Context<Self>) -> Div {
        let name = self.custom_input(item, cx);
        let id = item.id;
        let abs = item.abs_path(&self.home);
        let home = &self.home;
        let size = *self.custom_sizes.entry(id).or_insert_with(|| backup_size(home, std::slice::from_ref(item), &HashSet::new()));
        // 파일이면 '보기'(텍스트, 앱 안 뷰어) / '열기'(바이너리, 기본 앱). 폴더는 없음.
        let view_label = abs.is_file().then(|| {
            let bin = *self.binary.entry(abs.clone()).or_insert_with(|| is_binary_file(&abs));
            if bin { tr(M::Open) } else { tr(M::View) }
        });
        // 1줄: 체크박스 · 이름 · 보기/열기 · 제거 · Finder에서 보기 (입력란을 누를 때 체크가 바뀌지 않도록 체크박스만 누를 수 있다)
        // 2줄: 경로 · 크기
        div()
            .flex()
            .flex_col()
            .gap_1()
            .pb_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .child(div().id(id).tabbable().rounded_sm().child(checkbox(self.selected.contains(id))).on_click(cx.listener(
                        move |this, _, _, cx| {
                            if !this.selected.remove(id) {
                                this.selected.insert(id);
                            }
                            cx.notify();
                        },
                    )))
                    .child(div().flex_1().min_w(px(0.)).child(name))
                    .when_some(view_label, |d, label| {
                        let it = item.clone();
                        d.child(mini_btn(format!("cview-{id}"), label).on_click(cx.listener(move |this, _, _, cx| {
                            this.view_local(it.clone(), cx);
                        })))
                    })
                    .child(mini_btn(format!("rm-{id}"), tr(M::Remove)).on_click({
                        let label = item.label;
                        cx.listener(move |this, _, _, cx| this.confirm_remove_custom(id, label, cx))
                    }))
                    .child(finder_btn(format!("reveal-{id}"), abs)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .pl(px(36.))
                    .pr_2()
                    .text_sm()
                    .text_color(theme::muted())
                    .child(div().min_w(px(0.)).truncate().child(display_path(item.rel_path)))
                    .child(fmt_size(size)),
            )
    }

    fn render_backup(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let grp = self.backup_group;
        let mut list = div().id("backup-list").flex().flex_col().gap_1().size_full().overflow_y_scroll().track_scroll(&self.backup_scroll);
        let mut last_cat = None;
        // 전체: 맨 위, 그룹: 그룹 제목 바로 아래
        let mut bar = Some(self.select_bar(false, cx));
        if grp.is_none() {
            list = list.child(bar.take().unwrap());
        }
        // 카탈로그 순서대로, 이 Mac 에 없는 항목도 회색으로 끼워 보여 준다 (선택 불가)
        let present: HashMap<&str, Item> = self.items.iter().map(|i| (i.id, i.clone())).collect();
        let rows: Vec<(Item, bool)> = default_catalog()
            .into_iter()
            .filter_map(|i| match present.get(i.id) {
                Some(p) => Some((p.clone(), true)),
                // 직접 내보내기 항목은 아직 내보내지 않았어도 앱이 있으면 안내를 위해 보여 준다
                None => (self.show_missing || (i.category == Category::Manual && export_app_installed(i.id, &self.home)))
                    .then_some((i, false)),
            })
            .chain(self.items.iter().filter(|i| i.category == Category::Custom).map(|i| (i.clone(), true)))
            .collect();
        for (item, exists) in rows {
            if grp.is_some_and(|g| g != item.category) {
                continue;
            }
            if last_cat != Some(item.category) {
                last_cat = Some(item.category);
                list = list.child(section_header(item.category.label()));
                if let Some(b) = bar.take() {
                    list = list.child(b);
                }
            }
            if !exists {
                let manual = item.category == Category::Manual;
                // 직접 내보내기 항목은 아직 체크할 게 없으니, 누르면 내보내는 방법을 보여 준다
                let (gid, grel) = (item.id, item.rel_path);
                list = list.child(
                    div()
                        .id(SharedString::from(format!("missing-{}", item.id)))
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .when(manual, |d| {
                            d.tabbable().rounded_md().hover(|s| s.bg(theme::panel())).on_click(cx.listener(
                                move |this, _, _, cx| this.show_guide(gid, grel, cx),
                            ))
                        })
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .items_center()
                                .gap_2()
                                .opacity(0.45)
                                .child(checkbox(false))
                                .child(item_label(item.label.to_string(), Some(display_path(item.rel_path))))
                                .child(div().text_xs().text_color(theme::muted()).child(tr(if manual {
                                    M::NotExported
                                } else {
                                    M::NotPresent
                                }))),
                        )
                        .when(manual, |d| d.child(guide_btn(item.id, item.rel_path, cx)))
                        // 내보낼 폴더가 있으면(앱 시작 때 만듦) 바로 열어 파일을 넣을 수 있게
                        .when(manual && item.abs_path(&self.home).is_dir(), |d| {
                            d.child(finder_btn(format!("finder-{}", item.id), item.abs_path(&self.home)))
                        }),
                );
                list = safari_warn(list, item.id);
                continue;
            }
            // 사용자 지정 그룹: 이름·설명을 바로 적고 고치는 행
            if grp == Some(Category::Custom) {
                list = list.child(self.custom_row(&item, cx));
                continue;
            }
            let on = self.selected.contains(item.id);
            let id = item.id;
            let abs = item.abs_path(&self.home);
            let viewable = !item.sensitive && (is_generated(id) || abs.is_file());
            let binary = viewable && !is_generated(id) && *self.binary.entry(abs.clone()).or_insert_with(|| is_binary_file(&abs));
            list = list.child(
                div()
                    .id(id)
                    .tabbable()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .hover(|s| s.bg(theme::panel()))
                    .child(checkbox(on))
                    .child(item_label(item.label.to_string(), (item.category == Category::Custom).then(|| custom_sub(item.rel_path, item.label)).flatten()))
                    .child(div().when(item.sensitive, |d| {
                        d.text_xs().text_color(theme::warn()).child(tr(M::Sensitive))
                    }))
                    .when(item.category == Category::Custom, |d| {
                        let label = item.label;
                        d.child(div().flex_1()).child(mini_btn(format!("rm-{id}"), tr(M::Remove)).on_click(cx.listener(
                            move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.confirm_remove_custom(id, label, cx);
                            },
                        )))
                    })
                    // 파일 하나짜리 비민감 항목은 원본을 바로 열어 볼 수 있다 (복원 탭 '보기'와 같은 기준)
                    // 바이너리는 '열기'(기본 앱), 나머지는 '보기'(앱 안 뷰어)
                    .when(viewable, |d| {
                        let it = item.clone();
                        let label = if binary { tr(M::Open) } else { tr(M::View) };
                        d.child(div().flex_1()).child(mini_btn(format!("lview-{id}"), label).on_click(cx.listener(
                            move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.view_local(it.clone(), cx);
                            },
                        )))
                    })
                    .when_some(self.sub_files.get(id), |d, files| {
                        d.child(toggle_btn(format!("{id}-toggle").into(), self.open.contains(id), files.len()).on_click(
                            cx.listener(move |this, _, _, cx| {
                                if !this.open.remove(id) {
                                    this.open.insert(id);
                                }
                                cx.stop_propagation(); // 행 클릭(체크 토글)으로 번지지 않게
                                cx.notify();
                            }),
                        ))
                    })
                    // 맨 오른쪽: Finder 에서 열기 (생성 항목은 백업 때 만드는 파일이라 없음)
                    .when(!is_generated(id), |d| {
                        let p = abs.clone();
                        d.when(!viewable, |d| d.child(div().flex_1()))
                            .when(item.category == Category::Manual, |d| d.child(guide_btn(id, item.rel_path, cx)))
                            .child(finder_btn(format!("finder-{id}"), p))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.selected.remove(id) {
                            this.selected.insert(id);
                        }
                        cx.notify();
                    })),
            );
            list = safari_warn(list, id);
            // SSH 등은 체크 여부와 상관없이 펼쳐서 파일을 하나씩 고를 수 있다
            if self.open.contains(id) {
                for (name, _) in self.sub_files.get(id).cloned().unwrap_or_default() {
                    let rel = PathBuf::from(item.rel_path).join(&name);
                    let file_on = !self.excluded.contains(&rel);
                    let abs = source_path(&self.home, &rel.to_string_lossy());
                    // 민감하지 않은 항목의 파일은 '보기'(텍스트·plist) / '열기'(바이너리).
                    let view = (!item.sensitive && abs.is_file()).then(|| {
                        let bin = *self.binary.entry(abs.clone()).or_insert_with(|| is_binary_file(&abs));
                        if bin { tr(M::Open) } else { tr(M::View) }
                    });
                    let sub = (rel.to_string_lossy().into_owned(), name.clone());
                    // Automator 워크플로는 폴더(번들)라 '보기' 대신 Automator 로 연다
                    let workflow = (name.ends_with(".workflow") && abs.is_dir()).then(|| abs.clone());
                    list = list.child(
                        sub_row(format!("{id}-{name}"), key_label(&name), file_on, !on)
                            .when_some(view, |d, label| {
                                d.child(div().flex_1()).child(mini_btn(format!("sview-{id}-{name}"), label).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.view_local(custom_item(&sub.0, &sub.1), cx);
                                    }),
                                ))
                            })
                            .when_some(workflow, |d, wf| {
                                d.child(div().flex_1()).child(mini_btn(format!("wf-{id}-{name}"), tr(M::Open)).on_click(
                                    move |_, _, cx| {
                                        cx.stop_propagation();
                                        mac::open_with("Automator", &wf);
                                    },
                                ))
                            })
                            .on_click(
                            cx.listener(move |this, _, _, cx| {
                                if !this.excluded.remove(&rel) {
                                    this.excluded.insert(rel.clone());
                                } else {
                                    this.selected.insert(id); // 파일을 고르면 상위 항목도 선택
                                }
                                cx.notify();
                            }),
                        ),
                    );
                }
            }
        }

        // 보관함·음원은 담지 않으니 그룹 화면 아래에 다른 디스크로 옮기는 방법을 적어 둔다
        if grp == Some(Category::Music) {
            list = list.child(
                div()
                    .mt_3()
                    .mx_2()
                    .p_3()
                    .rounded_md()
                    .bg(theme::panel())
                    .text_sm()
                    .child(rich_text(&tr(M::GuideMusicLibrary).replace("{0}", "~/Music/Music"))),
            );
        }
        if grp == Some(Category::Custom) {
            // Finder 에서 파일·폴더를 끌어 놓아도 추가된다
            list = list
                .drag_over::<ExternalPaths>(|s, _, _, _| s.bg(theme::active()))
                .on_drop(cx.listener(|this, p: &ExternalPaths, _, cx| {
                    this.add_custom_paths(p.paths().to_vec());
                    cx.notify();
                }));
            if last_cat.is_none() {
                list = list.child(section_header(Category::Custom.label())).child(
                    div().px_2().py_2().text_color(theme::muted()).child(tr(M::CustomEmpty)),
                );
            }
            list = list.child(
                div().flex().mt_2().px_2().child(
                    button("add-custom", tr(M::AddCustom), false)
                        .on_click(cx.listener(|this, _, _, cx| this.add_custom(cx))),
                ),
            );
        }
        let mut groups = groups(&self.items, |i| i.category, |i| self.selected.contains(i.id));
        // 없는 항목만 있는 카테고리·사용자 지정도 사이드바에 둔다 (0/0)
        let missing_cats: Vec<Category> =
            if self.show_missing { default_catalog().iter().map(|i| i.category).collect() } else { vec![] };
        for c in missing_cats.into_iter().chain([Category::Manual, Category::Custom]) {
            if !groups.iter().any(|g| g.0 == Some(c)) {
                groups.push((Some(c), 0, 0));
            }
        }
        groups.sort_by_key(|g| g.0); // None(전체) 먼저, 나머지는 카테고리 순
        let sidebar = self.sidebar(groups, grp, false, cx);
        div()
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .child(split(sidebar, list))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().flex_1())
                    .child(
                        button("do-backup", tr(M::Backup), true)
                            .on_click(cx.listener(|this, _, _, cx| this.start_backup(cx))),
                    ),
            )
    }

    fn serial_input(&mut self, id: &'static str, ph: &'static str, cx: &mut Context<Self>) -> Entity<TextInput> {
        self.inputs.entry(id).or_insert_with(|| cx.new(|cx| TextInput::new("", ph, cx))).clone()
    }

    /// 잠금 화면 암호 입력란 (가림). 새로 만들면 첫 칸에 포커스, Enter 로 잠금 해제.
    fn pass_input(&mut self, id: &'static str, ph: &'static str, w: &mut Window, cx: &mut Context<Self>) -> Entity<TextInput> {
        if let Some(e) = self.inputs.get(id) {
            return e.clone();
        }
        let e = cx.new(|cx| TextInput::new("", ph, cx).masked());
        cx.subscribe(&e, |this, _, _: &input::Submit, cx| this.unlock(cx)).detach();
        if id == "lock-pass" {
            w.focus(&gpui::Focusable::focus_handle(&e, cx));
        }
        self.inputs.insert(id, e.clone());
        e
    }

    fn clear_lock_inputs(&mut self) {
        self.inputs.remove("lock-pass");
        self.inputs.remove("lock-confirm");
    }

    /// 앱 암호로 보관함을 열어 확인한다. 처음이면 두 칸이 같을 때 그 암호로 빈 보관함을 만든다.
    fn unlock(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let text = |id| self.inputs.get(id).map(|e| e.read(cx).text().to_string()).unwrap_or_default();
        let (p, c) = (text("lock-pass"), text("lock-confirm"));
        let path = self.home.join(VAULT_REL);
        let first = !path.exists();
        if p.is_empty() || (first && p != c) {
            self.lock_status = tr(if p.is_empty() { M::AppPassPrompt } else { M::PassMismatch }).into();
            self.inputs.remove("lock-confirm");
            cx.notify();
            return;
        }
        self.busy = true;
        self.lock_status = tr(M::AppPassChecking).into();
        cx.notify();
        let pw = SecretString::from(p);
        let task = cx.background_spawn(async move {
            if first {
                vault::save(&path, &[], &pw).map(|_| (pw, Vec::new())).map_err(|e| format!("{e:#}"))
            } else {
                vault::load(&path, &pw)
                    .map(|l| (pw, l))
                    .map_err(|e| if is_wrong_pass(&e) { tr(M::WrongPass).to_string() } else { format!("{e:#}") })
            }
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match r {
                    Ok(v) => {
                        this.vault = Some(v);
                        this.clear_lock_inputs();
                        this.lock_status = "".into();
                    }
                    Err(e) => {
                        this.lock_status = e.into();
                        this.inputs.remove("lock-pass"); // 비우고 다시 입력
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 앱 암호를 잊었을 때: 열 수 없는 보관함을 옆으로 옮겨 두고 새 암호를 정하게 한다.
    fn reset_app_pass(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let path = self.home.join(VAULT_REL);
        let task = cx.background_spawn(async move {
            mac::confirm(tr(M::ResetAppPassConfirm), tr(M::Reset)).then(|| vault::set_aside(&path).map_err(|e| format!("{e:#}")))
        });
        cx.spawn(async move |this, cx| {
            let Some(r) = task.await else { return };
            this.update(cx, |this, cx| {
                if r.is_ok() {
                    // 옛 암호의 힌트는 새 암호와 맞지 않는다
                    write_setting(HINT_FILE, None);
                }
                this.lock_status = match r {
                    Ok(p) => trf(M::AppPassResetDone, &[&p.display()]),
                    Err(e) => e,
                }
                .into();
                this.clear_lock_inputs();
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 앱을 열면 먼저 보이는 화면: 앱 암호 입력 (처음이면 정하기)
    fn render_lock(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let exists = self.home.join(VAULT_REL).exists();
        let pass = self.pass_input("lock-pass", tr(M::AppPassPh), w, cx);
        let confirm = (!exists).then(|| self.pass_input("lock-confirm", tr(M::AppPassConfirmPh), w, cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .child(div().text_2xl().font_weight(FontWeight::BOLD).child("MacPack"))
            .child(
                div()
                    .max_w(px(440.))
                    .text_center()
                    .text_color(theme::muted())
                    .child(tr(if exists { M::AppPassPrompt } else { M::AppPassIntro }))
                    .when(!exists, |d| {
                        d.child(div().font_weight(FontWeight::BOLD).text_color(theme::critical()).child(tr(M::AppPassWarn)))
                    }),
            )
            .child(div().w(px(320.)).flex().flex_col().gap_2().child(pass).children(confirm))
            .child(
                button("unlock", tr(if exists { M::Unlock } else { M::SetAppPass }), true)
                    .on_click(cx.listener(|this, _, _, cx| this.unlock(cx))),
            )
            // 설정 창에서 정한 힌트: 버튼을 눌렀을 때만 보인다
            .when_some(read_setting(HINT_FILE).filter(|_| exists), |d, hint| {
                d.child(mini_btn("show-hint", tr(M::PassHint)).on_click(cx.listener(|this, _, _, cx| {
                    this.show_hint = !this.show_hint;
                    cx.notify();
                })))
                .when(self.show_hint, |d| {
                    d.child(div().max_w(px(440.)).text_sm().text_color(theme::muted()).child(trf(M::HintLabel, &[&hint])))
                })
            })
            .when(exists, |d| {
                d.child(
                    mini_btn("forgot-pass", tr(M::ForgotAppPass))
                        .on_click(cx.listener(|this, _, _, cx| this.reset_app_pass(cx))),
                )
            })
            .child(div().max_w(px(440.)).text_center().text_sm().child(self.lock_status.clone()))
    }

    /// 목록을 암호화해 저장하고, 성공하면 화면 목록을 바꾼다. `clear` 면 추가 입력란을 비운다.
    fn save_vault(&mut self, list: Vec<Entry>, clear: bool, cx: &mut Context<Self>) {
        let Some((pw, _)) = &self.vault else { return };
        let (pw, path) = (pw.clone(), self.home.join(VAULT_REL));
        self.busy = true;
        let task = cx.background_spawn(async move { vault::save(&path, &list, &pw).map(|_| list).map_err(|e| format!("{e:#}")) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                this.busy = false;
                match r {
                    Ok(list) => {
                        if let Some(v) = &mut this.vault {
                            v.1 = list;
                        }
                        this.revealed.clear();
                        if clear {
                            this.inputs.remove("serial-app");
                            this.inputs.remove("serial-key");
                        }
                        this.serials_status = tr(M::SerialSaved).into();
                    }
                    Err(e) => this.serials_status = e.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn add_serial(&mut self, cx: &mut Context<Self>) {
        let (Some(a), Some(k), Some((_, list))) = (self.inputs.get("serial-app"), self.inputs.get("serial-key"), &self.vault) else {
            return;
        };
        let (app, key) = (a.read(cx).text().trim().to_string(), k.read(cx).text().trim().to_string());
        if self.busy || app.is_empty() || key.is_empty() {
            if !self.busy {
                self.serials_status = tr(M::SerialNeedBoth).into();
                cx.notify();
            }
            return;
        }
        let mut list = list.clone();
        list.push(Entry { app, key });
        list.sort_by_key(|e| e.app.to_lowercase());
        self.save_vault(list, true, cx);
        cx.notify();
    }

    fn remove_serial(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(app) = self.vault.as_ref().and_then(|v| v.1.get(i)).map(|e| e.app.clone()) else { return };
        if self.busy {
            return;
        }
        let task = cx.background_spawn(async move { mac::confirm(&trf(M::SerialRemoveConfirm, &[&app]), tr(M::Delete)) });
        cx.spawn(async move |this, cx| {
            if task.await {
                this.update(cx, |this, cx| {
                    let Some((_, list)) = &this.vault else { return };
                    let mut list = list.clone();
                    list.remove(i);
                    this.save_vault(list, false, cx);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn render_serials(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let col = div().flex().flex_col().gap_3().size_full();
        let Some((_, list)) = &self.vault else { return col };
        let mut rows = div().id("serial-list").flex().flex_col().gap_1().flex_1().overflow_y_scroll();
        if list.is_empty() {
            rows = rows.child(div().px_2().text_color(theme::muted()).child(tr(M::SerialEmpty)));
        }
        for (i, e) in list.iter().enumerate() {
            let (app, key) = (e.app.clone(), e.key.clone());
            let shown = self.revealed.contains(&i);
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .child(div().w(px(200.)).flex_none().truncate().child(app.clone()))
                    // 기본은 가림 (길이도 드러나지 않게 고정 길이). 복사는 가린 채로도 된다.
                    .child(code_box(if shown { key.clone() } else { "•".repeat(12) }))
                    .child(icon_btn(format!("sshow-{i}"), if shown { "icons/eye-off.svg" } else { "icons/eye.svg" },
                        tr(if shown { M::Hide } else { M::View })).flex_none().on_click(
                        cx.listener(move |this, _, _, cx| {
                            if !this.revealed.remove(&i) {
                                this.revealed.insert(i);
                            }
                            cx.notify();
                        }),
                    ))
                    .child(icon_btn(format!("scopy-{i}"), "icons/copy.svg", tr(M::Copy)).flex_none().on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(key.clone()));
                        this.serials_status = trf(M::SerialCopied, &[&app]).into();
                        cx.notify();
                    })))
                    .child(icon_btn(format!("sdel-{i}"), "icons/trash.svg", tr(M::Delete)).flex_none().on_click(cx.listener(move |this, _, _, cx| {
                        this.remove_serial(i, cx);
                    }))),
            );
        }
        let app_in = self.serial_input("serial-app", tr(M::SerialAppPh), cx);
        let key_in = self.serial_input("serial-key", tr(M::SerialKeyPh), cx);
        col.child(rows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(200.)).flex_none().child(app_in))
                    .child(div().flex_1().min_w(px(0.)).child(key_in))
                    .child(button("serial-add", tr(M::Add), true).on_click(cx.listener(|this, _, _, cx| this.add_serial(cx)))),
            )
    }

    /// 도움말: 복원 후 직접 실행해야 하는 명령 예시 (복사만). 키별 실행은 복원 탭에.
    fn render_help(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = div()
            .id("help-list")
            .flex()
            .flex_col()
            .gap_2()
            .size_full()
            .overflow_y_scroll()
            .child(div().px_2().text_sm().text_color(theme::muted()).child(tr(M::HelpKeychainNote)));
        let groups = help_groups();
        let cur = self.help_group;
        let total: usize = groups.iter().map(|g| g.1.len()).sum();
        let mut sidebar = div()
            .flex()
            .flex_col()
            .gap_1()
            .w(px(180.))
            .flex_none()
            .child(side_row("hgrp-all".into(), tr(M::All), total.to_string(), cur.is_none()).on_click(
                cx.listener(|this, _, _, cx| {
                    this.help_group = None;
                    cx.notify();
                }),
            ));
        for (g, (title, cmds)) in groups.iter().enumerate() {
            sidebar = sidebar.child(side_row(format!("hgrp-{g}"), title, cmds.len().to_string(), cur == Some(g)).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.help_group = Some(g);
                    cx.notify();
                }),
            ));
        }
        for (g, (title, cmds)) in groups.into_iter().enumerate() {
            if cur.is_some_and(|c| c != g) {
                continue;
            }
            list = list.child(section_header(title));
            for (i, (desc, cmd)) in cmds.into_iter().enumerate() {
                list = list.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_2()
                        .pb_1()
                        .child(div().text_sm().child(desc))
                        .child(div().flex().items_center().gap_2().child(code_box(cmd.into())).child(
                            mini_btn(format!("copy-{g}-{i}"), tr(M::Copy))
                                .flex_none()
                                .on_click(cx.listener(move |this, _, _, cx| this.copy_cmd(cmd, cx))),
                        )),
                );
            }
        }
        // split 의 flex_1 이 먹으려면 부모가 flex 여야 한다 (아니면 내용 높이로 커져 스크롤이 안 됨)
        div().flex().flex_col().size_full().child(split(sidebar, list))
    }

    fn set_status(&mut self, msg: SharedString) {
        match self.tab {
            Tab::Backup => self.backup_status = msg,
            Tab::Restore => self.restore_status = msg,
            Tab::Serials => self.serials_status = msg,
            Tab::Help => self.help_status = msg,
        }
    }

    fn copy_cmd(&mut self, cmd: &str, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(cmd.to_string()));
        self.set_status(trf(M::Copied, &[&cmd]).into());
        cx.notify();
    }

    fn render_restore(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        // Finder 에서 백업 파일을 끌어 놓아도 열린다
        let mut col = div()
            .id("restore-tab")
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .drag_over::<ExternalPaths>(|s, _, _, _| s.bg(theme::active()))
            .on_drop(cx.listener(|this, p: &ExternalPaths, _, cx| {
                if let Some(path) = p.paths().first() {
                    this.open_archive(path.clone(), cx);
                }
            }))
            .child(
            div().flex().child(
                button("pick-archive", tr(M::OpenBackupFile), false)
                    .on_click(cx.listener(|this, _, _, cx| this.pick_archive(cx))),
            ),
        );
        if let Some(st) = &self.restore {
            let mut list = div().id("restore-list").flex().flex_col().gap_1().size_full().overflow_y_scroll().track_scroll(&self.restore_scroll);
            let mut last_cat = None;
            let mut bar = Some(self.select_bar(true, cx));
            if st.group.is_none() {
                list = list.child(bar.take().unwrap());
            }
            for it in &st.items {
                let cat = category_of(&it.id);
                if st.group.is_some_and(|g| g != cat) {
                    continue;
                }
                if last_cat != Some(cat) {
                    last_cat = Some(cat);
                    list = list.child(section_header(cat.label()));
                    if let Some(b) = bar.take() {
                        list = list.child(b);
                    }
                }
                let on = st.selected.contains(&it.id);
                let id: SharedString = it.id.clone().into();
                let id2 = it.id.clone();
                list = list.child(
                    div()
                        .id(id)
                        .tabbable()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .hover(|s| s.bg(theme::panel()))
                        .child(checkbox(on))
                        .child(item_label(
                            label_of(&it.id).map_or(it.label.clone(), String::from),
                            (cat == Category::Custom).then(|| custom_sub(&it.rel_path, &it.label)).flatten(),
                        ))
                        // 파일 하나짜리 항목(Brewfile, .zshrc 등)은 복원 없이 내용만 꺼내 볼 수 있다.
                        // 민감 항목은 임시 폴더에 평문 사본이 남지 않도록 '보기' 없이 '저장…'만.
                        .when(it.files.len() == 1, |d| {
                            let (f1, f2) = (it.files[0].clone(), it.files[0].clone());
                            d.child(div().flex_1())
                                .when(!it.sensitive, |d| {
                                    let label = if st.binary.contains(&f1) { tr(M::Open) } else { tr(M::View) };
                                    d.child(mini_btn(format!("view-{}", it.id), label).on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.export_file(f1.clone(), true, cx);
                                        },
                                    )))
                                })
                                .child(mini_btn(format!("save-{}", it.id), tr(M::Save)).on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.export_file(f2.clone(), false, cx);
                                    },
                                )))
                        })
                        .when(EXPANDABLE.contains(&it.id.as_str()), |d| {
                            let id3 = it.id.clone();
                            d.child(toggle_btn(format!("r{}-toggle", it.id).into(), st.open.contains(&it.id), it.files.len()).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(st) = &mut this.restore {
                                        if !st.open.remove(&id3) {
                                            st.open.insert(id3.clone());
                                        }
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            ))
                        })
                        // 직접 내보내기: 복원 후 앱에서 가져오는 방법
                        .when(export_guide(&it.id).is_some(), |d| {
                            d.when(it.files.len() != 1, |d| d.child(div().flex_1()))
                                .child(guide_btn(&it.id, &it.rel_path, cx))
                        })
                        // 사용자 지정 항목: 백업에 든 파일·폴더를 백업 위치 아래에 꺼내 Finder 에서 보여 준다 (복원하지 않고 열어 보거나 지울 수 있게)
                        .when(cat == Category::Custom, |d| {
                            let rel = it.rel_path.clone();
                            d.when(it.files.len() != 1, |d| d.child(div().flex_1())).child(
                                icon_btn(format!("rfinder-{}", it.id), "icons/folder.svg", tr(M::OpenInFinder)).on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.reveal_from_archive(rel.clone(), cx);
                                    },
                                )),
                            )
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(st) = &mut this.restore {
                                if !st.selected.remove(&id2) {
                                    st.selected.insert(id2.clone());
                                }
                            }
                            cx.notify();
                        })),
                );
                if st.open.contains(&it.id) {
                    let prefix = format!("{}/", it.rel_path);
                    for f in &it.files {
                        let rel = PathBuf::from(f);
                        let name = f.strip_prefix(&prefix).unwrap_or(f);
                        if rel.file_name().is_some_and(|n| n == ".DS_Store") {
                            continue; // 예전 아카이브에 들어 있을 수 있음
                        }
                        let file_on = !st.excluded.contains(&rel);
                        let id4 = it.id.clone();
                        list = list.child(
                            sub_row(format!("r-{f}"), key_label(name), file_on, !on)
                                // SSH 파일(키·config 등)은 앱 안 뷰어로 내용 보기. 임시 사본 없음.
                                .when(it.id == "ssh", |d| {
                                    let f3 = f.clone();
                                    d.child(div().flex_1()).child(mini_btn(format!("rsview-{f}"), tr(M::View)).on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.export_file(f3.clone(), true, cx);
                                        }),
                                    ))
                                })
                                .on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if let Some(st) = &mut this.restore {
                                        if !st.excluded.remove(&rel) {
                                            st.excluded.insert(rel.clone());
                                        } else {
                                            st.selected.insert(id4.clone());
                                        }
                                    }
                                    cx.notify();
                                }),
                            ),
                        );
                    }
                }
            }
            let groups = groups(&st.items, |i| category_of(&i.id), |i| st.selected.contains(&i.id));
            let cur = st.group;
            let sidebar = self.sidebar(groups, cur, true, cx);
            col = col
                .child(split(sidebar, list))
                .child(div().text_sm().text_color(theme::muted()).child(tr(M::RestoreNote)))
                .child(div().flex().child(div().flex_1()).child(
                    button("do-restore", tr(M::Restore), true)
                        .on_click(cx.listener(|this, _, _, cx| this.start_restore(cx))),
                ));
        }
        col
    }
}


const BREW_INSTALL_CMD: &str =
    r#"/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)""#;

fn code_box(cmd: String) -> Div {
    div().flex_1().min_w(px(0.)).px_2().py_1().rounded_md().bg(theme::code_bg()).font_family("Menlo").text_sm().child(cmd)
}

/// 오른쪽 목록의 그룹 제목 (VS Code 설정 화면처럼 굵은 제목 + 옅은 띠)
/// 여백은 margin 대신 바깥 div 의 padding: gpui 스크롤은 첫 자식의 위 margin 을 내용 높이에 넣지 않아
/// 그룹 제목이 맨 위일 때 그만큼 끝까지 스크롤되지 않는다.
fn section_header(label: &'static str) -> Div {
    div().pt_3().pb_1().child(
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(theme::panel())
            .text_lg()
            .font_weight(FontWeight::BOLD)
            .child(label),
    )
}

/// 사이드바 | 스크롤 목록
/// 도움말 탭 명령 그룹: (제목, [(설명, 명령)])
fn help_groups() -> Vec<(&'static str, Vec<(String, &'static str)>)> {
    vec![
        (tr(M::HelpGrpSetup), vec![
            (tr(M::HelpXcode).into(), "xcode-select --install"),
            (tr(M::HelpBrewInstall).into(), BREW_INSTALL_CMD),
        ]),
        ("SSH", vec![
            (trf(M::HelpSshAddKey, &[&"id_ed25519"]), "ssh-add --apple-use-keychain ~/.ssh/id_ed25519"),
            (tr(M::HelpSshLoad).into(), "ssh-add --apple-load-keychain"),
            (tr(M::HelpSshTest).into(), "ssh -T git@github.com"),
        ]),
        ("GnuPG", vec![
            (tr(M::HelpGpgFix).into(), "chmod 700 ~/.gnupg && gpgconf --kill gpg-agent"),
            (tr(M::HelpGpgList).into(), "gpg --list-secret-keys --keyid-format=long"),
            (tr(M::HelpGpgPinentry).into(), "grep pinentry ~/.gnupg/gpg-agent.conf"),
        ]),
        (tr(M::HelpGrpAccounts), vec![
            (tr(M::HelpGhLogin).into(), "gh auth login"),
            (tr(M::HelpGhStatus).into(), "gh auth status"),
            (tr(M::HelpDockerLogin).into(), "docker login"),
            (tr(M::HelpAwsCheck).into(), "aws sts get-caller-identity"),
        ]),
        (tr(M::HelpGrpShell), vec![
            (tr(M::HelpZshReload).into(), "exec zsh"),
            (tr(M::HelpBrewCheck).into(), "brew bundle check --global"),
        ]),
    ]
}

/// 환경설정 창이 열려 있는지 (메인 창 모달 처리용)
fn settings_open(cx: &App) -> bool {
    cx.windows().iter().any(|w| w.downcast::<SettingsView>().is_some())
}

/// 설정 한 묶음: 제목 옆 수평선으로 구분 (PyCharm 설정 화면처럼), 내용은 들여쓰기
fn setting_section(title: &'static str, content: impl IntoElement) -> Div {
    div()
        .mt_3()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().flex_none().child(title))
                .child(div().flex_1().h(px(1.)).bg(theme::active())),
        )
        .child(div().pl_4().child(content))
}

/// 사이드바 한 줄: 이름 + 오른쪽 옅은 숫자
fn side_row(id: String, label: &'static str, count: String, active: bool) -> Stateful<Div> {
    div()
        .id(SharedString::from(id))
        .tabbable()
        .flex()
        .justify_between()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_md()
        .text_sm()
        .when(active, |d| d.bg(theme::active()))
        .when(!active, |d| d.hover(|s| s.bg(theme::panel())))
        .child(div().min_w(px(0.)).truncate().child(label))
        .child(div().flex_none().text_xs().text_color(theme::muted()).child(count))
}

fn split(sidebar: Div, list: Stateful<Div>) -> Div {
    div()
        .flex_1()
        .flex()
        .gap_4()
        .overflow_hidden()
        .child(sidebar)
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(list),
        )
}

/// 환경설정 창 (별도 창, 하나만 연다)
struct SettingsView {
    /// 사용자가 고른 언어 (None = 시스템 기본값)
    lang_choice: Option<Lang>,
    out_dir: PathBuf,
    /// 사이드바에서 고른 페이지 (0 = 일반, 1 = 앱 암호, 2 = 언어, 3 = 뷰어)
    page: usize,
    focus: FocusHandle,
    /// 뷰어 글꼴 후보 중 이 Mac 에 설치된 것 (창을 열 때 한 번 구한다)
    fonts: Vec<SharedString>,
    /// 펼친 드롭다운 ("font" / "theme")
    menu: Option<&'static str>,
    /// 앱 암호 변경: 현재 / 새 / 새 확인 (가림 입력란)
    pass_inputs: [Entity<TextInput>; 3],
    pass_status: SharedString,
    pass_busy: bool,
    /// 잠금 화면에 보일 암호 힌트 (바뀔 때마다 저장)
    hint_input: Entity<TextInput>,
}

impl SettingsView {
    /// 이미 열려 있으면 앞으로 가져오고, 없으면 새로 연다.
    fn open(cx: &mut App) {
        open_single(cx, tr(M::SettingsTitle), size(px(640.), px(560.)), false, |window, cx| {
            let fonts = mac::mono_font_families().into_iter().map(SharedString::from).collect();
            let v = cx.new(|cx| SettingsView {
                lang_choice: load_lang_choice(),
                out_dir: load_out_dir(),
                page: 0,
                focus: cx.focus_handle(),
                fonts,
                menu: None,
                pass_inputs: pass_change_inputs(cx),
                pass_status: "".into(),
                pass_busy: false,
                hint_input: {
                    let hint = read_setting(HINT_FILE).unwrap_or_default();
                    let e = cx.new(|cx| TextInput::new(&hint, tr(M::PassHintPh), cx));
                    cx.subscribe(&e, |_, e, _: &input::Changed, cx| write_setting(HINT_FILE, Some(e.read(cx).text().trim()))).detach();
                    e
                },
            });
            v.read(cx).focus.focus(window);
            v
        });
        cx.refresh_windows(); // 메인 창에 모달 덮개 표시
    }

    fn pick_out_dir(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr(M::Choose).into()),
        });
        cx.spawn(async move |this, cx| {
            let dir = picked.await.ok().and_then(Result::ok).flatten().and_then(|v| v.into_iter().next());
            if let Some(dir) = dir {
                save_out_dir(&dir);
                this.update(cx, |this, cx| {
                    this.out_dir = dir;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// 앱 암호 변경: 현재 암호로 보관함을 열어 확인하고 새 암호로 다시 잠근 뒤, 메인 창의 암호도 바꾼다.
    /// 이미 만든 백업은 옛 암호 그대로 (복원 때 앱 암호로 안 열리면 그때 묻는다).
    fn change_app_pass(&mut self, cx: &mut Context<Self>) {
        if self.pass_busy {
            return;
        }
        let [cur, new, again] = self.pass_inputs.clone().map(|e| e.read(cx).text().to_string());
        let err = if new.is_empty() {
            Some(M::NewAppPassEmpty)
        } else if new != again {
            Some(M::PassMismatch)
        } else {
            None
        };
        if let Some(m) = err {
            self.pass_status = tr(m).into();
            cx.notify();
            return;
        }
        let Some(home) = dirs::home_dir() else { return };
        let path = home.join(VAULT_REL);
        self.pass_busy = true;
        self.pass_status = tr(M::AppPassChecking).into();
        cx.notify();
        let (cur, new) = (SecretString::from(cur), SecretString::from(new));
        let task = cx.background_spawn(async move {
            let list = vault::load(&path, &cur)
                .map_err(|e| if is_wrong_pass(&e) { tr(M::WrongPass).to_string() } else { format!("{e:#}") })?;
            vault::save(&path, &list, &new).map_err(|e| format!("{e:#}"))?;
            Ok::<_, String>((new, list))
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |this, cx| {
                this.pass_busy = false;
                match r {
                    Ok(v) => {
                        // 메인 창이 잠겨 있지 않으면 새 암호로 바꾼다 (잠겨 있으면 다음 잠금 해제 때 새 암호로)
                        for w in cx.windows() {
                            if let Some(w) = w.downcast::<MacPack>() {
                                let v = v.clone();
                                let _ = w.update(cx, |m, _, cx| {
                                    if m.vault.is_some() {
                                        m.vault = Some(v);
                                    }
                                    cx.notify();
                                });
                            }
                        }
                        this.pass_inputs = pass_change_inputs(cx);
                        this.pass_status = tr(M::AppPassChanged).into();
                    }
                    Err(e) => this.pass_status = e.into(),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 언어 변경: 저장 → 적용 → 메뉴·이 창 제목·메인 창 라벨을 새 언어로.
    fn set_language(&mut self, choice: Option<Lang>, window: &mut Window, cx: &mut Context<Self>) {
        self.lang_choice = choice;
        save_lang_choice(choice);
        set_lang(choice.unwrap_or_else(mac::system_lang));
        set_app_menus(cx);
        window.set_window_title(tr(M::SettingsTitle));
        // 메인 창은 다른 창이라 지금(이 창 갱신 중) 바로 update 해도 된다
        for w in cx.windows() {
            if let Some(w) = w.downcast::<MacPack>() {
                let _ = w.update(cx, |this, _, cx| this.relabel(cx));
            }
        }
        cx.notify();
    }
}

impl Render for SettingsView {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply(cx);
        // 표시 순서 (Lang::ALL 은 번역 표 열 순서라 건드리지 않는다)
        use Lang::*;
        let order = [En, Ko, Es, De, Fr, It, Ru, Ja, ZhHans, ZhHant];
        let choices = std::iter::once(None).chain(order.into_iter().map(Some));
        let mut list = div().id("lang-list").flex().flex_col().gap_1().flex_1().overflow_y_scroll();
        for (i, choice) in choices.enumerate() {
            let label = match choice {
                None => format!("{} ({})", tr(M::SystemDefault), mac::system_lang().native_name()),
                Some(l) => l.native_name().to_string(),
            };
            let on = self.lang_choice == choice;
            list = list.child(
                div()
                    .id(SharedString::from(format!("lang-{i}")))
                    .tabbable()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .hover(|s| s.bg(theme::panel()))
                    .child(radio(on))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| this.set_language(choice, window, cx))),
            );
        }
        let pages = [tr(M::General), tr(M::AppPassPh), tr(M::Language), tr(M::Viewer)];
        let mut sidebar = div().flex().flex_col().gap_1().w(px(160.)).flex_none();
        for (i, name) in pages.into_iter().enumerate() {
            sidebar = sidebar.child(side_row(format!("spage-{i}"), name, String::new(), self.page == i).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.page = i;
                    cx.notify();
                }),
            ));
        }
        let page = div()
            .id("settings-page")
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().px_1().text_xl().font_weight(FontWeight::BOLD).child(pages[self.page]));
        let page = if self.page == 0 {
            let cur = theme::choice();
            let mut themes = div().flex().flex_col().gap_1();
            for (i, c) in theme::Choice::ALL.into_iter().enumerate() {
                let label = match c {
                    theme::Choice::System => tr(M::SystemDefault),
                    theme::Choice::Light => tr(M::ThemeLight),
                    theme::Choice::Dark => tr(M::ThemeDark),
                };
                themes = themes.child(
                    div()
                        .id(SharedString::from(format!("theme-{i}")))
                        .tabbable()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .hover(|s| s.bg(theme::panel()))
                        .child(radio(c == cur))
                        .child(label)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            theme::set_choice(c);
                            save_theme_choice(c);
                            cx.refresh_windows();
                        })),
                );
            }
            page.child(setting_section(
                tr(M::BackupLocation),
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .child(div().flex_1().min_w(px(0.)).text_sm().child(self.out_dir.display().to_string()))
                    .child(
                        button("outdir", tr(M::Change), false)
                            .flex_none()
                            .on_click(cx.listener(|this, _, _, cx| this.pick_out_dir(cx))),
                    ),
            ))
            .child(setting_section(tr(M::Theme), themes))
        } else if self.page == 1 {
            page.child(setting_section(
                tr(M::ChangeAppPass),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_2()
                    .child(div().w(px(320.)).flex().flex_col().gap_2().children(self.pass_inputs.clone()))
                    .child(
                        div().flex().items_center().gap_3().child(
                            button("change-pass", tr(M::ChangeAppPass), false)
                                .flex_none()
                                .on_click(cx.listener(|this, _, _, cx| this.change_app_pass(cx))),
                        )
                        .child(div().flex_1().min_w(px(0.)).text_sm().child(self.pass_status.clone())),
                    ),
            ))
            .child(setting_section(
                tr(M::PassHint),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_2()
                    .child(div().w(px(320.)).child(self.hint_input.clone())),
            ))
        } else if self.page == 2 {
            page.child(list)
        } else {
            page.children(self.viewer_page(cx))
        };
        // 바꾼 설정은 바로 적용·저장되므로 버튼은 '닫기' 하나
        let right = div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap_3()
            .child(page)
            .child(div().flex().justify_end().child(
                button("settings-close", tr(M::Close), true).px_3().py_1().text_sm().on_click(|_, window, _| window.remove_window()),
            ));
        tab_navigation(div(), cx)
            .size_full()
            .track_focus(&self.focus)
            // Esc: 펼친 드롭다운이 있으면 그것만 닫고, 아니면 창을 닫는다. ⌘W 는 창 닫기
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                let k = &e.keystroke;
                if k.key == "escape" && this.menu.is_some() {
                    this.menu = None;
                    cx.notify();
                } else if k.key == "escape" || (k.key == "w" && k.modifiers.platform) {
                    window.remove_window();
                }
            }))
            .relative()
            .bg(theme::bg())
            .text_color(theme::text())
            .flex()
            .p_4()
            .gap_4()
            .child(sidebar)
            .child(right)
            // 드롭다운이 펼쳐져 있으면 창 전체를 덮는 투명 막: 바깥을 누르면 닫힌다 (목록은 deferred 라 이 막 위에 그려짐)
            .when(self.menu.is_some(), |d| {
                d.child(div().absolute().inset_0().occlude().on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        cx.notify();
                    }),
                ))
            })
    }
}

/// 설정 창 '앱 암호 변경' 입력란 3개 (현재 / 새 / 새 확인)
fn pass_change_inputs<V: 'static>(cx: &mut Context<V>) -> [Entity<TextInput>; 3] {
    [M::CurrentAppPassPh, M::NewAppPassPh, M::NewAppPassConfirmPh].map(|m| cx.new(|cx| TextInput::new("", tr(m), cx).masked()))
}

/// 설정 창 미리보기용 예시
const VIEWER_SAMPLE: &str = "# ~/.zshrc\nexport PATH=\"$HOME/.local/bin:$PATH\"\nalias ll='ls -la'\nif [ -f ~/.aliases ]; then source ~/.aliases; fi";

impl SettingsView {
    /// '뷰어' 페이지: 글꼴·크기·테마 + 미리보기. 바꾸면 바로 저장되고 열린 뷰어에도 적용된다.
    fn viewer_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let (cur_font, size, cur_theme) = {
            let p = highlight::PREFS.read().unwrap();
            (highlight::font(), p.size, p.theme.clone())
        };
        let fonts = self.dropdown(
            "font",
            SharedString::from(cur_font.clone()),
            self.fonts.iter().map(|f| {
                let f2 = f.clone();
                let pick: Pick = Box::new(move |cx| update_viewer_prefs(cx, |p| p.font = f2.to_string()));
                (f.clone(), f.as_ref() == cur_font, true, pick)
            }),
            cx,
        );
        let step = move |d: f32| move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            update_viewer_prefs(cx, |p| p.size = (p.size + d).clamp(10., 24.))
        };
        let sizes = div()
            .flex()
            .items_center()
            .gap_2()
            .child(tr(M::FontSize))
            .child(mini_btn("vsize-dec", "−").on_click(step(-1.)))
            .child(div().w(px(32.)).flex().justify_center().child(format!("{size}")))
            .child(mini_btn("vsize-inc", "+").on_click(step(1.)));

        let auto: Pick = Box::new(|cx| update_viewer_prefs(cx, |p| p.theme.clear()));
        let theme_items = std::iter::once((SharedString::from(tr(M::ViewerThemeAuto)), cur_theme.is_empty(), false, auto)).chain(
            highlight::THEMES.into_iter().map(|(key, name)| {
                let pick: Pick = Box::new(move |cx| update_viewer_prefs(cx, |p| p.theme = key.to_string()));
                (SharedString::from(name), cur_theme == key, false, pick)
            }),
        );
        let cur_theme_label = highlight::THEMES.iter().find(|(k, _)| *k == cur_theme).map_or(tr(M::ViewerThemeAuto), |(_, n)| *n);
        let themes = self.dropdown("theme", cur_theme_label.into(), theme_items, cx);

        let preview = highlight::view("", ".zshrc", VIEWER_SAMPLE.as_bytes().to_vec()).map(|v| {
            div()
                .p_3()
                .rounded_md()
                .bg(v.bg)
                .font_family(highlight::font())
                .text_size(px(size))
                .child(StyledText::new(v.text.clone()).with_highlights(v.highlights.clone()))
        });
        vec![
            setting_section(tr(M::Font), div().flex().items_center().gap_4().child(fonts).child(sizes)),
            setting_section(tr(M::Theme), themes),
            div().pl_4().mt_2().children(preview),
        ]
    }
}

/// 드롭다운 항목을 골랐을 때 할 일
type Pick = Box<dyn Fn(&mut App)>;

impl SettingsView {
    /// 드롭다운: 현재 값 + ▾ 버튼, 누르면 아래로 목록(스크롤)이 떠서 고르면 닫힌다.
    /// 항목은 (이름, 선택됨, 이름을 그 글꼴로 그릴지, 고를 때 할 일).
    fn dropdown(
        &self,
        key: &'static str,
        current: SharedString,
        items: impl Iterator<Item = (SharedString, bool, bool, Pick)>,
        cx: &mut Context<Self>,
    ) -> Div {
        const W: f32 = 260.;
        let open = self.menu == Some(key);
        let trigger = div()
            .id(SharedString::from(format!("dd-{key}")))
            .tabbable()
            .w(px(W))
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(theme::border())
            .bg(theme::bg())
            .hover(|s| s.bg(theme::panel()))
            .child(div().truncate().child(current))
            .child(div().text_xs().text_color(theme::muted()).child("▼"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.menu = if this.menu == Some(key) { None } else { Some(key) };
                cx.notify();
            }));
        let list = open.then(|| {
            let mut list = div()
                .id(SharedString::from(format!("dd-{key}-list")))
                .occlude()
                .mt_1()
                .w(px(W))
                .max_h(px(240.))
                .overflow_y_scroll()
                .p_1()
                .rounded_md()
                .border_1()
                .border_color(theme::border())
                .bg(theme::bg())
                .shadow_lg();
            for (i, (label, on, as_font, pick)) in items.enumerate() {
                list = list.child(
                    div()
                        .id(SharedString::from(format!("dd-{key}-{i}")))
                        .tabbable()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .hover(|s| s.bg(theme::active()))
                        .child(div().w(px(14.)).text_color(rgb(0x3b82f6)).child(if on { "✓" } else { "" }))
                        .child(div().truncate().when(as_font, |d| d.font_family(label.clone())).child(label))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            pick(cx);
                        })),
                );
            }
            gpui::deferred(gpui::anchored().snap_to_window_with_margin(px(8.)).child(list)).with_priority(1)
        });
        div().child(trigger).children(list)
    }
}

/// 창 하나만 띄운다: 같은 종류가 이미 열려 있으면 앞으로 가져오고, 없으면 화면 가운데에 새로 연다.
fn open_single<V: Render + 'static>(
    cx: &mut App,
    title: impl Into<SharedString>,
    sz: gpui::Size<gpui::Pixels>,
    resizable: bool,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) {
    for w in cx.windows() {
        if let Some(w) = w.downcast::<V>() {
            let _ = w.update(cx, |_, window, _| window.activate_window());
            return;
        }
    }
    let bounds = Bounds::centered(None, sz, cx);
    let _ = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some(title.into()), ..Default::default() }),
            is_resizable: resizable,
            is_minimizable: false,
            ..Default::default()
        },
        // 안내 창 등으로 돌아와도 메인 창처럼 다시 감지 (메인 창은 활성화되지 않으므로)
        |window, cx| {
            let v = build(window, cx);
            v.update(cx, |_, cx| {
                cx.observe_window_activation(window, |_, window, cx| {
                    if window.is_window_active() {
                        cx.defer(rescan_main);
                    }
                })
                .detach()
            });
            v
        },
    );
}

/// 메인 창의 항목을 다시 감지
fn rescan_main(cx: &mut App) {
    for w in cx.windows() {
        if let Some(w) = w.downcast::<MacPack>() {
            let _ = w.update(cx, |this, _, cx| this.rescan(cx));
        }
    }
}

/// Esc·⌘W 로 창 닫기 (보조 창 루트의 on_key_down)
fn close_on_esc(e: &KeyDownEvent, window: &mut Window, _: &mut App) {
    let k = &e.keystroke;
    if k.key == "escape" || (k.key == "w" && k.modifiers.platform) {
        window.remove_window();
    }
}

/// 링크 글자 (파란색, 올리면 밑줄)
fn link(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .tabbable()
        .cursor_pointer()
        .text_color(rgb(0x3b82f6))
        .hover(|s| s.underline())
        .child(label.into())
}

/// MacPack 정보 창: 아이콘·이름·버전, 오픈소스 목록 링크
struct AboutView {
    focus: FocusHandle,
    /// 앱 로고. `img("icon.png")` 는 gpui 가 URI(호스트 이름)로 해석해 못 읽으므로 바이트로 넘긴다
    icon: std::sync::Arc<gpui::Image>,
}

/// About 창 저작권 줄: "Copyright © 2026" + 링크 걸린 저작권자 이름 (GitHub 저장소로)
const COPYRIGHT: &str = "Copyright © 2026";
const COPYRIGHT_HOLDER: &str = "Textment";
const REPO_URL: &str = "https://github.com/textment/macpack";

impl AboutView {
    fn open(cx: &mut App) {
        open_single(cx, tr(M::About), size(px(380.), px(360.)), false, |window, cx| {
            let icon = gpui::Image::from_bytes(gpui::ImageFormat::Png, include_bytes!("../assets/icon.png").to_vec());
            let v = cx.new(|cx| AboutView { focus: cx.focus_handle(), icon: std::sync::Arc::new(icon) });
            v.read(cx).focus.focus(window);
            v
        });
    }
}

impl Render for AboutView {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply(cx);
        tab_navigation(div(), cx)
            .track_focus(&self.focus)
            .on_key_down(close_on_esc)
            .size_full()
            .bg(theme::bg())
            .text_color(theme::text())
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_1()
            .p_6()
            .child(gpui::img(self.icon.clone()).size(px(120.)))
            .child(div().text_2xl().font_weight(FontWeight::BOLD).child("MacPack"))
            .child(div().text_sm().child(trf(M::VersionN, &[&env!("CARGO_PKG_VERSION")])))
            .child(
                link("oss-link", tr(M::OpenSource))
                    .mt_4()
                    .text_sm()
                    // 메뉴·클릭 처리 중 바로 새 창을 열면 빌림 충돌 → defer
                    .on_click(|_, _, cx| cx.defer(LicensesView::open)),
            )
            .child(
                div()
                    .mt_2()
                    .flex()
                    .gap_1()
                    .text_xs()
                    .text_color(theme::muted())
                    .child(COPYRIGHT)
                    .child(link("homepage", COPYRIGHT_HOLDER).on_click(|_, _, cx| cx.open_url(REPO_URL))),
            )
    }
}

/// 직접 내보내기 안내 창: 설명 + (있으면) 화면 사진 + 폴더 열기
struct GuideView {
    focus: FocusHandle,
    msg: SharedString,
    dir: PathBuf,
    image: Option<std::sync::Arc<gpui::Image>>,
}

impl GuideView {
    fn open(cx: &mut App, msg: String, dir: PathBuf, image: Option<&'static [u8]>) {
        // 다른 항목 안내가 떠 있으면 닫고 새로 연다 (open_single 은 있던 창을 앞으로만 가져온다)
        for w in cx.windows() {
            if let Some(w) = w.downcast::<GuideView>() {
                let _ = w.update(cx, |_, window, _| window.remove_window());
            }
        }
        let h = if image.is_some() { 520. } else { 360. };
        open_single(cx, tr(M::HowTo), size(px(560.), px(h)), true, move |window, cx| {
            let image = image.map(|b| std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, b.to_vec())));
            let v = cx.new(|cx| GuideView { focus: cx.focus_handle(), msg: msg.into(), dir, image });
            v.read(cx).focus.focus(window);
            v
        });
    }
}

impl Render for GuideView {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply(cx);
        let dir = self.dir.clone();
        tab_navigation(div(), cx)
            .track_focus(&self.focus)
            .on_key_down(close_on_esc)
            .size_full()
            .bg(theme::bg())
            .text_color(theme::text())
            .text_sm()
            .flex()
            .flex_col()
            .gap_3()
            .p_5()
            .child(div().child(self.msg.clone()))
            // 880×270 레티나 캡처 → 절반 크기로, 흰 배경이라 모서리를 둥글게 테두리
            .when_some(self.image.clone(), |d, img| {
                d.child(
                    div().flex().justify_center().child(
                        gpui::img(img).w(px(440.)).h(px(135.)).rounded_lg().border_1().border_color(theme::border()),
                    ),
                )
            })
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(button("guide-folder", tr(M::OpenFolder), false).px_3().py_1().on_click(move |_, _, _| {
                        if std::fs::create_dir_all(&dir).is_ok() {
                            mac::open_path(&dir);
                        }
                    }))
                    .child(button("guide-ok", tr(M::Ok), true).px_3().py_1().on_click(|_, window, _| window.remove_window())),
            )
    }
}

/// 사용한 오픈소스 목록 (`gen-licenses.py` 가 만든 표: 이름\t버전\t라이선스\t주소)
const LICENSES: &str = include_str!("../assets/licenses.tsv");

/// 오픈소스 목록 창: 이름을 누르면 저장소를 브라우저로 연다
struct LicensesView {
    focus: FocusHandle,
    rows: Vec<[&'static str; 4]>,
}

impl LicensesView {
    fn open(cx: &mut App) {
        let title = format!("{} — MacPack {}", tr(M::OpenSource), env!("CARGO_PKG_VERSION"));
        open_single(cx, title, size(px(760.), px(620.)), true, |window, cx| {
            let rows = LICENSES
                .lines()
                .filter_map(|l| {
                    let mut f = l.split('\t');
                    Some([f.next()?, f.next()?, f.next()?, f.next()?])
                })
                .collect();
            let v = cx.new(|cx| LicensesView { focus: cx.focus_handle(), rows });
            v.read(cx).focus.focus(window);
            v
        });
    }
}

impl Render for LicensesView {
    fn render(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        theme::apply(cx);
        const LIC_W: f32 = 240.;
        let list = gpui::uniform_list(
            "licenses",
            self.rows.len(),
            cx.processor(|this, range: std::ops::Range<usize>, _, _| {
                range
                    .map(|i| {
                        let [name, ver, lic, url] = this.rows[i];
                        // uniform_list 항목은 내용 폭으로 줄어들어 w_full 이 있어야 라이선스 열이 오른쪽에 붙는다
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap_4()
                            .px_3()
                            .py_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.))
                                    .flex()
                                    .gap_2()
                                    .child(link(format!("oss-{i}"), name).flex_none().on_click(move |_, _, cx| cx.open_url(url)))
                                    .child(div().truncate().text_color(theme::muted()).child(ver)),
                            )
                            .child(div().w(px(LIC_W)).flex_none().truncate().text_color(theme::muted()).child(lic))
                    })
                    .collect()
            }),
        )
        .flex_1();
        tab_navigation(div(), cx)
            .track_focus(&self.focus)
            .on_key_down(close_on_esc)
            .size_full()
            .bg(theme::bg())
            .text_color(theme::text())
            .text_sm()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .flex_col()
                    .border_1()
                    .border_color(theme::border())
                    .rounded_md()
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .px_3()
                            .py_2()
                            .bg(theme::panel())
                            .font_weight(FontWeight::BOLD)
                            .child(div().flex_1().child(tr(M::Software)))
                            .child(div().w(px(LIC_W)).flex_none().child(tr(M::License))),
                    )
                    .child(list),
            )
            .child(div().flex().justify_end().child(
                button("licenses-close", tr(M::Close), true).px_3().py_1().on_click(|_, window, _| window.remove_window()),
            ))
    }
}

actions!(macpack, [Quit, OpenSettings, OpenAbout, FocusNext, FocusPrev]);

/// Tab 으로 움직인 뒤에만 포커스 테두리를 그린다 (마우스 클릭 땐 숨김, macOS 와 같게).
/// gpui 0.2.2 에 :focus-visible 같은 구분이 없어 직접 둔다.
static KEY_NAV: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn set_key_nav(on: bool) {
    KEY_NAV.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// 창 루트에 붙인다: Tab/⇧Tab 으로 탭 정지점 사이 이동, 마우스를 누르면 포커스 테두리 숨김.
fn tab_navigation<T: 'static>(root: Div, cx: &mut Context<T>) -> Div {
    root.on_action(cx.listener(|_, _: &FocusNext, window, cx| {
        set_key_nav(true);
        window.focus_next();
        cx.notify();
    }))
    .on_action(cx.listener(|_, _: &FocusPrev, window, cx| {
        set_key_nav(true);
        window.focus_prev();
        cx.notify();
    }))
    .capture_any_mouse_down(|_, _, _| set_key_nav(false))
}

/// 누를 수 있는 요소: Tab 정지점 + 포커스 테두리. Enter·Space 는 gpui 가 on_click 으로 보낸다.
trait Tabbable {
    fn tabbable(self) -> Self;
}

impl Tabbable for Stateful<Div> {
    fn tabbable(self) -> Self {
        let ring = KEY_NAV.load(std::sync::atomic::Ordering::Relaxed);
        self.tab_index(0).focus(move |s| {
            if ring {
                s.shadow(vec![gpui::BoxShadow {
                    color: rgb(0x3b82f6).into(),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(2.),
                }])
            } else {
                s
            }
        })
    }
}

/// 언어 설정 파일: 언어 태그 한 줄 (없으면 시스템 기본값)
/// 설정 파일 (~/Library/Application Support/MacPack/<name>): 값 한 줄
/// 기본 카탈로그 중 있는 것 + 사용자 정의 항목 중 있는 것 (목록은 그대로 저장돼 있어 다시 생기면 다시 보임)
/// 저장된 선택을 읽어 (선택, 뺀 하위 파일, 안내 문구). 파일이 없으면 전체 선택.
/// 형식이 다르거나 깨졌으면 전체 선택으로 시작하고, 이 버전에 없는 항목은 건너뛰고 알린다.
fn load_selection(items: &[Item]) -> (HashSet<&'static str>, HashSet<PathBuf>, Option<String>) {
    let all = || items.iter().map(|i| i.id).collect();
    let text = match settings_file("selection").map(std::fs::read_to_string) {
        None => return (all(), HashSet::new(), None),
        Some(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => return (all(), HashSet::new(), None),
        Some(Err(_)) => return (all(), HashSet::new(), Some(tr(M::SelectionUnreadable).to_string())),
        Some(Ok(t)) => t,
    };
    let Some(saved) = selection::parse(&text) else {
        return (all(), HashSet::new(), Some(tr(M::SelectionUnreadable).to_string()));
    };
    let unknown = selection::unknown_ids(&saved);
    let note = (!unknown.is_empty()).then(|| trf(M::SelectionSkipped, &[&unknown.len(), &unknown.join(", ")]));
    let selected = items.iter().map(|i| i.id).filter(|id| !saved.off.iter().any(|o| o == id)).collect();
    (selected, saved.excluded.into_iter().collect(), note)
}

fn all_items(home: &Path, custom: &[Item]) -> Vec<Item> {
    let mut v = detect(home);
    v.extend(custom.iter().filter(|i| i.exists(home)).cloned());
    v
}

/// 사용자 지정 항목 라벨 아래 줄: 이름을 붙였으면 경로
fn custom_sub(rel: &str, label: &str) -> Option<String> {
    let path = display_path(rel);
    (label != path).then_some(path)
}

/// 항목 이름 (+ 흐린 보조 줄)
fn item_label(label: String, sub: Option<String>) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w(px(0.))
        .child(label)
        .when_some(sub, |d, s| d.child(div().text_xs().text_color(theme::muted()).truncate().child(s)))
}

fn load_custom() -> Vec<Item> {
    let text = settings_file("custom_paths").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    // 줄마다 `경로\t이름` (이름은 없어도 됨. 예전 파일의 세 번째 칸(설명)은 무시)
    text.lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            let rel = f.next().filter(|r| ensure_safe_relative(Path::new(r)).is_ok())?;
            Some(custom_item(rel, f.next().unwrap_or("")))
        })
        .collect()
}

fn save_custom(custom: &[Item]) {
    let Some(f) = settings_file("custom_paths") else { return };
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let text: String = custom
        .iter()
        .map(|i| {
            let name = if i.label == display_path(i.rel_path) { "" } else { i.label };
            format!("{}\t{}\n", i.rel_path, clean(name))
        })
        .collect();
    let _ = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, text));
}

/// 복호화 실패(암호 틀림)인지. 오류 사슬 어딘가에 DecryptFailed 문구가 있다.
fn is_wrong_pass(e: &dyn std::fmt::Display) -> bool {
    format!("{e:#}").contains(tr(M::DecryptFailed))
}

fn settings_file(name: &str) -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("MacPack").join(name))
}

fn lang_file() -> Option<PathBuf> {
    settings_file("language")
}

/// 백업 저장 위치 (설정 없으면 ~/Documents/MacPack)
fn load_out_dir() -> PathBuf {
    settings_file("output_dir")
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|s| PathBuf::from(s.trim_end_matches('\n')))
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join("Documents").join("MacPack"))
}

fn save_out_dir(dir: &Path) {
    let Some(f) = settings_file("output_dir") else { return };
    let _ = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, dir.to_string_lossy().as_bytes()));
}

/// 뷰어 설정 파일 `viewer`: 줄마다 글꼴 / 크기 / 테마 키 (빈 줄 = 기본값)
fn load_viewer_prefs() {
    let text = settings_file("viewer").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let mut l = text.lines().map(str::trim);
    let mut p = highlight::PREFS.write().unwrap();
    p.font = l.next().unwrap_or("").to_string();
    p.size = l.next().and_then(|s| s.parse().ok()).filter(|s| (8.0..=32.0).contains(s)).unwrap_or(highlight::DEFAULT_SIZE);
    p.theme = l.next().unwrap_or("").to_string();
}

fn save_viewer_prefs() {
    let Some(f) = settings_file("viewer") else { return };
    let p = highlight::PREFS.read().unwrap();
    let text = format!("{}\n{}\n{}\n", p.font, p.size, p.theme);
    let _ = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, text));
}

/// 설정 바꾸고 저장한 뒤 모든 창(열린 뷰어 포함)을 다시 그린다
fn update_viewer_prefs(cx: &mut App, f: impl FnOnce(&mut highlight::Prefs)) {
    f(&mut highlight::PREFS.write().unwrap());
    save_viewer_prefs();
    cx.refresh_windows();
}

/// 잠금 화면 암호 힌트 (설정 창 '앱 암호'에서 정함, 평문)
const HINT_FILE: &str = "pass_hint";

fn read_setting(name: &str) -> Option<String> {
    settings_file(name).and_then(|f| std::fs::read_to_string(f).ok()).filter(|s| !s.trim().is_empty())
}

/// 값이 비었거나 None 이면 파일을 지운다.
fn write_setting(name: &str, val: Option<&str>) {
    let Some(f) = settings_file(name) else { return };
    let _ = match val.filter(|v| !v.is_empty()) {
        Some(v) => std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, v)),
        None => std::fs::remove_file(&f),
    };
}

fn load_theme_choice() -> theme::Choice {
    let tag = settings_file("theme").and_then(|f| std::fs::read_to_string(f).ok());
    theme::Choice::from_tag(tag.as_deref().unwrap_or("").trim())
}

fn save_theme_choice(c: theme::Choice) {
    let Some(f) = settings_file("theme") else { return };
    let _ = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, c.tag()));
}

fn load_lang_choice() -> Option<Lang> {
    std::fs::read_to_string(lang_file()?).ok().and_then(|s| Lang::from_tag(s.trim()))
}

fn save_lang_choice(choice: Option<Lang>) {
    let Some(f) = lang_file() else { return };
    let _ = match choice {
        Some(l) => std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, l.code())),
        None => std::fs::remove_file(&f),
    };
}

/// 메뉴 막대 (언어를 바꾸면 다시 호출)
fn set_app_menus(cx: &mut App) {
    cx.set_menus(vec![Menu {
        name: "MacPack".into(),
        items: vec![
            MenuItem::action(tr(M::About), OpenAbout),
            MenuItem::separator(),
            MenuItem::action(tr(M::Settings), OpenSettings),
            MenuItem::separator(),
            MenuItem::action(tr(M::Quit), Quit),
        ],
    }]);
}

fn main() {
    set_lang(load_lang_choice().unwrap_or_else(mac::system_lang));
    theme::set_choice(load_theme_choice());
    load_viewer_prefs();
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        // 메뉴 막대를 앱 것으로 교체하고 ⌘, 환경설정 / ⌘Q 종료 제공
        cx.on_action(|_: &Quit, cx| cx.quit());
        // 메뉴/단축키 액션은 창이 갱신 중(빌려간 상태)일 때 들어와서 바로 창을 만지면 실패한다 → defer
        cx.on_action(|_: &OpenSettings, cx| cx.defer(SettingsView::open));
        cx.on_action(|_: &OpenAbout, cx| cx.defer(AboutView::open));
        input::bind_keys(cx);
        cx.bind_keys([KeyBinding::new("tab", FocusNext, None), KeyBinding::new("shift-tab", FocusPrev, None)]);
        cx.bind_keys([
            KeyBinding::new("cmd-q", Quit, None),
            KeyBinding::new("cmd-,", OpenSettings, None),
        ]);
        set_app_menus(cx);
        // 메인 창을 닫으면 앱도 종료 (설정 창만 닫을 땐 유지)
        cx.on_window_closed(|cx| {
            if !cx.windows().iter().any(|w| w.downcast::<MacPack>().is_some()) {
                cx.quit();
            }
            cx.refresh_windows(); // 설정 창이 닫히면 모달 덮개 제거
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(820.), px(720.)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            |window, cx| {
                let v = cx.new(MacPack::new);
                // 앱에서 내보내고 돌아오면 바로 체크할 수 있게 다시 감지
                v.update(cx, |_, cx| {
                    cx.observe_window_activation(window, |this, window, cx| {
                        if window.is_window_active() {
                            this.rescan(cx);
                        }
                    })
                    .detach()
                });
                v.read(cx).focus.focus(window);
                // 시스템 테마일 때 macOS 모양이 바뀌면 다시 그린다
                window.observe_window_appearance(|_, cx| cx.refresh_windows()).detach();
                v
            },
        )
        .unwrap();
        cx.activate(true);
    });
}

/// 복원 탭: 꺼낸 파일을 임시 폴더에 써서 기본 앱으로 연다 (폰트·바이너리 파일, 비민감 항목만).
fn open_temp_copy(rel: &str, data: &[u8]) -> Result<(), String> {
    let name = Path::new(rel).file_name().ok_or_else(|| trf(M::ExtractFailed, &[&rel]))?;
    // ponytail: 임시 사본은 OS 의 임시 폴더 정리에 맡긴다
    let dest = std::env::temp_dir().join("macpack-view").join(name);
    std::fs::create_dir_all(dest.parent().unwrap())
        .and_then(|_| std::fs::write(&dest, data))
        .map_err(|e| trf(M::SaveFailed, &[&e]))?;
    mac::open_path(&dest);
    Ok(())
}

fn is_binary_file(p: &Path) -> bool {
    use std::io::Read;
    let mut buf = [0u8; 8192];
    let n = std::fs::File::open(p).and_then(|mut f| f.read(&mut buf)).unwrap_or(0);
    macpack_core::restore::is_binary(&buf[..n])
}
