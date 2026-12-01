//! 경로 안전 검사 (복원 시 path traversal 방지).

use crate::i18n::{tr, trf, M};
use anyhow::{bail, Result};
use std::path::{Component, Path};

/// HOME 기준 상대 경로로서 안전한지 검사한다. 절대 경로, `..` 는 거부.
pub fn ensure_safe_relative(p: &Path) -> Result<()> {
    if p.as_os_str().is_empty() {
        bail!("{}", tr(M::EmptyPath));
    }
    for c in p.components() {
        match c {
            Component::Normal(_) => {}
            _ => bail!("{}", trf(M::UnsafePath, &[&p.display()])),
        }
    }
    Ok(())
}
