//! The individual file, folder and executable checks a bootstrap report is built from.

use super::{Path, BootstrapCheck};

/// One bootstrap check: what it is, where it lives, and whether it is required.
pub(super) struct CheckSpec<'a>
{
    pub(super) id: &'a str,
    pub(super) label: &'a str,
    pub(super) relative: &'a str,
    pub(super) required: bool,
}

pub(super) fn check_file(
    game_root: &Path,
    spec: CheckSpec<'_>,
    checks: &mut Vec<BootstrapCheck>,
)
{
    let CheckSpec {
        id,
        label,
        relative,
        required,
    } = spec;
    let path = game_root.join(relative);
    let present = path.is_file();
    checks.push(BootstrapCheck {
        id: id.to_string(),
        label: label.to_string(),
        path: relative.to_string(),
        required,
        present,
        ok: present,
        detail: if present { "present".to_string() } else { "missing".to_string() },
    });
}

pub(super) fn check_dir(
    game_root: &Path,
    spec: CheckSpec<'_>,
    checks: &mut Vec<BootstrapCheck>,
)
{
    let CheckSpec {
        id,
        label,
        relative,
        required,
    } = spec;
    let path = game_root.join(relative);
    let present = path.is_dir();
    checks.push(BootstrapCheck {
        id: id.to_string(),
        label: label.to_string(),
        path: relative.to_string(),
        required,
        present,
        ok: present,
        detail: if present { "present".to_string() } else { "missing".to_string() },
    });
}
