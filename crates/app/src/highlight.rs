//! 앱 내 파일 보기용 문법 강조 (syntect → gpui HighlightStyle 범위).

use macpack_core::i18n::{tr, M};
use gpui::{rgba, HighlightStyle, Rgba, SharedString};
use std::ops::Range;
use std::sync::{OnceLock, RwLock};
use syntect::{easy::HighlightLines, highlighting::{Color, ThemeSet}, parsing::SyntaxSet, util::LinesWithEndings};

/// 뷰어 설정 (설정 창 '뷰어' 페이지). 빈 글꼴/테마 = 기본값.
pub struct Prefs {
    pub font: String,
    pub size: f32,
    /// 문법 강조 테마 이름 (`THEMES` 의 키). 비면 앱 테마(라이트/다크)를 따른다.
    pub theme: String,
}

pub static PREFS: RwLock<Prefs> = RwLock::new(Prefs { font: String::new(), size: DEFAULT_SIZE, theme: String::new() });
pub const DEFAULT_FONT: &str = "Menlo";
pub const DEFAULT_SIZE: f32 = 14.;

/// (테마 키, 보여줄 이름). syntect 기본 테마 7개 + 직접 넣은 Desert.
pub const THEMES: [(&str, &str); 8] = [
    ("InspiredGitHub", "GitHub"),
    ("Solarized (light)", "Solarized Light"),
    ("Solarized (dark)", "Solarized Dark"),
    ("Desert", "Desert"),
    ("base16-ocean.light", "Ocean Light"),
    ("base16-ocean.dark", "Ocean Dark"),
    ("base16-eighties.dark", "Eighties"),
    ("base16-mocha.dark", "Mocha"),
];

fn theme_set() -> &'static ThemeSet {
    static TS: OnceLock<ThemeSet> = OnceLock::new();
    TS.get_or_init(|| {
        let mut ts = ThemeSet::load_defaults();
        let desert = include_bytes!("../assets/themes/Desert.tmTheme");
        if let Ok(t) = ThemeSet::load_from_reader(&mut std::io::Cursor::new(&desert[..])) {
            ts.themes.insert("Desert".into(), t);
        }
        ts
    })
}

/// 지금 쓸 테마 이름 (설정값, 없으면 앱 테마에 맞춘 Ocean Light/Dark)
pub fn current_theme() -> String {
    let t = PREFS.read().unwrap().theme.clone();
    if theme_set().themes.contains_key(&t) { t } else { crate::theme::syntax_theme().to_string() }
}

pub fn font() -> String {
    let f = PREFS.read().unwrap().font.clone();
    if f.is_empty() { DEFAULT_FONT.into() } else { f }
}

pub fn font_size() -> f32 {
    PREFS.read().unwrap().size
}

fn rgba_of(c: Color) -> Rgba {
    rgba(u32::from_be_bytes([c.r, c.g, c.b, c.a]))
}

pub struct Viewer {
    /// 강조에 쓴 테마 이름과 그 배경색. 설정에서 테마를 바꾸면 다시 만든다.
    pub theme: String,
    pub bg: Rgba,
    pub title: SharedString,
    pub text: SharedString,
    pub highlights: Vec<(Range<usize>, HighlightStyle)>,
    /// '저장…' 기본 파일 이름과 원본 내용 (잘리지 않은 것)
    pub file_name: String,
    pub data: Vec<u8>,
}

/// 너무 큰 파일은 강조 없이 앞부분만 보여준다.
const MAX: usize = 512 * 1024;

/// 바이너리 파일(SQLite, 이미지 등)은 None — 호출 쪽이 기본 앱으로 연다. git 과 같은 기준: 앞 8KB 에 NUL 이 있으면 바이너리.
pub fn view(title: &str, file_name: &str, data: Vec<u8>) -> Option<Viewer> {
    // 바이너리 plist 는 plutil 로 XML 로 바꿔 보여준다. '저장…'은 원본(data) 그대로.
    let shown = if data.starts_with(b"bplist") { plist_to_xml(&data) } else { None };
    let src = shown.as_deref().unwrap_or(&data);
    if src[..src.len().min(8192)].contains(&0) {
        return None;
    }
    static SS: OnceLock<SyntaxSet> = OnceLock::new();
    let ss = SS.get_or_init(SyntaxSet::load_defaults_newlines);
    let theme_name = current_theme();
    let theme = &theme_set().themes[&theme_name];
    let bg = theme.settings.background.map_or_else(crate::theme::code_bg, rgba_of);

    let truncated = src.len() > MAX;
    let mut text = String::from_utf8_lossy(&src[..src.len().min(MAX)]).replace('\t', "    ");
    if truncated {
        text.push_str(tr(M::Truncated));
    }

    // 파일 이름(.zshrc 등) → 확장자 → 첫 줄(#!) 순. 기본 문법에 없는 것만 보정.
    let name = file_name.trim_start_matches('.');
    let alias = match name {
        // 기본 문법 세트에 zsh 설정 파일명·TOML·INI·Vim 은 없다. 셸 계열만 bash 로 보고 나머지는 일반 텍스트.
        "zshrc" | "zprofile" | "zshenv" | "tmux.conf" | "tcshrc" => Some("sh"),
        _ => None,
    };
    let syntax = alias
        .and_then(|e| ss.find_syntax_by_extension(e))
        .or_else(|| ss.find_syntax_by_extension(file_name))
        .or_else(|| ss.find_syntax_by_extension(name))
        .or_else(|| name.rsplit_once('.').and_then(|(_, e)| ss.find_syntax_by_extension(e)))
        .or_else(|| ss.find_syntax_by_first_line(&text))
        .unwrap_or_else(|| ss.find_syntax_plain_text());

    let mut highlights = Vec::new();
    let mut h = HighlightLines::new(syntax, theme);
    let mut pos = 0;
    for line in LinesWithEndings::from(&text) {
        for (style, piece) in h.highlight_line(line, ss).unwrap_or_default() {
            highlights.push((pos..pos + piece.len(), HighlightStyle { color: Some(rgba_of(style.foreground).into()), ..Default::default() }));
            pos += piece.len();
        }
    }
    // 점으로 시작하는 이름은 Finder 에서 숨겨지므로 저장 기본 이름에선 앞의 점을 뗀다
    Some(Viewer { theme: theme_name, bg, title: title.to_string().into(), text: text.into(), highlights, file_name: name.to_string(), data })
}

#[cfg(test)]
mod tests {
    #[test]
    fn ranges_cover_text_and_pick_syntax() {
        let v = super::view("t", ".zshrc", b"export A=1\n\tif true; then echo hi; fi\n".to_vec()).unwrap();
        assert_eq!(v.highlights.last().unwrap().0.end, v.text.len());
        assert!(v.highlights.len() > 3, "셸 문법으로 여러 조각이 나와야 함");
    }

    #[test]
    fn all_listed_themes_load() {
        for (key, _) in super::THEMES {
            assert!(super::theme_set().themes.contains_key(key), "{key}");
        }
    }
}

/// `plutil -convert xml1` (macOS 기본 도구) 로 바이너리 plist → XML. 실패하면 None.
fn plist_to_xml(data: &[u8]) -> Option<Vec<u8>> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("/usr/bin/plutil")
        .args(["-convert", "xml1", "-o", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    child.stdin.take()?.write_all(data).ok()?;
    let out = child.wait_with_output().ok()?;
    out.status.success().then_some(out.stdout)
}
