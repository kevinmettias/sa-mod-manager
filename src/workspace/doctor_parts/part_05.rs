
fn collect_gta_v_doctor(game_root: &Path, _install: &GameInstall) -> DoctorReport
{
    let mut findings = Vec::new();
    let legacy = game_root.join("GTA5.exe").is_file();
    let enhanced = game_root.join("GTA5_Enhanced.exe").is_file();
    if legacy
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.exe",
            Severity::Info,
            "GTA V (Legacy) executable found",
        )
        .detail(game_root.join("GTA5.exe").display().to_string())
        .push(&mut findings);
    }
    if enhanced
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.enhanced_exe",
            Severity::Info,
            "GTA V Enhanced executable found",
        )
        .detail(game_root.join("GTA5_Enhanced.exe").display().to_string())
        .push(&mut findings);
    }
    if !legacy && !enhanced
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.exe_missing",
            Severity::Error,
            "No GTA5.exe or GTA5_Enhanced.exe found",
        )
        .detail("Expected the GTA V executable in the selected game root.")
        .push(&mut findings);
    }
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if game_root.join("BattlEye").is_dir() || game_root.join("GTA5_BE.exe").is_file()
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.battleye",
            Severity::Info,
            "BattlEye anti-cheat is installed",
        )
        .detail(
            "Script and ASI mods are for single-player use; joining GTA Online with mods \
             enabled risks an account ban.",
        )
        .push(&mut findings);
    }
    if game_root.join("GTAVLauncher.exe").is_file()
    {
        FindingDraft::new(
            "launch",
            "gta-v.launcher",
            Severity::Info,
            "GTAVLauncher.exe present",
        )
        .detail("The Social Club launcher; PlayGTAV.exe/GTA5.exe are used for direct launches.")
        .push(&mut findings);
    }
    let asi_loader = ["dinput8.dll", "version.dll"]
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| path.is_file());
    match asi_loader
    {
        Some(path) => {
            FindingDraft::new(
                "bootstrap",
                "gta-v.asi_loader",
                Severity::Info,
                "ASI loader found",
            )
            .detail(path.display().to_string())
            .push(&mut findings);
        }
        None => {
            // A loader that is imported but not materialized is a different
            // problem from one that was never imported; name the provider.
            let providers = library_bootstrap_providers(game_root, &["dinput8.dll", "version.dll"]);
            let detail = if providers.is_empty() {
                "ScriptHookV and .asi mods will not load without a proxy loader.".to_string()
            } else {
                format!(
                    "ScriptHookV and .asi mods will not load without a proxy loader. {}",
                    provider_hint(game_root, &providers)
                )
            };
            FindingDraft::new(
                "bootstrap",
                "gta-v.asi_loader_missing",
                Severity::Warning,
                "No dinput8.dll or version.dll ASI loader found",
            )
            .detail(detail)
            .push(&mut findings);
        }
    }
    if game_root.join("ScriptHookV.dll").is_file()
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.scripthookv",
            Severity::Info,
            "ScriptHookV.dll found",
        )
        .detail(game_root.join("ScriptHookV.dll").display().to_string())
        .push(&mut findings);
    }
    else
    {
        let providers = library_bootstrap_providers(game_root, &["ScriptHookV.dll"]);
        let detail = if providers.is_empty() {
            ".asi mods need ScriptHookV; install it beside GTA5.exe.".to_string()
        } else {
            format!(
                ".asi mods need ScriptHookV beside GTA5.exe. {}",
                provider_hint(game_root, &providers)
            )
        };
        FindingDraft::new(
            "bootstrap",
            "gta-v.scripthookv_missing",
            Severity::Warning,
            "ScriptHookV.dll is missing",
        )
        .detail(detail)
        .push(&mut findings);
    }
    let script_files = collect_files_recursive(&game_root.join("scripts")).unwrap_or_default();
    if !script_files.is_empty()
    {
        FindingDraft::new(
            "scripts",
            "gta-v.scripts.inventory",
            Severity::Info,
            &format!("{} file(s) under scripts/", script_files.len()),
        )
        .detail(game_root.join("scripts").display().to_string())
        .push(&mut findings);
    }
    let net_scripts = script_files
        .iter()
        .filter(|path| {
            path.to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".net.dll")
        })
        .count();
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if net_scripts > 0 && !game_root.join("ScriptHookVDotNet.asi").is_file()
    {
        FindingDraft::new(
            "scripts",
            "gta-v.scripts.missing_dotnet_loader",
            Severity::Warning,
            &format!(
                "{net_scripts} ScriptHookVDotNet script(s) present but ScriptHookVDotNet.asi is missing"
            ),
        )
        .detail("`.net.dll` scripts load only through ScriptHookVDotNet; without it they never run.")
        .evidence(vec![game_root.join("scripts").display().to_string()])
        .fix("Install ScriptHookVDotNet.asi in the game root (it also needs ScriptHookV).")
        .push(&mut findings);
    }
    if game_root.join("mods").is_dir()
    {
        let mods_update_rpf = game_root.join("mods").join("update").join("update.rpf");
        FindingDraft::new(
            "layout",
            "gta-v.mods_folder",
            Severity::Info,
            "mods/ folder present",
        )
        .detail(if mods_update_rpf.is_file()
        {
            "OpenIV mods folder is active (mods/update/update.rpf); the game loads it over update/."
                .to_string()
        } else {
            "No mods/update/update.rpf; the mods folder is not redirecting update.rpf.".to_string()
        })
        .push(&mut findings);
    }
    if game_root.join("update").is_dir()
    {
        FindingDraft::new(
            "layout",
            "gta-v.update_overlay",
            Severity::Info,
            "update/ overlay present",
        )
        .detail(game_root.join("update").display().to_string())
        .push(&mut findings);
    }
    if game_root.join("x64").is_dir()
    {
        FindingDraft::new(
            "layout",
            "gta-v.x64",
            Severity::Info,
            "x64/ data folder present",
        )
        .detail(game_root.join("x64").display().to_string())
        .push(&mut findings);
    }
    else
    {
        FindingDraft::new(
            "layout",
            "gta-v.x64_missing",
            Severity::Warning,
            "x64/ data folder is missing",
        )
        .detail("A normal GTA V install has an x64/ folder beside the executable.")
        .push(&mut findings);
    }
    collect_library_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, game_root, &mut findings);
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    let script_hook_logs: Vec<&str> = GameAdapterId::GtaV
        .runtime_log_files()
        .iter()
        .map(|log| log.path)
        .collect();
    collect_scripthook_log_findings(game_root, &script_hook_logs, "gta-v", &mut findings);
    collect_profile_source_findings(game_root, &mut findings);
    collect_save_findings(game_root, &mut findings);
    return DoctorReport::new(DoctorReportSeed {
            game_root,
            profile: read_active_profile(game_root),
            activated_profile: None,
            findings,
            latest_journal,
            last_run,
        });
}

