//! 백업 가능한 항목 카탈로그.

use crate::i18n::{tr, M};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// 선언 순서 = 화면 표시 순서
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Category {
    Secrets,
    Shell,
    Editor,
    Git,
    Terminal,
    Cloud,
    Apps,
    /// Apple Music 설정. 보관함·음원은 크기 때문에 담지 않고 다른 디스크로 옮기는 방법을 안내.
    Music,
    /// 앱에서 사용자가 직접 내보내야 하는 설정. 내보낸 파일을 EXPORTS_DIR 아래 폴더에 두면 백업된다.
    Manual,
    /// 사용자가 직접 추가한 경로
    Custom,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::Secrets => tr(M::CatSecrets),
            Category::Shell => tr(M::CatShell),
            Category::Editor => tr(M::CatEditor),
            Category::Git => "Git",
            Category::Terminal => tr(M::CatTerminal),
            Category::Cloud => tr(M::CatCloud),
            Category::Apps => tr(M::CatApps),
            Category::Music => "Apple Music",
            Category::Manual => tr(M::CatManual),
            Category::Custom => tr(M::CatCustom),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
    pub category: Category,
    /// 아카이브 안 경로 = HOME 기준 상대 경로 (파일 또는 디렉터리).
    /// 홈 밖 경로는 `ROOT_DIR/<절대 경로>` (`source_path` 참고).
    pub rel_path: &'static str,
    /// 비밀키·토큰 등 민감 정보 포함 여부 (UI 경고 + 암호화 권장)
    pub sensitive: bool,
}

impl Item {
    /// 백업할 원본 경로. 키체인만 아카이브 이름(rel_path)과 다르다.
    pub fn abs_path(&self, home: &Path) -> PathBuf {
        if self.id == KEYCHAIN_ID {
            home.join(KEYCHAIN_SRC)
        } else {
            source_path(home, self.rel_path)
        }
    }
    /// 백업할 게 있는지. 빈 폴더는 없는 것으로 본다.
    /// .DS_Store 는 백업에서 빼므로 셈하지 않는다 (Finder 로 열기만 해도 생긴다).
    /// BTT 내보내기 폴더는 .bttpreset 파일이 있어야 내보낸 것으로 본다.
    pub fn exists(&self, home: &Path) -> bool {
        let p = self.abs_path(home);
        let need_ext = (self.id == "export_btt").then_some("bttpreset");
        match std::fs::read_dir(&p) {
            Ok(mut d) => d.any(|e| {
                e.map_or(true, |e| {
                    let name = Path::new(e.file_name().as_os_str()).to_owned();
                    match need_ext {
                        Some(ext) => name.extension().is_some_and(|x| x == ext),
                        None => name.as_os_str() != ".DS_Store",
                    }
                })
            }),
            Err(_) => p.exists(),
        }
    }
}

macro_rules! item {
    ($id:expr, $label:expr, $cat:ident, $path:expr, $sens:expr) => {
        Item { id: $id, label: $label, category: Category::$cat, rel_path: $path, sensitive: $sens }
    };
}

