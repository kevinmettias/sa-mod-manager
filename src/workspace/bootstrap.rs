use crate::prelude::*;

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
        && install.adapter == GameAdapterId::GtaIv
    {
        return collect_gta_iv_bootstrap(game_root);
    }
    if let Some(install) = discover_install_at(game_root)
        && install.adapter == GameAdapterId::GtaV
    {
        return collect_gta_v_bootstrap(game_root);
    }
    if let Some(install) = discover_install_at(game_root)
        && matches!(
            install.adapter,
            GameAdapterId::SaintsRow2
                | GameAdapterId::SaintsRow3
                | GameAdapterId::SaintsRow3Remastered
        )
    {
        return collect_saints_row_bootstrap(game_root, install.adapter);
    }
    let mut checks = Vec::new();
    check_executable(game_root, &mut checks);
    check_file(game_root, "silent-asi", "Silent ASI loader", "vorbisFile.dll", true, &mut checks);
    check_file(game_root, "modloader-asi", "ModLoader ASI", "modloader.asi", true, &mut checks);
    check_dir(game_root, "modloader", "ModLoader folder", "modloader", true, &mut checks);
    check_file(game_root, "cleo-asi", "CLEO ASI", "CLEO.asi", true, &mut checks);
    check_dir(game_root, "cleo", "CLEO folder", "CLEO", true, &mut checks);
    check_file(game_root, "ola-asi", "Open Limit Adjuster ASI", "modloader/Open Limit Adjuster/III.VC.SA.LimitAdjuster.asi", false, &mut checks);
    check_file(game_root, "crashinfo", "CrashInfo", "CrashInfo.SA.asi", false, &mut checks);
    check_file(game_root, "nodep", "NoDEP", "_noDEP.asi", false, &mut checks);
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

fn check_file(
    game_root: &Path,
    id: &str,
    label: &str,
    relative: &str,
    required: bool,
    checks: &mut Vec<BootstrapCheck>,
)
{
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
    id: &str,
    label: &str,
    relative: &str,
    required: bool,
    checks: &mut Vec<BootstrapCheck>,
)
{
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
    if bytes.len() < 0x40
    {
        return None;
    }
    let lfanew = u32::from_le_bytes(bytes[0x3C..0x40].try_into().ok()?) as usize;
    if lfanew.saturating_add(24) > bytes.len()
    {
        return None;
    }
    if &bytes[lfanew..lfanew + 4] != b"PE\0\0"
    {
        return None;
    }
    let characteristics = u16::from_le_bytes(
        bytes[lfanew + 4 + 18..lfanew + 4 + 20].try_into().ok()?,
    );
    return Some(characteristics & 0x0020 != 0);
}

