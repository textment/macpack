# MacPack — 작업 규칙

macOS 설정 파일 백업·복원 GUI (Rust + gpui 0.2.2). 사용자 소개·빌드는 README.md.

## 구조
- Cargo workspace. `crates/core`(로직, 플랫폼 무관, Linux 에서도 테스트) + `crates/app`(gpui UI, macOS 전용, 실행 파일 이름 `MacPack`).
- `default-members = ["crates/core"]` → 루트 `cargo test` 는 core 만. 앱은 `cargo run -p macpack`.
- 주요 파일: core `catalog.rs`(백업 항목 `default_catalog()`, `detect(home)`), `backup.rs`, `restore.rs`, `manifest.rs`, `vault.rs`(시리얼 키 보관함), `i18n.rs`. app `main.rs`(창·탭 전부), `input.rs`(텍스트 입력), `mac.rs`(osascript·open·CoreText), `highlight.rs`(syntect 뷰어), `theme.rs`.

## 설계 결정 (바꾸려면 사용자와 먼저 상의)
- 앱 암호: 앱을 열면 잠금 화면에서 먼저 입력 (처음이면 정하기). 백업 암호화와 시리얼 키 보관함 모두 이 암호 하나. 암호 파일은 따로 없고 보관함(`serials.age`)이 열리면 맞는 암호. 잊으면 '암호를 잊었어요'로 보관함을 `.bak-<시각>` 으로 옮기고 새로 정한다. 변경은 설정 창 앱 암호 페이지(현재 암호로 확인, 이전 백업은 옛 암호 그대로). 같은 페이지에서 잠금 화면용 힌트(`pass_hint`, 평문)를 정한다. 잠금 화면에선 '암호 힌트' 버튼을 눌러야 보이고, 암호를 잊어 재설정하면 지운다.
- 아카이브: tar → zstd(level 3) → age 패스프레이즈(앱 암호, 항상). 이름 `macpack-YYYYmmdd-HHMMSS.tar.zst.age`, 기본 위치 `~/Documents/MacPack`, 권한 0600. 복원은 앱 암호로 먼저 열고, 다른 암호로 잠긴 백업이면 그때 묻는다. 예전 `.tar.zst`(암호화 안 함)도 복원 가능.
- 시리얼 키 보관함: `~/Library/Application Support/MacPack/serials.age` (앱 이름·시리얼 키 목록 JSON 을 통째로 age 암호화, 0600). 백업 항목 `serials`. 복원으로 덮이면 `adopt_restored` 로 지금 앱 암호로 다시 잠그고 지금 목록과 합친다.
- 아카이브 안 `.macpack-manifest.json`(버전, 항목 id/라벨/rel_path/sensitive/파일 목록). 복원 UI 는 이걸로 항목을 보여 주고, 이름은 매니페스트 라벨 대신 현재 언어 `label_of(id)`.
- 복원: 기본 `Conflict::BackupExisting`(기존 파일 → `<이름>.macpack-bak-<시각>`), 파일 모드 보존, `only_ids`·`exclude` 로 부분 복원. 쓰기 실패(권한 없음, 연결 안 된 `/Volumes/<디스크>`)는 그 파일만 건너뛰고 `RestoreResult.failed` 에 기록, 상태줄에 안내.
- 보안: 복원 경로 검증(`..`·절대경로 거부), 매니페스트에 있는 경로 하위만 추출. 민감 항목은 '보기'·임시 사본 금지.
- 백업 대상은 일반 파일·디렉터리·심볼릭 링크만(소켓·FIFO·디바이스 건너뜀, `~/.ssh/agent`·`~/.gnupg/S.*` 때문). `.DS_Store` 제외. 읽기 실패는 건너뛰고 `BackupResult.skipped` 에 기록.
- Brewfile: 백업 때 임시 폴더에 `brew bundle dump` → 아카이브엔 `.Brewfile`, 복원 후 `brew bundle --global`. brew 는 `brew_bin()`(GUI 앱은 셸 PATH 없음).
- 로그인 키체인(`KEYCHAIN_ID`): 원본 `~/Library/Keychains/login.keychain-db` 를 아카이브엔 `MacPack-login.keychain-db` 로 담아, 복원 때 사용 중인 키체인을 덮어쓰지 않는다. 사용자가 Finder 에서 열고 이전 Mac 로그인 암호로 잠금 해제.
- 백업 탭 선택: 설정 파일 `selection`(core `selection.rs`)에 끈 항목 id·뺀 하위 파일만 저장 → 새 버전에 생긴 항목은 켜진 채로. 형식이 다르거나 깨졌으면 전체 선택, 이 버전에 없는 id 는 건너뛰고 상태줄에 안내 (앱은 멈추지 않음). 저장은 render 에서 바뀌었을 때만.
- 사용자 지정 항목: id `custom:<아카이브 경로>`. 홈 안은 HOME 기준, 홈 밖은 아카이브에 `.macpack-root/<절대 경로>` 로 담고 원래 절대 경로로 복원 (core `archive_rel`/`source_path`). 설정 파일 `custom_paths`(줄마다 `경로\t이름`).
- 설정 파일은 `~/Library/Application Support/MacPack/` 아래 (`language`, `theme`, `output_dir`, `viewer`, `custom_paths`, `selection`, `pass_hint`, `serials.age`).

