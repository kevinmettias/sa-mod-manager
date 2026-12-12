
/// Record a mod's ModLoader target and the folder it owns.
fn record_modloader_target(
    target: &str,
    targets: &mut Vec<String>,
    owned: &mut BTreeSet<String>,
)
{
    targets.push(target.to_string());
    let Some(folder) = target.strip_prefix("modloader/")
    else
    {
        return;
    };
    let Some(folder) = folder.split('/').next()
    else
    {
        return;
    };
    owned.insert(folder.to_ascii_lowercase());
}

fn collect_saints_row_doctor(game_root: &Path, install: &GameInstall) -> DoctorReport
{
    let mut findings = Vec::new();
    for variant in &install.variants
    {
        for executable in &variant.executables
        {
            let path = PathBuf::from(&install.root).join(executable);
            if path.is_file()
            {
                FindingDraft::new(
                    "bootstrap",
                    &format!("saints-row.{executable}"),
                    Severity::Info,
                    &format!("{executable} found"),
                )
                .detail(path.display().to_string())
                .push(&mut findings);
            }
        }
    }
    let packfiles = game_root.join("packfiles").join("pc");
    if packfiles.is_dir()
    {
        let archives = collect_files_recursive(&packfiles)
            .map(|files| {
                files
                    .iter()
                    .filter(|path| {
                        path.to_string_lossy()
                            .to_ascii_lowercase()
                            .ends_with(".vpp_pc")
                    })
                    .count()
            })
            .unwrap_or(0);
        FindingDraft::new(
            "content",
            "saints-row.packfiles",
            Severity::Info,
            "Packed game archives found",
        )
        .detail(format!(
            "{archives} .vpp_pc archive(s) under {}; the manager does not edit VPP/xdelta archives — import loose results instead",
            packfiles.display()
        ))
        .push(&mut findings);
    }
    let remastered_cache = game_root.join("cache");
    if remastered_cache.is_dir()
    {
        let archives = collect_files_recursive(&remastered_cache)
            .map(|files| {
                files
                    .iter()
                    .filter(|path| {
                        path.to_string_lossy()
                            .to_ascii_lowercase()
                            .ends_with(".vpp_pc")
                    })
                    .count()
            })
            .unwrap_or(0);
        FindingDraft::new(
            "content",
            "saints-row.remastered_archives",
            Severity::Info,
            "Remastered cache archives found",
        )
        .detail(format!(
            "{archives} .vpp_pc archive(s) under {}; archive edits stay manual (OpenIV is not used for Saints Row)",
            remastered_cache.display()
        ))
        .push(&mut findings);
    }
    let dumps = game_root.join("dumps");
    if let Ok(entries) = fs::read_dir(&dumps)
    {
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        if !names.is_empty()
        {
            let newest = names.last().cloned().unwrap_or_default();
            let build_id = read_text_any_encoding(&dumps.join(&newest).join("build_id.txt"));
            let build_note = if build_id.is_empty()
            {
                String::new()
            }
            else
            {
                format!(" (game build {build_id})")
            };
            let stamp = format_dump_timestamp(&newest)
                .map(|stamp| format!(" ({stamp})"))
                .unwrap_or_default();
            FindingDraft::new(
                "content",
                "saints-row.crash_dumps",
                Severity::Info,
                &format!("{} crash dump(s) found", names.len()),
            )
            .detail(format!(
                "Newest: {newest}{stamp}{build_note} in {}; dumps are written after a crash — remove old ones, and check the last-changed mod if crashes are recent.",
                dumps.display()
            ))
            .push(&mut findings);
        }
    }
    let mods = game_root.join("mods");
    if mods.is_dir()
    {
        let folder_names: Vec<String> = fs::read_dir(&mods)
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok())
                    .filter(|entry| entry.path().is_dir())
                    .map(|entry| entry.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        let juiced_core = folder_names
            .iter()
            .filter(|name| install.adapter.is_runtime_patch_folder(name))
            .count();
        FindingDraft::new(
            "content",
            "saints-row.mods",
            Severity::Info,
            "Loose mods folder found",
        )
        .detail(format!(
            "{} file(s) across {} folder(s) ({} Juiced core) under {}",
            count_files(&mods),
            folder_names.len(),
            juiced_core,
            mods.display()
        ))
        .push(&mut findings);
    }
    // Juiced is the SR2 patch that loads Mods/<folder> content.
    if install.adapter == GameAdapterId::SaintsRow2
    {
        let juiced = game_root.join("Juiced").is_dir()
            || game_root.join("JuicedPatch.exe").is_file()
            || game_root.join("JuicedSteamXDel.bat").is_file();
        if juiced
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.juiced",
                Severity::Info,
                "Juiced patch detected",
            )
            .detail("SR2 loads Mods/<folder> content through Juiced.")
            .push(&mut findings);
        }
        let unpatched_backup = game_root.join("SR2_pc.exe.bak").is_file()
            || game_root.join("sr2_pc_unpatched.exe").is_file();
        if unpatched_backup
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.patched_exe_backup",
                Severity::Info,
                "Unpatched executable backup present",
            )
            .detail(
                "A patch replaced SR2_pc.exe and kept the original as SR2_pc.exe.bak / sr2_pc_unpatched.exe.",
            )
            .push(&mut findings);
        }
        let xdelta = game_root.join("patches").join("xdelta3.exe");
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if xdelta.is_file() || game_root.join("patches").is_dir()
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.patch_assets",
                Severity::Info,
                "Juiced patch assets present",
            )
            .detail(
                "patches/ holds the xdelta patcher and .vcdiff data; the manager never edits the executable or applies patches itself.",
            )
            .push(&mut findings);
        }
        // The 4GB/LAA flag matters for memory-heavy mods; Juiced usually sets it.
        if let Some(laa) = super::bootstrap::pe_large_address_aware(&game_root.join("SR2_pc.exe"))
        {
            if laa
            {
                FindingDraft::new(
                    "bootstrap",
                    "saints-row.laa",
                    Severity::Info,
                    "SR2_pc.exe is large-address-aware",
                )
                .detail("The 4GB address-space patch is applied.")
                .push(&mut findings);
            }
            else
            {
                FindingDraft::new(
                    "bootstrap",
                    "saints-row.laa_missing",
                    Severity::Warning,
                    "SR2_pc.exe is not large-address-aware",
                )
                .detail(
                    "Memory-heavy mods may crash without the 4GB patch; Juiced or a LAA patcher enables it.",
                )
                .fix("Apply the 4GB/LAA patch with the game's own tool; the manager never patches the executable.")
                .push(&mut findings);
            }
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if mods.is_dir() && !juiced && count_files(&mods) > 0
        {
            FindingDraft::new(
                "content",
                "saints-row.mods_without_juiced",
                Severity::Warning,
                "Mods/ has content but the Juiced patch was not found",
            )
            .detail(
                "SR2 does not load Mods/ folders on its own; those mods will not load without Juiced.",
            )
            .push(&mut findings);
        }
        let crash_dumps = game_root.join("Juiced").join("CrashDumps");
        if let Ok(entries) = fs::read_dir(&crash_dumps)
        {
            let mut dumps: Vec<String> = entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .filter(|name| name.to_ascii_lowercase().ends_with(".dmp"))
                .collect();
            dumps.sort();
            if !dumps.is_empty()
            {
                let newest = dumps.last().cloned().unwrap_or_default();
                let stamp = format_dump_timestamp(&newest)
                    .map(|stamp| format!(" ({stamp})"))
                    .unwrap_or_default();
                FindingDraft::new(
                    "content",
                    "saints-row.juiced_crash_dumps",
                    Severity::Info,
                    &format!("{} Juiced crash dump(s) found", dumps.len()),
                )
                .detail(format!(
                    "Newest: {newest}{stamp} in {}; a crash shortly after installing a Mods/ folder usually points at that mod.",
                    crash_dumps.display()
                ))
                .push(&mut findings);
            }
        }
        collect_saints_row_juiced_log_findings(game_root, &mut findings);
    }
    // Legacy SR3 is 32-bit too; both launch targets benefit from the 4GB flag.
    if install.adapter == GameAdapterId::SaintsRow3
    {
        let changelist = read_capped(
            &game_root.join("changelist.txt"),
            MAX_CONTROL_FILE_BYTES,
        )
        .map(|text| text.trim().to_string())
        .unwrap_or_default();
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if !changelist.is_empty() && changelist.chars().all(|character| character.is_ascii_digit())
        {
            FindingDraft::new(
                "bootstrap",
                "saints-row.changelist",
                Severity::Info,
                &format!("Steam changelist {changelist}"),
            )
            .detail("Build marker shipped beside SaintsRowTheThird.exe.")
            .push(&mut findings);
        }
        for exe in ["SaintsRowTheThird.exe", "SaintsRowTheThird_DX11.exe"]
        {
            let path = game_root.join(exe);
            if !path.is_file()
            {
                continue;
            }
            let Some(laa) = super::bootstrap::pe_large_address_aware(&path) else {
                continue;
            };
            let id = format!(
                "saints-row.laa.{}",
                exe.trim_end_matches(".exe").to_ascii_lowercase()
            );
            if laa
            {
                FindingDraft::new(
                    "bootstrap",
                    &id,
                    Severity::Info,
                    &format!("{exe} is large-address-aware"),
                )
                .detail("The 4GB address-space patch is applied.")
                .push(&mut findings);
            }
            else
            {
                FindingDraft::new(
                    "bootstrap",
                    &id,
                    Severity::Warning,
                    &format!("{exe} is not large-address-aware"),
                )
                .detail("Memory-heavy mods may crash without the 4GB patch.")
                .fix("Apply the 4GB/LAA patch with the game's own tool; the manager never patches the executable.")
                .push(&mut findings);
            }
        }
    }
    for proxy in ["d3d9.dll", "JuicedPatch.exe", "JuicedPatch.dll"]
    {
        if game_root.join(proxy).is_file()
        {
            FindingDraft::new(
                "bootstrap",
                &format!("saints-row.{proxy}"),
                Severity::Info,
                &format!("{proxy} present (proxy/loader)"),
            )
            .detail("Treated as a bootstrap file; the manager will not overwrite it automatically.")
            .push(&mut findings);
        }
    }
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    collect_library_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, game_root, &mut findings);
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

/// Warn when an enabled profile mod's install-root source is missing from disk
/// (deleted library, moved folder). The run would silently skip it; preflight
/// says the same at run time, this surfaces it in the health report.
fn collect_profile_source_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile_name = read_active_profile(game_root);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else {
        return;
    };
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            // `optional` marks where a root came from, not whether a run
            // copies it; every enabled root is deployed and must be checked.
            if !root.enabled
            {
                continue;
            }
            let Ok(relative) = path_from_package_root(&root.source) else {
                continue;
            };
            let source = if root.source == "."
            {
                source_root.clone()
            }
            else
            {
                source_root.join(relative)
            };
            if !source.exists()
            {
                FindingDraft::new(
                    "profile",
                    "profile.missing_source",
                    Severity::Warning,
                    &format!(
                        "{}: install root `{}` source is missing",
                        config.id, root.source
                    ),
                )
                .detail(source.display().to_string())
                .fix("Re-import the package or restore its library from trash.")
                .push(findings);
            }
        }
    }
}
