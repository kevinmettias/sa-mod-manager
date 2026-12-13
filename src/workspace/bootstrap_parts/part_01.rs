use crate::prelude::*;

/// The PE fields this module reads to judge large-address-awareness.
const DOS_HEADER_BYTES: usize = 0x40;
const PE_OFFSET_AT: usize = 0x3C;
const PE_SIGNATURE_BYTES: usize = 4;
const PE_HEADER_MIN_BYTES: usize = 24;
const COFF_CHARACTERISTICS_AT: usize = 18;
const COFF_CHARACTERISTICS_END: usize = 20;
const CHARACTERISTICS_LARGE_ADDRESS_AWARE: u16 = 0x0020;


#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapCheck
{
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) required: bool,
    pub(crate) present: bool,
    pub(crate) ok: bool,
    pub(crate) detail: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct BootstrapReport
{
    pub(crate) version: u32,
    pub(crate) game_root: String,
    pub(crate) checks: Vec<BootstrapCheck>,
    pub(crate) errors: usize,
    pub(crate) warnings: usize,
}

pub(crate) fn collect_bootstrap_report(game_root: &Path) -> BootstrapReport
{
pub(crate)     use crate::game::BootstrapKind;
    if let Some(install) = discover_install_at(game_root)
    {
        match install.adapter.bootstrap_kind()
        {
            BootstrapKind::GtaIv => return collect_gta_iv_bootstrap(game_root),
            BootstrapKind::GtaV => return collect_gta_v_bootstrap(game_root),
            BootstrapKind::SaintsRow =>
            {
                return collect_saints_row_bootstrap(game_root, install.adapter);
            }
            BootstrapKind::GtaSa => {}
        }
    }
    let mut checks = Vec::new();
    check_executable(game_root, &mut checks);
    check_file(game_root, CheckSpec {
            id: "silent-asi",
            label: "Silent ASI loader",
            relative: "vorbisFile.dll",
            required: true,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "modloader-asi",
            label: "ModLoader ASI",
            relative: "modloader.asi",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "modloader",
            label: "ModLoader folder",
            relative: "modloader",
            required: true,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "cleo-asi",
            label: "CLEO ASI",
            relative: "CLEO.asi",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "cleo",
            label: "CLEO folder",
            relative: "CLEO",
            required: true,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "ola-asi",
            label: "Open Limit Adjuster ASI",
            relative: "modloader/Open Limit Adjuster/III.VC.SA.LimitAdjuster.asi",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "crashinfo",
            label: "CrashInfo",
            relative: "CrashInfo.SA.asi",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "nodep",
            label: "NoDEP",
            relative: "_noDEP.asi",
            required: false,
        }, &mut checks);
    check_essentials(game_root, &mut checks);
    let errors = checks
        .iter()
        .filter(|check| check.required && !check.ok)
        .count();
    let warnings = checks
        .iter()
        .filter(|check| !check.required && !check.ok)
        .count();
    return BootstrapReport {
        version: 1,
        game_root: game_root.display().to_string(),
        checks,
        errors,
        warnings,
    };
}

fn collect_gta_v_bootstrap(game_root: &Path) -> BootstrapReport
{
    let mut checks = Vec::new();
    let executables: Vec<&str> = ["GTA5.exe", "GTA5_Enhanced.exe"]
        .into_iter()
        .filter(|name| game_root.join(name).is_file())
        .collect();
    checks.push(BootstrapCheck {
        id: "exe".to_string(),
        label: "GTA V executable".to_string(),
        path: "GTA5.exe | GTA5_Enhanced.exe".to_string(),
        required: true,
        present: !executables.is_empty(),
        ok: !executables.is_empty(),
        detail: if executables.is_empty()
        {
            "missing".to_string()
        }
        else
        {
            format!("{} present", executables.join(", "))
        },
    });
    check_file(game_root, CheckSpec {
            id: "asi-loader",
            label: "dinput8.dll ASI loader",
            relative: "dinput8.dll",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "asi-loader-version",
            label: "version.dll ASI loader",
            relative: "version.dll",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "scripthookv",
            label: "ScriptHookV",
            relative: "ScriptHookV.dll",
            required: false,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "update",
            label: "Update overlay",
            relative: "update",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "x64",
            label: "GTA V x64 data",
            relative: "x64",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "scripts",
            label: "Scripts folder",
            relative: "scripts",
            required: false,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "mods",
            label: "OpenIV mods folder",
            relative: "mods",
            required: false,
        }, &mut checks);
    let errors = checks
        .iter()
        .filter(|check| check.required && !check.ok)
        .count();
    let warnings = checks
        .iter()
        .filter(|check| !check.required && !check.ok)
        .count();
    return BootstrapReport {
        version: 1,
        game_root: game_root.display().to_string(),
        checks,
        errors,
        warnings,
    };
}