pub fn default_catalog() -> Vec<Item> {
    vec![
        // 개발자 인증서·개인 키, 공증 프로필 등. 이전 Mac 로그인 암호로 잠금 해제.
        item!(KEYCHAIN_ID, tr(M::ItemKeychain), Secrets,
              "Library/Keychains/MacPack-login.keychain-db", true),
        // 키체인의 인증서+개인 키만 .p12 로. 키체인 통째보다 이식성 좋고 이전 로그인 암호가 필요 없다.
        item!(SIGNING_ID, tr(M::ItemSigningP12), Secrets, "Library/Keychains/MacPack-identities.p12", true),
        item!("ssh", tr(M::ItemSsh), Secrets, ".ssh", true),
        // App Store Connect API 키(.p8)는 한 번만 내려받을 수 있다. altool/notarytool 이 찾는 위치들.
        item!("asc_keys", "App Store Connect API keys (~/.appstoreconnect/private_keys)", Secrets,
              ".appstoreconnect/private_keys", true),
        item!("asc_keys_home", "App Store Connect API keys (~/private_keys)", Secrets, "private_keys", true),
        item!("asc_keys_hidden", "App Store Connect API keys (~/.private_keys)", Secrets, ".private_keys", true),
        item!("gnupg", tr(M::ItemGnupg), Secrets, ".gnupg", true),
        // 시리얼 키 보관함 (이미 age 로 암호화된 파일, 앱의 '시리얼' 탭에서 관리)
        item!("serials", tr(M::ItemSerials), Secrets, crate::vault::VAULT_REL, true),
        item!("zshrc", ".zshrc", Shell, ".zshrc", false),
        item!("zprofile", ".zprofile", Shell, ".zprofile", false),
        item!("zshenv", ".zshenv", Shell, ".zshenv", false),
        item!("local_bin", tr(M::ItemLocalBin), Shell, ".local/bin", false),
        item!("starship", "starship.toml", Shell, ".config/starship.toml", false),
        item!("vimrc", ".vimrc", Editor, ".vimrc", false),
        item!("vim", tr(M::ItemVimDir), Editor, ".vim", false),
        item!("nvim", tr(M::ItemNvim), Editor, ".config/nvim", false),
        item!("vscode_settings", "VS Code settings.json", Editor,
              "Library/Application Support/Code/User/settings.json", false),
        item!("vscode_keybindings", "VS Code keybindings.json", Editor,
              "Library/Application Support/Code/User/keybindings.json", false),
        item!("vscode_snippets", tr(M::ItemVscodeSnippets), Editor,
              "Library/Application Support/Code/User/snippets", false),
        item!("vscode_mcp", "VS Code mcp.json", Editor,
              "Library/Application Support/Code/User/mcp.json", true),
        item!("zed", tr(M::ItemZed), Editor, ".config/zed", false),
        item!("gitconfig", ".gitconfig", Git, ".gitconfig", false),
        item!("gitignore_global", ".gitignore_global", Git, ".gitignore_global", false),
        item!("hgignore_global", ".hgignore_global", Git, ".hgignore_global", false),
        item!("gh", "GitHub CLI (~/.config/gh)", Git, ".config/gh", true),
        item!("tmux", ".tmux.conf", Terminal, ".tmux.conf", false),
        item!("ghostty", tr(M::ItemGhostty), Terminal, ".config/ghostty", false),
        item!("alacritty", tr(M::ItemAlacritty), Terminal, ".config/alacritty", false),
        item!("wezterm", ".wezterm.lua", Terminal, ".wezterm.lua", false),
        // config 는 리전·프로필 등 설정, credentials 는 액세스 키. sso/cli 캐시는 만료되는 토큰이라 뺀다.
        // id "aws" 는 예전 아카이브(.aws 폴더 전체)와 카테고리를 맞추려고 자격 증명 쪽에 남긴다.
        item!("aws_config", tr(M::ItemAwsConfig), Cloud, ".aws/config", false),
        item!("aws", tr(M::ItemAws), Cloud, ".aws/credentials", true),
        item!("kube", "Kubernetes (~/.kube)", Cloud, ".kube", true),
        item!("docker", tr(M::ItemDocker), Cloud, ".docker/config.json", true),
        item!("npmrc", ".npmrc", Cloud, ".npmrc", true),
        item!("cargo_config", tr(M::ItemCargo), Cloud, ".cargo/config.toml", false),
        item!(BREWFILE_ID, tr(M::ItemBrewfile), Cloud, ".Brewfile", false),
        // ~/.claude 전체는 세션 기록·캐시가 커서 사용자 설정만 골라 담는다.
        // settings.json 의 env 에 토큰을 넣는 경우가 있어 민감 항목으로 표시.
        item!("claude_settings", "Claude Code settings.json", Cloud, ".claude/settings.json", true),
        item!("claude_md", "Claude Code CLAUDE.md", Cloud, ".claude/CLAUDE.md", false),
        item!("claude_skills", tr(M::ItemClaudeSkills), Cloud, ".claude/skills", false),
        item!("claude_agents", tr(M::ItemClaudeAgents), Cloud, ".claude/agents", false),
        item!("claude_commands", tr(M::ItemClaudeCommands), Cloud, ".claude/commands", false),
        // Claude 데스크탑은 MCP 서버 설정 파일만. 같은 폴더 나머지는 캐시·세션 데이터.
        // MCP 서버 env 에 API 키를 넣는 경우가 있어 민감 항목으로 표시.
        item!("claude_desktop", "Claude Desktop claude_desktop_config.json", Cloud,
              "Library/Application Support/Claude/claude_desktop_config.json", true),
        // Xcode 16+ 는 UserData 아래, 이전 버전은 MobileDevice 아래에 둔다.
        item!("prov_profiles", tr(M::ItemProvProfiles), Cloud,
              "Library/Developer/Xcode/UserData/Provisioning Profiles", false),
        item!("prov_profiles_old", tr(M::ItemProvProfilesOld), Cloud,
              "Library/MobileDevice/Provisioning Profiles", false),
        item!("karabiner", tr(M::ItemKarabiner), Apps, ".config/karabiner", false),
        // 보관함 위치(북마크)·재생 설정 / 이퀄라이저 프리셋. 보관함·음원 자체는 담지 않는다.
        // macOS 가 보호하는 파일이라 권한이 없으면 읽기 실패로 건너뛴다.
        item!("music_plist", tr(M::ItemMusicPlist), Music, "Library/Preferences/com.apple.Music.plist", false),
        item!("music_eq_plist", tr(M::ItemMusicEqPlist), Music, "Library/Preferences/com.apple.Music.eq.plist", false),
        // 사용자가 만든 작은 것들. 폴더째 담는다 (Preferences·Application Support 전체는 크고 위험해서 제외).
        item!("launch_agents", tr(M::ItemLaunchAgents), Apps, "Library/LaunchAgents", false),
        item!("services", tr(M::ItemServices), Apps, "Library/Services", false),
        item!("colorsync", tr(M::ItemColorSync), Apps, "Library/ColorSync", false),
        // 직접 내보내기: rel_path 는 내보낸 파일을 둘 폴더 (EXPORTS_DIR 아래). 백업·복원은 일반 항목과 같다.
        item!("export_jetbrains", tr(M::ItemExportJetbrains), Manual, "Documents/MacPack/Exports/JetBrains", false),
        item!("export_vscode", tr(M::ItemExportVscode), Manual, "Documents/MacPack/Exports/VSCode", false),
        item!("export_text_replacements", tr(M::ItemExportTextRepl), Manual,
              "Documents/MacPack/Exports/Text Replacements", false),
        item!("export_btt", tr(M::ItemExportBtt), Manual, "Documents/MacPack/Exports/BetterTouchTool", false),
        // .rayconfig 는 내보낼 때 암호를 걸지만 API 키 등이 들어갈 수 있어 민감으로 둔다.
        item!("export_raycast", tr(M::ItemExportRaycast), Manual, "Documents/MacPack/Exports/Raycast", true),
        item!("export_iterm2", tr(M::ItemExportIterm2), Manual, "Documents/MacPack/Exports/iTerm2", false),
        item!("export_alttab", tr(M::ItemExportAltTab), Manual, "Documents/MacPack/Exports/AltTab", false),
        // 내보낸 zip 에 암호가 평문으로 들어갈 수 있다.
        item!("export_safari", tr(M::ItemExportSafari), Manual, "Documents/MacPack/Exports/Safari", true),
        // Windows App(Microsoft 원격 데스크톱) 연결. .rdp 엔 호스트·사용자 이름만, 암호는 키체인.
        // 앱 데이터(샌드박스 컨테이너의 SQLite)를 직접 복사하지 않고 앱의 내보내기를 쓴다.
        item!("export_windows_app", tr(M::ItemExportWindowsApp), Manual, "Documents/MacPack/Exports/Windows App", false),
    ]
}

