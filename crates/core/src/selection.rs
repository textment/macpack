//! 백업 탭 선택 상태 (설정 파일 `selection`). 끈 항목 id 와 뺀 하위 파일만 적는다.
//! 그래서 새 버전에 생긴 항목은 기본으로 켜지고, 없어진 항목 id 는 읽을 때 걸러 내 안내한다.
//! 형식: 첫 줄 HEADER, 그 뒤 줄마다 `off\t<id>` 또는 `exclude\t<HOME 기준 경로>`.

use crate::catalog::{label_of, CUSTOM_PREFIX};
use std::path::{Path, PathBuf};

pub const HEADER: &str = "macpack-selection 1";

#[derive(Debug, Default, PartialEq)]
pub struct Saved {
    pub off: Vec<String>,
    pub excluded: Vec<PathBuf>,
}

/// 저장할 글 (정렬해 같은 선택이면 같은 글)
pub fn format<'a>(off: impl IntoIterator<Item = &'a str>, excluded: impl IntoIterator<Item = &'a Path>) -> String {
    let mut lines: Vec<String> = off.into_iter().map(|id| format!("off\t{id}")).collect();
    lines.sort();
    let mut ex: Vec<String> = excluded.into_iter().map(|p| format!("exclude\t{}", p.display())).collect();
    ex.sort();
    lines.extend(ex);
    std::iter::once(HEADER.to_string()).chain(lines).map(|l| l + "\n").collect()
}

/// 읽기. 머리줄이 다르거나(다른 형식) 모르는 줄이 있으면 None: 호출 쪽은 전체 선택으로 시작하고 안내한다.
pub fn parse(text: &str) -> Option<Saved> {
    let mut lines = text.lines();
    if lines.next()? != HEADER {
        return None;
    }
    let mut s = Saved::default();
    for l in lines.filter(|l| !l.is_empty()) {
        match l.split_once('\t')? {
            ("off", id) => s.off.push(id.to_string()),
            ("exclude", p) => s.excluded.push(PathBuf::from(p)),
            _ => return None,
        }
    }
    Some(s)
}

/// 저장된 끈 항목 중 이 버전 카탈로그에 없는 id. 사용자 지정 항목은 목록에서 지웠을 수 있어 세지 않는다.
pub fn unknown_ids(s: &Saved) -> Vec<&str> {
    s.off.iter().map(String::as_str).filter(|id| !id.starts_with(CUSTOM_PREFIX) && label_of(id).is_none()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_bad_input() {
        let text = format(["ssh", "zshrc"], [Path::new(".ssh/id_old")]);
        let s = parse(&text).unwrap();
        assert_eq!(s.off, vec!["ssh", "zshrc"]);
        assert_eq!(s.excluded, vec![PathBuf::from(".ssh/id_old")]);
        // 다른 형식·깨진 파일은 None (앱은 전체 선택으로 시작)
        assert_eq!(parse(""), None);
        assert_eq!(parse("macpack-selection 2\noff\tssh\n"), None);
        assert_eq!(parse(&format!("{HEADER}\nweird line\n")), None);
        // 이 버전에 없는 항목(예전 버전에서 뺀 id)만 골라낸다
        let s = parse(&format(["ssh", "removed_item", "custom:foo"], [])).unwrap();
        assert_eq!(unknown_ids(&s), vec!["removed_item"]);
    }
}
