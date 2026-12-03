//! 테마 (시스템 / 라이트 / 다크). 색은 렌더 때마다 여기서 읽는다.

use gpui::{rgb, App, Rgba, WindowAppearance};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// 사용자가 고른 테마
#[derive(Clone, Copy, PartialEq)]
pub enum Choice {
    System,
    Light,
    Dark,
}

impl Choice {
    pub const ALL: [Choice; 3] = [Choice::System, Choice::Light, Choice::Dark];
    pub fn tag(self) -> &'static str {
        match self {
            Choice::System => "system",
            Choice::Light => "light",
            Choice::Dark => "dark",
        }
    }
    pub fn from_tag(s: &str) -> Choice {
        Self::ALL.into_iter().find(|c| c.tag() == s).unwrap_or(Choice::System)
    }
}

static CHOICE: AtomicU8 = AtomicU8::new(0);
static DARK: AtomicBool = AtomicBool::new(true);

pub fn set_choice(c: Choice) {
    CHOICE.store(c as u8, Ordering::Relaxed);
}

pub fn choice() -> Choice {
    Choice::ALL[CHOICE.load(Ordering::Relaxed) as usize]
}

/// 렌더 시작 때 호출: 시스템 모드면 현재 macOS 모양을 따른다.
pub fn apply(cx: &App) {
    let dark = match choice() {
        Choice::Light => false,
        Choice::Dark => true,
        Choice::System => matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
    };
    DARK.store(dark, Ordering::Relaxed);
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

fn pick(dark: u32, light: u32) -> Rgba {
    rgb(if is_dark() { dark } else { light })
}

/// 창 배경
pub fn bg() -> Rgba {
    pick(0x111827, 0xf9fafb)
}
/// 상태바·그룹 제목 띠·마우스 올림
pub fn panel() -> Rgba {
    pick(0x1f2937, 0xeef0f3)
}
/// 선택된 탭·사이드바 항목, 보조 버튼
pub fn active() -> Rgba {
    pick(0x374151, 0xdde1e7)
}
/// 탭 묶음(세그먼트)에서 선택된 탭 — 묶음 배경(panel) 위로 떠 보이는 색
pub fn segment() -> Rgba {
    pick(0x4b5563, 0xffffff)
}
pub fn text() -> Rgba {
    pick(0xe5e7eb, 0x111827)
}
/// 옅은 글씨 (안내 문구, 개수)
pub fn muted() -> Rgba {
    pick(0x9ca3af, 0x6b7280)
}
/// 체크박스·라디오 테두리
pub fn border() -> Rgba {
    pick(0x6b7280, 0x9ca3af)
}
/// 민감 항목 표시
pub fn warn() -> Rgba {
    pick(0xf59e0b, 0xb45309)
}
/// 위험 경고 (빨강)
pub fn danger() -> Rgba {
    pick(0xf87171, 0xdc2626)
}
/// 되돌릴 수 없는 일에 대한 강한 경고 (짙은 빨강, 굵게 쓰는 문장용)
pub fn critical() -> Rgba {
    pick(0xf87171, 0x991b1b)
}
/// 코드 상자·뷰어 배경 (syntect base16-ocean.dark / .light 배경과 같은 색)
pub fn code_bg() -> Rgba {
    pick(0x2b303b, 0xeff1f5)
}
/// 문법 강조 테마 이름 (code_bg 와 짝)
pub fn syntax_theme() -> &'static str {
    if is_dark() { "base16-ocean.dark" } else { "base16-ocean.light" }
}