/// 직접 내보내기 항목의 안내문 (`{0}` = 내보낼 폴더). 다른 항목은 None.
pub fn export_guide(id: &str) -> Option<&'static str> {
    Some(tr(match id {
        "export_jetbrains" => M::GuideJetbrains,
        "export_vscode" => M::GuideVscode,
        "export_text_replacements" => M::GuideTextRepl,
        "export_btt" => M::GuideBtt,
        "export_raycast" => M::GuideRaycast,
        "export_iterm2" => M::GuideIterm2,
        "export_alttab" => M::GuideAltTab,
        "export_safari" => M::GuideSafari,
        "export_windows_app" => M::GuideWindowsApp,
        _ => return None,
    }))
}

/// 직접 내보내기 항목의 앱이 이 Mac 에 있는지 (아직 내보내지 않았어도 안내를 보여 줄지).
/// 텍스트 대치·Safari 는 macOS 기본이라 항상 true.
pub fn export_app_installed(id: &str, home: &Path) -> bool {
    let hint = match id {
        "export_jetbrains" => "Library/Application Support/JetBrains",
        "export_vscode" => "Library/Application Support/Code",
        "export_btt" => "Library/Application Support/BetterTouchTool",
        "export_raycast" => "Library/Application Support/com.raycast.macos",
        "export_iterm2" => "Library/Preferences/com.googlecode.iterm2.plist",
        "export_alttab" => "Library/Preferences/com.lwouis.alt-tab-macos.plist",
        "export_windows_app" => "Library/Containers/com.microsoft.rdc.macos",
        _ => return true,
    };
    home.join(hint).exists()
}

