use crate::prelude::*;

/// The PE fields this module reads to judge large-address-awareness.
const DOS_HEADER_BYTES: usize = 0x40;
const PE_OFFSET_AT: usize = 0x3C;
const PE_SIGNATURE_BYTES: usize = 4;
const PE_HEADER_MIN_BYTES: usize = 24;
const COFF_CHARACTERISTICS_AT: usize = 18;
const COFF_CHARACTERISTICS_END: usize = 20;
const CHARACTERISTICS_LARGE_ADDRESS_AWARE: u16 = 0x0020;
use crate::game::BootstrapKind;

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

/// One bootstrap check: what it is, where it lives, and whether it is required.
struct CheckSpec<'a>
{
    id: &'a str,
    label: &'a str,
    relative: &'a str,
    required: bool,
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

fn collect_gta_iv_bootstrap(game_root: &Path) -> BootstrapReport
{
    let mut checks = Vec::new();
    check_file(game_root, CheckSpec {
            id: "gtaiv-exe",
            label: "GTAIV executable",
            relative: "GTAIV.exe",
            required: true,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "play-gtaiv",
            label: "PlayGTAIV launcher",
            relative: "PlayGTAIV.exe",
            required: false,
        }, &mut checks);
    // Complete Edition effectively requires FusionFix; a legacy install can run
    // without it, so a missing copy there is only a warning.
    let complete_edition = fs::read_to_string(game_root.join("update").join("update.txt"))
        .map(|text| text.to_ascii_lowercase().contains("complete edition"))
        .unwrap_or(false);
    check_file(game_root, CheckSpec {
            id: "fusionfix",
            label: "GTAIV.EFLC.FusionFix",
            relative: "plugins/GTAIV.EFLC.FusionFix.asi",
            required: complete_edition,
        }, &mut checks);
    let loader = ["dinput8.dll", "dsound.dll"]
        .into_iter()
        .find(|name| game_root.join(name).is_file());
    checks.push(BootstrapCheck {
        id: "asi-loader".to_string(),
        label: "ASI loader".to_string(),
        path: "dinput8.dll | dsound.dll".to_string(),
        required: false,
        present: loader.is_some(),
        ok: loader.is_some(),
        detail: loader
            .map(|name| format!("{name} present"))
            .unwrap_or_else(|| "missing".to_string()),
    });
    check_dir(game_root, CheckSpec {
            id: "common",
            label: "GTA IV common data",
            relative: "common",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "pc",
            label: "GTA IV pc data",
            relative: "pc",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "update",
            label: "Update overlay",
            relative: "update",
            required: false,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "tlads",
            label: "The Lost and Damned",
            relative: "TLAD",
            required: false,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "tbogt",
            label: "The Ballad of Gay Tony",
            relative: "TBoGT",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "dxvk-d3d9",
            label: "DXVK d3d9",
            relative: "d3d9.dll",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "dxvk-vulkan",
            label: "DXVK vulkan",
            relative: "vulkan.dll",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "commandline",
            label: "commandline.txt",
            relative: "commandline.txt",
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

/// Persist the observed sizes/hashes of present components as the local
/// known-good baseline. Explicit and local; never used as publisher trust.
pub(crate) fn learn_bootstrap_baseline(game_root: &Path) -> Result<PathBuf, AppError>
{
    let report = collect_bootstrap_report(game_root);
    let mut observations = Vec::new();
    for check in report.checks.iter().filter(|check| check.present)
    {
        let path = game_root.join(&check.path);
        if !path.is_file()
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        observations.push(serde_json::json!({
            "id": check.id,
            "path": check.path,
            "bytes": metadata.len(),
            "sha256": sha256_file(&path)?,
        }));
    }
    let path = state_directory(game_root).join("bootstrap-observed.json");
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "version": 1,
        "observations": observations,
    }))
    .map_err(|err| AppError::Tool(format!("serialize bootstrap baseline: {err}")))?;
    fs::write(&path, format!("{text}\n"))?;
    return Ok(path);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn saints_row_bootstrap_uses_each_games_layout()
    {
        let sr2 = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-sr2-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&sr2).expect("create fixture");
        fs::write(sr2.join("SR2_pc.exe"), b"exe").expect("write fixture");
        let report = collect_bootstrap_report(&sr2);
        assert_eq!(report.errors, 0);
        assert!(report
            .checks
            .iter()
            .any(|check| check.id == "exe" && check.ok));
        fs::remove_dir_all(&sr2).expect("remove fixture");

        // Legacy SR3 keeps its packed data under packfiles/pc.
        let sr3 = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-sr3-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&sr3).expect("create fixture");
        fs::write(sr3.join("SaintsRowTheThird.exe"), b"exe").expect("write fixture");
        let missing = collect_bootstrap_report(&sr3);
        assert!(missing.errors >= 1);
        fs::create_dir_all(sr3.join("packfiles").join("pc")).expect("create fixture");
        let complete = collect_bootstrap_report(&sr3);
        assert_eq!(complete.errors, 0);
        fs::remove_dir_all(&sr3).expect("remove fixture");

