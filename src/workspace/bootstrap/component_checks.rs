//! The individual file, folder and executable checks a bootstrap report is built from.

use super::{Path, BootstrapCheck, detect_game_version, pe_large_address_aware};

/// One bootstrap check: what it is, where it lives, and whether it is required.
pub(super) struct CheckSpec<'a>
{
    pub(super) id: &'a str,
    pub(super) label: &'a str,
    pub(super) relative: &'a str,
    pub(super) required: bool,
}

#[cfg(test)]
pub(super) fn check_executable(game_root: &Path, checks: &mut Vec<BootstrapCheck>)
{
    let exe = ["gta_sa.exe", "gta-sa.exe"]
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| path.is_file());
    let Some(exe) = exe else {
        checks.push(BootstrapCheck {
            id: "exe".to_string(),
            label: "Game executable".to_string(),
            path: "gta_sa.exe | gta-sa.exe".to_string(),
            required: true,
            present: false,
            ok: false,
            detail: "No executable found".to_string(),
        });
        return;
    };
    let version = detect_game_version(&exe);
    let laa = pe_large_address_aware(&exe);
    let ok = version.is_cleo_supported() && laa.unwrap_or(false);
    checks.push(BootstrapCheck {
        id: "exe".to_string(),
        label: "Game executable".to_string(),
        path: exe.display().to_string(),
        required: true,
        present: true,
        ok,
        detail: format!(
            "version {version}; LAA {}",
            match laa
            {
                Some(true) => "yes",
                Some(false) => "NO",
                None => "unknown",
            }
        ),
    });
}

#[cfg(test)]
pub(super) const ESSENTIALS: [(&str, &str); 6] = [
    ("essentials-silentpatch", "SilentPatch"),
    ("essentials-widescreen-fix", "Widescreen Fix by ThirteenAG"),
    ("essentials-windowed-mode", "Windowed Mode"),
    ("essentials-frameratevigilante", "FramerateVigilante"),
    ("essentials-repairgta", "RepairGTA"),
    ("essentials-rundll32-fix", "RunDLL32 Fix"),
];

#[cfg(test)]
pub(super) fn check_essentials(game_root: &Path, checks: &mut Vec<BootstrapCheck>)
{
    let root = game_root.join("modloader").join("_ESSENTIALS");
    for (id, submod) in ESSENTIALS
    {
        let present = root.join(submod).is_dir();
        checks.push(BootstrapCheck {
            id: id.to_string(),
            label: format!("Essentials: {submod}"),
            path: format!("modloader/_ESSENTIALS/{submod}"),
            required: false,
            present,
            ok: present,
            detail: if present { "present".to_string() } else { "missing".to_string() },
        });
    }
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