/// 로그인 키체인 항목 id. 원본은 KEYCHAIN_SRC, 아카이브·복원 경로는 rel_path(다른 이름).
/// 사용 중인 login 키체인을 덮어쓰면 securityd 가 꼬이므로 옆에 따로 풀고 사용자가 연다.
pub const KEYCHAIN_ID: &str = "login_keychain";
pub const KEYCHAIN_SRC: &str = "Library/Keychains/login.keychain-db";

/// Brewfile 항목 id. 파일이 미리 있지 않고 백업 시 `brew bundle dump` 로 만든다.
pub const BREWFILE_ID: &str = "brewfile";

/// 인증서·개인 키 .p12 항목 id. 백업 시 `security export` 로 만든다.
pub const SIGNING_ID: &str = "signing_p12";

/// 원본 파일 없이 백업 때 만들어 담는 항목
pub fn is_generated(id: &str) -> bool {
    id == BREWFILE_ID || id == SIGNING_ID
}

/// 로그인 키체인에 코드 서명 인증서(+개인 키)가 있는가. macOS 밖에선 false.
pub fn has_signing_identity() -> bool {
    std::process::Command::new("/usr/bin/security")
        .args(["find-identity", "-v", "-p", "codesigning", "login.keychain"])
        .output()
        // 인증서 줄은 이름을 따옴표로 감싼다 ("0 valid identities found" 엔 없음)
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains('"'))
}

/// Homebrew 실행 파일 경로. GUI 앱은 셸 PATH 를 물려받지 않으므로 표준 위치를 직접 확인.
pub fn brew_bin() -> Option<PathBuf> {
    ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
}

/// 사용자 정의 항목 id 접두사 (`custom:<아카이브 경로>`)
pub const CUSTOM_PREFIX: &str = "custom:";

/// 홈 밖 경로를 아카이브에 담는 폴더: `/Library/Foo` → `.macpack-root/Library/Foo`.
pub const ROOT_DIR: &str = ".macpack-root";

/// 아카이브 경로 → 실제 경로. `ROOT_DIR/..` 는 `/` 아래, 나머지는 HOME 아래.
pub fn source_path(home: &Path, rel: &str) -> PathBuf {
    match Path::new(rel).strip_prefix(ROOT_DIR) {
        Ok(abs) => Path::new("/").join(abs),
        Err(_) => home.join(rel),
    }
}