## 코드 규칙
- **문자열**: `i18n.rs` 의 `msgs!` 에 10개 언어(en, ko, ja, zh-Hans, zh-Hant, es, de, fr, ru, it) 모두. `tr(M::X)`, 인자는 `trf(M::X, &[..])` 의 `{0}`.
- **색**: `theme::bg()` 등 의미별 함수만 (직접 `rgb(0x..)` 금지, 파랑 강조색과 그 위 흰 글자만 예외). 각 창 render 첫 줄 `theme::apply(cx)`.
- **키보드**: 누를 수 있는 요소는 `.tabbable()`. 창 루트는 `tab_navigation(div(), cx)`.
- **보조 창**: `open_single`(하나만, 있으면 앞으로) + 루트 `on_key_down(close_on_esc)`(Esc·⌘W). 메뉴 액션에서 창을 열 땐 `cx.defer(..)`.
- **에셋**: `include_bytes!` 로 실행 파일에 넣는다 (svg 아이콘은 `Assets`, 이미지는 `gpui::Image::from_bytes`).
- core 에 로직을 넣으면 core 테스트도 추가. 작은 수정에 추상화·새 의존성 만들지 말 것.

## gpui 0.2.2 함정
- 모달 창 없음: 설정 창이 열리면 메인 창을 반투명 덮개로 막는 흉내(`settings_open`).
- 텍스트 입력 위젯 없음 → `input.rs`(gpui examples/input.rs 축약, IME 지원, `masked()` 는 '•' 로 그리는 암호 입력란, Enter 는 `Submit`). 잠금 화면은 창 안 입력란, 설정 창 앱 암호 변경도 창 안 입력란, 그 밖의 암호(다른 암호로 잠긴 백업)·확인 대화상자는 `osascript`(인자는 `on run argv` 로 넘겨 주입 방지), 파일 선택은 `prompt_for_paths`/`prompt_for_new_path`.
- `img("icon.png")` 는 문자열이 URI 로 해석돼 에셋을 못 읽는다 → 바이트로 넘길 것.
- `uniform_list` 항목은 내용 폭으로 줄어든다 → 행에 `.w_full()`.
- 드롭다운은 `deferred` + `anchored`, 바깥 클릭 닫기는 창 전체 투명 막.
- ⌘⇧[ / ⌘⇧] 는 KeyBinding 으로 안 돼 메인 창 `on_key_down` 에서 직접 처리.
- `core-text` 는 gpui 와 같은 21 버전으로 고정.

## 검증
- 개발 환경이 Linux 면 gpui 가 컴파일되지 않는다. UI 변경은 사용자 Mac 에서 `cargo run -p macpack` / `make app` 으로 확인 요청.
- 오픈소스 목록 `crates/app/assets/licenses.tsv` 는 `crates/app/gen-licenses.py` 가 만든다(`make app` 이 자동 실행). 직접 고치지 말 것.
- 배포는 `make dist`(`crates/app/dist.sh`): 서명 ID·공증 프로필은 환경 변수/키체인에서만 읽는다. 팀 ID·Apple ID·암호를 저장소에 넣지 말 것.
- 아이콘은 `crates/app/assets/icon.svg` 를 고치고 그 폴더에서 `swift make-icns.swift`.

## 남은 작업 (우선순위 순)
1. 전체 디스크 접근 권한 안내: `.ssh`/`.gnupg` 권한 오류 시 UI 안내.
2. 복원 UX: 덮어쓰기 대상 미리보기, 충돌 정책 선택(Skip/BackupExisting/Overwrite).
3. 큰 디렉터리 백업 진행률, 제외 패턴(`.git`, `node_modules`).
4. 암호 메모리 처리(osascript stdout 이 잠시 평문 문자열, 앱 암호·시리얼 키 목록은 앱이 켜져 있는 동안 메모리에).
5. GPG 키링 복원 후 권한(0700)·gpg-agent 상태 점검.
- 실기 확인 대기: 수정 후 Mac 에서 백업 → 복원 전체 흐름.