fn collect_gta_iv_doctor(game_root: &Path, install: &GameInstall) -> DoctorReport
{
    let mut findings = Vec::new();
    let exe = game_root.join("GTAIV.exe");
    if exe.is_file()
    {
        let bytes = fs::metadata(&exe).map(|meta| meta.len()).unwrap_or(0);
        FindingDraft::new(
            "bootstrap",
            "gta-iv.exe",
            Severity::Info,
            "GTA IV executable found",
        )
        .detail(format!("{} ({} bytes)", exe.display(), bytes))
        .push(&mut findings);
    }
    else
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.exe_missing",
            Severity::Error,
            "GTAIV.exe is missing",
        )
        .detail("Expected GTAIV.exe in the selected game root.")
        .push(&mut findings);
    }
    let update_marker = fs::read_to_string(game_root.join("update").join("update.txt"))
        .unwrap_or_default();
    if update_marker.to_ascii_lowercase().contains("complete edition")
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.complete_edition",
            Severity::Info,
            "GTA IV Complete Edition detected",
        )
        .detail("update/update.txt reports Complete Edition.")
        .push(&mut findings);
    }
    let fusion = game_root
        .join("plugins")
        .join("GTAIV.EFLC.FusionFix.asi");
    if fusion.is_file()
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.fusionfix",
            Severity::Info,
            "GTAIV.EFLC.FusionFix is installed",
        )
        .detail(fusion.display().to_string())
        .push(&mut findings);
    }
    else
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.fusionfix_missing",
            Severity::Warning,
            "GTAIV.EFLC.FusionFix is not installed",
        )
        .detail("Modern CE modding and the update/ overlay normally depend on FusionFix.")
        .push(&mut findings);
    }
    let loader = ["dinput8.dll", "dsound.dll"]
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| path.is_file());
    match loader
    {
        Some(path) => {
            FindingDraft::new(
                "bootstrap",
                "gta-iv.asi_loader",
                Severity::Info,
                "ASI loader found",
            )
            .detail(path.display().to_string())
            .push(&mut findings);
        }
        None => {
            let providers = library_bootstrap_providers(game_root, &["dinput8.dll", "dsound.dll"]);
            let detail = if providers.is_empty() {
                "ASI plugins under plugins/ will not load without one.".to_string()
            } else {
                format!(
                    "ASI plugins under plugins/ will not load without one. {}",
                    provider_hint(game_root, &providers)
                )
            };
            FindingDraft::new(
                "bootstrap",
                "gta-iv.asi_loader_missing",
                Severity::Warning,
                "No dinput8.dll or dsound.dll ASI loader found",
            )
            .detail(detail)
            .push(&mut findings);
        }
    }
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if game_root.join("dinput8.dll").is_file() && game_root.join("dsound.dll").is_file()
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.asi_loader_duplicate",
            Severity::Warning,
            "Two ASI loaders are present (dinput8.dll and dsound.dll)",
        )
        .detail(
            "Different proxy loaders can load the same plugins twice, causing duplicate \
             script execution. Keep only the loader your setup needs.",
        )
        .push(&mut findings);
    }
    let dxvk = ["d3d9.dll", "vulkan.dll"]
        .into_iter()
        .filter(|name| game_root.join(name).is_file())
        .count();
    FindingDraft::new(
        "graphics",
        "gta-iv.dxvk",
        Severity::Info,
        "DXVK proxy files",
    )
    .detail(format!("{dxvk} of 2 present (d3d9.dll, vulkan.dll)"))
    .push(&mut findings);
    let episodes = install
        .variants
        .iter()
        .flat_map(|variant| variant.episodes.iter())
        .cloned()
        .collect::<Vec<_>>();
    if !episodes.is_empty()
    {
        FindingDraft::new(
            "layout",
            "gta-iv.episodes",
            Severity::Info,
            "Episode data present",
        )
        .detail(episodes.join(", "))
        .push(&mut findings);
    }
    FindingDraft::new(
        "layout",
        "gta-iv.plugins",
        Severity::Info,
        "plugins/ inventory",
    )
    .detail(format!(
        "{} file(s)",
        count_files(&game_root.join("plugins"))
    ))
    .push(&mut findings);
    let command_line = fs::read_to_string(game_root.join("commandline.txt")).unwrap_or_default();
    if !command_line.trim().is_empty()
    {
        FindingDraft::new(
            "launch",
            "gta-iv.commandline",
            Severity::Info,
            "commandline.txt is present",
        )
        .detail(command_line.trim().to_string())
        .push(&mut findings);
    }
    collect_library_findings(game_root, &mut findings);
    collect_gta_iv_script_findings(game_root, &mut findings);
    collect_gta_iv_log_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, game_root, &mut findings);
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    collect_profile_source_findings(game_root, &mut findings);
    collect_save_findings(game_root, &mut findings);
    return DoctorReport::new(DoctorReportSeed {
            game_root,
            profile: read_active_profile(game_root),
            activated_profile: None,
            findings,
            latest_journal,
            last_run,
        });
}

fn count_files(root: &Path) -> usize
{
    return collect_files_recursive(root)
        .map(|files| files.len())
        .unwrap_or(0);
}
