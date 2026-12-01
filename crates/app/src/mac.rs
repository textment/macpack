//! macOS 네이티브 대화상자 (osascript). gpui 에는 내장 텍스트 입력/파일 선택기가 없어서
//! 패스프레이즈 입력과 복원 확인은 시스템 대화상자를 사용한다. (파일 선택은 gpui 의 prompt_for_paths/new_path)
//! 인자는 `on run argv` 로 전달하므로 스크립트 문자열 주입 위험이 없다.

use macpack_core::i18n::{tr, Lang, M};
use std::process::Command;

fn osa(script: &str, args: &[&str]) -> Option<String> {
    // ponytail: osascript 는 별도 프로세스라 대화상자가 비활성으로 뜬다 (activate 로도 안 됨).
    // 파일 선택은 gpui 네이티브 패널로 옮겼고, 텍스트 입력이 필요한 패스프레이즈·확인창만 남아 있다.
    let out = Command::new("osascript").arg("-e").arg(script).args(args).output().ok()?;
    if !out.status.success() {
        return None; // 사용자가 취소한 경우 포함
    }
    let s = String::from_utf8(out.stdout).ok()?;
    Some(s.trim_end_matches('\n').to_string())
}

/// 숨김 입력 패스프레이즈 대화상자. 취소 시 None.
pub fn ask_passphrase(prompt: &str) -> Option<String> {
    osa(
        "on run argv\n\
         text returned of (display dialog (item 1 of argv) default answer \"\" \
         with hidden answer with title \"MacPack\" buttons {item 2 of argv, item 3 of argv} \
         default button (item 3 of argv) cancel button (item 2 of argv))\n\
         end run",
        &[prompt, tr(M::Cancel), tr(M::Ok)],
    )
}

/// 확인 대화상자. Esc 로 취소, 확인 시 true.
/// 기본(default) 버튼을 두지 않는다: Enter 로 실수 진행을 막고, 취소 버튼을 기본 버튼으로 하면
/// Return 키에 묶이면서 Esc 가 동작하지 않기 때문.
pub fn confirm(message: &str, ok_label: &str) -> bool {
    osa(
        "on run argv\n\
         button returned of (display dialog (item 1 of argv) with title \"MacPack\" with icon caution \
         buttons {item 3 of argv, item 2 of argv} cancel button (item 3 of argv))\n\
         end run",
        &[message, ok_label, tr(M::Cancel)],
    )
    .is_some_and(|b| b == ok_label)
}

/// 기본 앱으로 연다 (폰트 → 서체 관리자, 폴더 → Finder).
pub fn open_path(p: &std::path::Path) {
    let _ = Command::new("/usr/bin/open").arg(p).spawn();
}

/// 지정한 앱으로 연다 (`open -a`).
pub fn open_with(app: &str, p: &std::path::Path) {
    let _ = Command::new("/usr/bin/open").arg("-a").arg(app).arg(p).spawn();
}

/// Finder 에서 파일을 선택한 채로 보여준다.
pub fn reveal_path(p: &std::path::Path) {
    let _ = Command::new("/usr/bin/open").arg("-R").arg(p).spawn();
}

/// 설치된 고정폭 글꼴 가족 이름 (CoreText 의 고정폭 특성 기준), 이름순. `.`으로 시작하는 시스템 전용 글꼴은 뺀다.
pub fn mono_font_families() -> Vec<String> {
    use core_text::font_descriptor::{SymbolicTraitAccessors, TraitAccessors};
    let descs = core_text::font_collection::create_for_all_families().get_descriptors();
    let mut v: Vec<String> = descs
        .iter()
        .flat_map(|a| a.iter().filter(|d| d.traits().symbolic_traits().is_monospace()).map(|d| d.family_name()).collect::<Vec<_>>())
        .filter(|n| !n.starts_with('.'))
        .collect();
    v.sort_by_key(|n| n.to_lowercase());
    v.dedup();
    v
}

/// 시스템(첫 번째 선호) 언어. 지원하지 않거나 읽지 못하면 영어.
pub fn system_lang() -> Lang {
    let out = Command::new("defaults").args(["read", "-g", "AppleLanguages"]).output();
    out.map_or(Lang::En, |o| Lang::from_apple_languages(&String::from_utf8_lossy(&o.stdout)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn mono_fonts_include_menlo_not_helvetica() {
        let v = super::mono_font_families();
        eprintln!("{v:?}");
        assert!(v.iter().any(|f| f == "Menlo"));
        assert!(!v.iter().any(|f| f == "Helvetica"));
    }
}