/// One bootstrap check: what it is, where it lives, and whether it is required.
struct CheckSpec<'a>
{
    id: &'a str,
    label: &'a str,
    relative: &'a str,
    required: bool,
}

fn collect_saints_row_bootstrap(
    game_root: &Path,
    adapter: GameAdapterId,
) -> BootstrapReport
{
    let mut checks = Vec::new();
    let exe = adapter.runtime_executable().unwrap_or("game.exe");
    check_file(game_root, CheckSpec {
            id: "exe",
            label: "Saints Row executable",
            relative: exe,
            required: true,
        }, &mut checks);
    for spec in adapter.runtime_checks()
    {
        if spec.directory
        {
            check_dir(game_root, CheckSpec {
            id: spec.id,
            label: spec.label,
            relative: spec.relative,
            required: spec.required,
        }, &mut checks);
        }
        else
        {
            check_file(game_root, CheckSpec {
            id: spec.id,
            label: spec.label,
            relative: spec.relative,
            required: spec.required,
        }, &mut checks);
        }
    }
    for exe in adapter.large_address_aware_executables()
    {
        let path = game_root.join(exe);
        if !path.is_file()
        {
            continue;
        }
        let Some(laa) = pe_large_address_aware(&path) else {
            continue;
        };
        let detail = if laa
        {
            "large-address-aware".to_string()
        }
        else
        {
            adapter.large_address_aware_missing_detail().to_string()
        };
        checks.push(BootstrapCheck {
            id: adapter.large_address_aware_id(exe),
            label: adapter.large_address_aware_label(exe),
            path: exe.to_string(),
            required: false,
            present: laa,
            ok: laa,
            detail,
        });
    }
    let errors = checks
        .iter()
        .filter(|check| check.required && !check.ok)
        .count();
    let warnings = checks
        .iter()
        .filter(|check| !check.required && !check.ok)
        .count();
    return BootstrapReport {
        version: 1,
        game_root: game_root.display().to_string(),
        checks,
        errors,
        warnings,
    };
}

fn check_executable(game_root: &Path, checks: &mut Vec<BootstrapCheck>)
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

fn check_essentials(game_root: &Path, checks: &mut Vec<BootstrapCheck>)
{
    const SUBMODS: [&str; 6] = [
        "SilentPatch",
        "Widescreen Fix by ThirteenAG",
        "Windowed Mode",
        "FramerateVigilante",
        "RepairGTA",
        "RunDLL32 Fix",
    ];
    let root = game_root.join("modloader").join("_ESSENTIALS");
    for submod in SUBMODS
    {
        let present = root.join(submod).is_dir();
        checks.push(BootstrapCheck {
            id: format!("essentials.{submod}"),
            label: format!("Essentials: {submod}"),
            path: format!("modloader/_ESSENTIALS/{submod}"),
            required: false,
            present,
            ok: present,
            detail: if present { "present".to_string() } else { "missing".to_string() },
        });
    }
}

pub(crate) fn pe_large_address_aware(path: &Path) -> Option<bool>
{
    let bytes = fs::read(path).ok()?;
    if bytes.len() < DOS_HEADER_BYTES
    {
        return None;
    }
    let lfanew = u32::from_le_bytes(bytes[PE_OFFSET_AT..DOS_HEADER_BYTES].try_into().ok()?) as usize;
    if lfanew.saturating_add(PE_HEADER_MIN_BYTES) > bytes.len()
    {
        return None;
    }
    if &bytes[lfanew..lfanew + PE_SIGNATURE_BYTES] != b"PE\0\0"
    {
        return None;
    }
    let characteristics = u16::from_le_bytes(
        bytes[lfanew + PE_SIGNATURE_BYTES + COFF_CHARACTERISTICS_AT..lfanew + PE_SIGNATURE_BYTES + COFF_CHARACTERISTICS_END].try_into().ok()?,
    );
    return Some(characteristics & CHARACTERISTICS_LARGE_ADDRESS_AWARE != 0);
}

fn check_file(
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

fn check_dir(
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