/// 실제 경로 → 아카이브 경로 (`source_path` 의 반대). 상대 경로·`..` 가 든 경로는 None.
pub fn archive_rel(home: &Path, p: &Path) -> Option<String> {
    let rel = match p.strip_prefix(home) {
        Ok(r) => r.to_path_buf(),
        Err(_) => Path::new(ROOT_DIR).join(p.strip_prefix("/").ok().filter(|a| !a.as_os_str().is_empty())?),
    };
    crate::paths::ensure_safe_relative(&rel).ok()?;
    rel.to_str().map(str::to_string)
}

/// 화면에 보일 경로: `~/foo` 또는 `/Library/foo`.
pub fn display_path(rel: &str) -> String {
    match Path::new(rel).strip_prefix(ROOT_DIR) {
        Ok(abs) => format!("/{}", abs.display()),
        Err(_) => format!("~/{rel}"),
    }
}

/// 사용자가 추가한 경로(아카이브 경로)를 항목으로. 이름이 비면 `display_path` 를 라벨로.
/// 민감 여부는 알 수 없어 표시하지 않는다 (암호화는 백업 옵션으로 따로 켜고 끈다).
/// ponytail: Item 이 &'static str 라 문자열을 leak 한다. 이름 입력 때 글자마다 불리지만 수십 바이트라 무시,
/// 커지면 Item 을 SharedString 으로.
pub fn custom_item(rel: &str, name: &str) -> Item {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let name = name.trim();
    Item {
        id: leak(format!("{CUSTOM_PREFIX}{rel}")),
        label: leak(if name.is_empty() { display_path(rel) } else { name.to_string() }),
        category: Category::Custom,
        rel_path: leak(rel.to_string()),
        sensitive: false,
    }
}

/// 항목 id 의 카테고리 (복원 탭 그룹 표시용). 카탈로그에 없는 id 는 앱 설정으로 분류.
pub fn category_of(id: &str) -> Category {
    if id.starts_with(CUSTOM_PREFIX) {
        return Category::Custom;
    }
    default_catalog().into_iter().find(|i| i.id == id).map_or(Category::Apps, |i| i.category)
}

/// 항목 id 의 현재 언어 라벨 (복원 탭: 아카이브엔 백업 당시 언어로 저장돼 있으므로).
pub fn label_of(id: &str) -> Option<&'static str> {
    default_catalog().into_iter().find(|i| i.id == id).map(|i| i.label)
}

/// 실제로 존재하는 항목만 반환. Brewfile 은 brew 가, .p12 는 서명 인증서가 있으면 표시.
pub fn detect(home: &Path) -> Vec<Item> {
    let has_brew = brew_bin().is_some();
    let has_signing = has_signing_identity();
    default_catalog()
        .into_iter()
        .filter(|i| i.exists(home) || (i.id == BREWFILE_ID && has_brew) || (i.id == SIGNING_ID && has_signing))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_rel_roundtrip() {
        let home = Path::new("/Users/me");
        let inside = archive_rel(home, Path::new("/Users/me/.config/x")).unwrap();
        assert_eq!(inside, ".config/x");
        let outside = archive_rel(home, Path::new("/Library/Fonts/a.ttf")).unwrap();
        assert_eq!(outside, ".macpack-root/Library/Fonts/a.ttf");
        for rel in [&inside, &outside] {
            assert_eq!(archive_rel(home, &source_path(home, rel)).as_deref(), Some(rel.as_str()));
        }
        assert_eq!(display_path(&outside), "/Library/Fonts/a.ttf");
        assert_eq!(display_path(&inside), "~/.config/x");
        assert!(archive_rel(home, home).is_none());
        assert!(archive_rel(home, Path::new("/")).is_none());
        assert!(archive_rel(home, Path::new("/a/../b")).is_none());
        assert!(archive_rel(home, Path::new("rel")).is_none());
    }
}