        // Remastered has no packfiles/ tree.
        let remastered = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-sr3r-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&remastered).expect("create fixture");
        fs::write(remastered.join("SRTTR.exe"), b"exe").expect("write fixture");
        let missing_cache = collect_bootstrap_report(&remastered);
        assert!(missing_cache.errors >= 1);
        fs::create_dir_all(remastered.join("cache")).expect("create fixture");
        let report = collect_bootstrap_report(&remastered);
        assert_eq!(report.errors, 0);
        fs::remove_dir_all(&remastered).expect("remove fixture");
    }

    #[test]
    fn gta_v_bootstrap_requires_update_and_x64_data()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-v-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("update")).expect("create fixture");
        fs::create_dir_all(root.join("x64")).expect("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        let report = collect_bootstrap_report(&root);
        assert_eq!(report.errors, 0);
        assert!(report
            .checks
            .iter()
            .any(|check| check.id == "update" && check.ok));
        assert!(report
            .checks
            .iter()
            .any(|check| check.id == "x64" && check.ok));
        fs::remove_dir_all(root.join("x64")).expect("remove fixture");
        let missing = collect_bootstrap_report(&root);
        assert!(missing.errors >= 1);
        assert!(missing
            .checks
            .iter()
            .any(|check| check.id == "x64" && check.required && !check.ok));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn gta_iv_fusionfix_is_required_only_for_complete_edition()
    {
        let legacy = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-iv-legacy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(legacy.join("common")).expect("create fixture");
        fs::create_dir_all(legacy.join("pc")).expect("create fixture");
        fs::write(legacy.join("GTAIV.exe"), b"exe").expect("write fixture");
        let legacy_report = collect_bootstrap_report(&legacy);
        assert_eq!(legacy_report.errors, 0);
        assert!(legacy_report
            .checks
            .iter()
            .any(|check| check.id == "fusionfix" && !check.present));
        fs::remove_dir_all(&legacy).expect("remove fixture");

        let ce = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-iv-ce-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(ce.join("common")).expect("create fixture");
        fs::create_dir_all(ce.join("pc")).expect("create fixture");
        fs::create_dir_all(ce.join("update")).expect("create fixture");
        fs::write(ce.join("GTAIV.exe"), b"exe").expect("write fixture");
        fs::write(ce.join("update").join("update.txt"), "Complete Edition")
            .expect("write fixture");
        let ce_report = collect_bootstrap_report(&ce);
        assert!(ce_report.errors >= 1);
        assert!(ce_report
            .checks
            .iter()
            .any(|check| check.id == "fusionfix" && check.required && !check.ok));
        fs::remove_dir_all(&ce).expect("remove fixture");
    }

    #[test]
    fn missing_required_bootstrap_is_an_error()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-bootstrap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        let report = collect_bootstrap_report(&root);
        assert!(report.errors > 0);
        assert!(report.checks.iter().any(|check| check.id == "exe" && !check.ok));
        fs::remove_dir_all(&root).expect("remove the test fixture");
    }
}