fn collect_saints_row_bootstrap(
    game_root: &Path,
    adapter: GameAdapterId,
) -> BootstrapReport
{
    let mut checks = Vec::new();
    let exe = match adapter
    {
        GameAdapterId::SaintsRow2 => "SR2_pc.exe",
        GameAdapterId::SaintsRow3 => "SaintsRowTheThird.exe",
        GameAdapterId::SaintsRow3Remastered => "SRTTR.exe",
        _ => "game.exe",
    };
    check_file(game_root, "exe", "Saints Row executable", exe, true, &mut checks);
    match adapter
    {
        GameAdapterId::SaintsRow2 =>
        {
            // Juiced is the community patch that loads Mods/<folder> content.
            check_dir(game_root, "juiced", "Juiced patch", "Juiced", false, &mut checks);
            check_dir(game_root, "mods", "Loose mods folder", "Mods", false, &mut checks);
            check_file(game_root, "d3d9", "d3d9.dll (proxy/loader)", "d3d9.dll", false, &mut checks);
            check_file(
                game_root,
                "unpatched-backup",
                "Unpatched executable backup",
                "sr2_pc_unpatched.exe",
                false,
                &mut checks,
            );
            check_file(
                game_root,
                "xdelta",
                "Juiced xdelta patcher",
                "patches/xdelta3.exe",
                false,
                &mut checks,
            );
            // Memory-heavy mods crash without the 4GB/LAA patch that Juiced sets.
            if let Some(laa) = pe_large_address_aware(&game_root.join("SR2_pc.exe"))
            {
                checks.push(BootstrapCheck {
                    id: "laa".to_string(),
                    label: "4GB / large-address-aware patch".to_string(),
                    path: "SR2_pc.exe".to_string(),
                    required: false,
                    present: laa,
                    ok: laa,
                    detail: if laa
                    {
                        "large-address-aware".to_string()
                    }
                    else
                    {
                        "not large-address-aware (apply the 4GB patch via Juiced)".to_string()
                    },
                });
            }
        }
        GameAdapterId::SaintsRow3 =>
        {
            // Legacy SR3 keeps its packed data under packfiles/pc.
            check_dir(game_root, "packfiles", "packfiles/pc data", "packfiles/pc", true, &mut checks);
            for exe in ["SaintsRowTheThird.exe", "SaintsRowTheThird_DX11.exe"]
            {
                let path = game_root.join(exe);
                if !path.is_file()
                {
                    continue;
                }
                if let Some(laa) = pe_large_address_aware(&path)
                {
                    checks.push(BootstrapCheck {
                        id: format!(
                            "laa-{}",
                            exe.trim_end_matches(".exe").to_ascii_lowercase()
                        ),
                        label: format!("{exe} 4GB / LAA patch"),
                        path: exe.to_string(),
                        required: false,
                        present: laa,
                        ok: laa,
                        detail: if laa
                        {
                            "large-address-aware".to_string()
                        }
                        else
                        {
                            "not large-address-aware".to_string()
                        },
                    });
                }
            }
        }
        GameAdapterId::SaintsRow3Remastered =>
        {
            // Remastered keeps its packed archives under cache/.
            check_dir(game_root, "cache", "Remastered cache archives", "cache", true, &mut checks);
            check_dir(game_root, "videos", "Game videos", "videos", false, &mut checks);
            check_file(game_root, "steam-api", "steam_api64.dll", "steam_api64.dll", false, &mut checks);
        }
        _ => {}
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
    check_file(
        game_root,
        "asi-loader",
        "dinput8.dll ASI loader",
        "dinput8.dll",
        false,
        &mut checks,
    );
    check_file(
        game_root,
        "asi-loader-version",
        "version.dll ASI loader",
        "version.dll",
        false,
        &mut checks,
    );
    check_file(
        game_root,
        "scripthookv",
        "ScriptHookV",
        "ScriptHookV.dll",
        false,
        &mut checks,
    );
    check_dir(game_root, "update", "Update overlay", "update", true, &mut checks);
    check_dir(game_root, "x64", "GTA V x64 data", "x64", true, &mut checks);
    check_dir(game_root, "scripts", "Scripts folder", "scripts", false, &mut checks);
    check_dir(game_root, "mods", "OpenIV mods folder", "mods", false, &mut checks);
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
    check_file(game_root, "gtaiv-exe", "GTAIV executable", "GTAIV.exe", true, &mut checks);
    check_file(
        game_root,
        "play-gtaiv",
        "PlayGTAIV launcher",
        "PlayGTAIV.exe",
        false,
        &mut checks,
    );
    // Complete Edition effectively requires FusionFix; a legacy install can run
    // without it, so a missing copy there is only a warning.
    let complete_edition = fs::read_to_string(game_root.join("update").join("update.txt"))
        .map(|text| text.to_ascii_lowercase().contains("complete edition"))
        .unwrap_or(false);
    check_file(
        game_root,
        "fusionfix",
        "GTAIV.EFLC.FusionFix",
        "plugins/GTAIV.EFLC.FusionFix.asi",
        complete_edition,
        &mut checks,
    );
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
    check_dir(game_root, "common", "GTA IV common data", "common", true, &mut checks);
    check_dir(game_root, "pc", "GTA IV pc data", "pc", true, &mut checks);
    check_dir(game_root, "update", "Update overlay", "update", false, &mut checks);
    check_dir(game_root, "tlads", "The Lost and Damned", "TLAD", false, &mut checks);
    check_dir(game_root, "tbogt", "The Ballad of Gay Tony", "TBoGT", false, &mut checks);
    check_file(game_root, "dxvk-d3d9", "DXVK d3d9", "d3d9.dll", false, &mut checks);
    check_file(game_root, "dxvk-vulkan", "DXVK vulkan", "vulkan.dll", false, &mut checks);
    check_file(game_root, "commandline", "commandline.txt", "commandline.txt", false, &mut checks);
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
