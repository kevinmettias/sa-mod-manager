
/// A failed import can leave `library/<id>` with no `import.json` and no mod
/// config (the real GTA V encrypted-package attempt did). Nothing can deploy
/// it and no command lists it, so doctor names it for cleanup.
fn report_unreferenced_library_folders(
    game_root: &Path,
    referenced: &BTreeSet<String>,
    findings: &mut Vec<Finding>,
)
{
    let library_root = state_directory(game_root).join("library");
    let Ok(entries) = fs::read_dir(&library_root) else {
        return;
    };
    let mut incomplete: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            !referenced.contains(&name) && !entry.path().join("import.json").is_file()
        })
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    if incomplete.is_empty()
    {
        return;
    }
    incomplete.sort();
    FindingDraft::new(
        "library",
        "library.unreferenced",
        Severity::Info,
        &format!(
            "{} library folder(s) have no import manifest or mod config",
            incomplete.len()
        ),
    )
    .detail("A failed import can leave content here; nothing deploys it. Re-import the package to use it, or remove the folder.")
    .evidence(incomplete.iter().take(EVIDENCE_LIMIT).cloned().collect())
    .push(findings);
}

/// Name the profiles and mod configs that do not parse (`unreadable` holds
/// the mod configs the library pass found). Each breaks every command that
/// reads it, and doctor's own passes skipped them without a word.
fn report_unreadable_state_files(game_root: &Path, mut unreadable: Vec<String>, findings: &mut Vec<Finding>)
{
    if let Ok(entries) = fs::read_dir(state_directory(game_root).join("profiles"))
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            let is_profile = path.is_file()
                && path
                    .extension()
                    .and_then(OsStr::to_str)
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
            if !is_profile
            {
                continue;
            }
            if let Err(err) = read_profile_json(&path)
            {
                unreadable.push(format!("profiles/{}: {err}", entry.file_name().to_string_lossy()));
            }
        }
    }
    if unreadable.is_empty()
    {
        return;
    }
    unreadable.sort();
    FindingDraft::new(
        "state",
        "state.unreadable",
        Severity::Warning,
        &format!("{} profile or mod config file(s) cannot be read", unreadable.len()),
    )
    .detail("A file that does not parse breaks every command that reads it.")
    .fix("Restore it with `trash list` / `backup list`, or repair the JSON by hand.")
    .evidence(unreadable.iter().take(EVIDENCE_LIMIT).cloned().collect())
    .push(findings);
}

/// Report GTA IV script content: the `scripts/` inventory, and ScriptHook /
/// ScriptHookDotNet loaders that the scripts need but that are absent (those
/// scripts then silently never run).
fn collect_gta_iv_script_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let scripts = game_root.join("scripts");
    let script_files = collect_files_recursive(&scripts).unwrap_or_default();
    if script_files.is_empty()
    {
        return;
    }
    FindingDraft::new(
        "scripts",
        "gta-iv.scripts.inventory",
        Severity::Info,
        &format!("{} file(s) under scripts/", script_files.len()),
    )
    .detail(scripts.display().to_string())
    .push(findings);

    let loader_present = |names: &[&str]| {
        names.iter().any(|name| {
            game_root.join(name).is_file()
                || game_root
                    .join("plugins")
                    .join(name)
                    .is_file()
        })
    };
    let net_scripts = script_files
        .iter()
        .filter(|path| {
            path.to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".net.dll")
        })
        .count();
    if net_scripts == 0
    {
        return;
    }
    if !loader_present(&["ScriptHookDotNet.asi"])
    {
        let providers = library_bootstrap_providers(game_root, &["ScriptHookDotNet.asi"]);
        let base = "`.net.dll` scripts load only through ScriptHookDotNet; without it they never run.";
        let detail = if providers.is_empty()
        {
            base.to_string()
        }
        else
        {
            let hint = provider_hint(game_root, &providers);
            let mut detail = base.to_string();
            detail.push(' ');
            detail.push_str(&hint);
            detail
        };
        FindingDraft::new(
            "scripts",
            "gta-iv.scripts.missing_dotnet_loader",
            Severity::Warning,
            &format!(
                "{net_scripts} ScriptHookDotNet script(s) present but ScriptHookDotNet.asi is missing"
            ),
        )
        .detail(detail)
        .evidence(vec![scripts.display().to_string()])
        .fix("Install ScriptHookDotNet.asi under plugins/ (it also needs ScriptHook.dll).")
        .push(findings);
    }
    if !loader_present(&["ScriptHook.dll"])
    {
        let providers = library_bootstrap_providers(game_root, &["ScriptHook.dll"]);
        let base = "ScriptHookDotNet depends on the ScriptHook.dll native loader.";
        let detail = if providers.is_empty()
        {
            base.to_string()
        }
        else
        {
            let hint = provider_hint(game_root, &providers);
            let mut detail = base.to_string();
            detail.push(' ');
            detail.push_str(&hint);
            detail
        };
        FindingDraft::new(
            "scripts",
            "gta-iv.scripts.missing_scripthook",
            Severity::Warning,
            "ScriptHook.dll is missing; ScriptHookDotNet scripts will not load",
        )
        .detail(detail)
        .fix("Place ScriptHook.dll in the game root or plugins/.")
        .push(findings);
    }
}

fn collect_gta_iv_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let names: Vec<&str> = GameAdapterId::GtaIv
        .runtime_log_files()
        .iter()
        .map(|log| log.path)
        .collect();
    collect_scripthook_log_findings(game_root, &names, "gta-iv", findings);
}

/// Report script-loader logs: presence is informational, error/exception lines
/// are warnings with the offending lines as evidence.
fn collect_scripthook_log_findings(
    game_root: &Path,
    names: &[&str],
    id_prefix: &str,
    findings: &mut Vec<Finding>,
)
{
    let summary = collect_scripthook_log_summary(game_root, names);
    for file in &summary.files
    {
        FindingDraft::new(
            "scripts",
            &format!(
                "{id_prefix}.log.{}",
                file.name.trim_end_matches(".log").to_ascii_lowercase()
            ),
            Severity::Info,
            &format!("{} present", file.name),
        )
        .detail(format!("{} line(s), {} bytes", file.lines, file.bytes))
        .push(findings);
    }
    if summary.error_lines > 0
    {
        FindingDraft::new(
            "scripts",
            &format!("{id_prefix}.log.errors"),
            Severity::Warning,
            &format!(
                "Script logs report {} error/exception line(s)",
                summary.error_lines
            ),
        )
        .detail(
            "A failing script usually crashes the game without an in-game message; the quoted \
             lines name the script to fix or remove.",
        )
        .evidence(summary.evidence)
        .fix("Fix or remove the named script under scripts/, then relaunch.")
        .push(findings);
    }
}

/// Report `winners` overrides that stop a destination from being copied (two
/// patterns naming different providers of it), which preflight blocks at run
/// time, and patterns that decide nothing (their mod provides none of the files
/// they match, so those go by load order), which are likely stale or mistyped.
fn collect_winner_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let fix = "Clear or correct the winner (`profile-unwinner`, or the Play panel's Per-file winners).";
    if let Ok(problems) = super::compat::winner_override_problems(game_root, &profile)
    {
        for (index, problem) in problems.into_iter().enumerate()
        {
            FindingDraft::new(
                "winners",
                &format!("winners.{index}"),
                Severity::Error,
                &problem,
            )
            .detail(format!(
                "Per-file winners in profile `{profile}` decide which of a destination's \
                 providers copies it; two patterns naming different providers copy nothing."
            ))
            .fix(fix)
            .push(findings);
        }
    }
    if let Ok(idle) = super::compat::idle_winner_rules(game_root, &profile)
    {
        for (index, rule) in idle.into_iter().enumerate()
        {
            FindingDraft::new(
                "winners",
                &format!("winners.idle.{index}"),
                Severity::Warning,
                &rule,
            )
            .detail(format!(
                "A winner decides only among a destination's providers; this pattern in \
                 profile `{profile}` names a mod that provides none of its files."
            ))
            .fix(fix)
            .push(findings);
        }
    }
}

/// Report `step_choices` decisions that no longer match profile content; the
/// decision then does nothing and the shared target silently looks resolved.
fn collect_step_choice_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let Ok(problems) = super::compat::stale_step_choices(game_root, &profile) else {
        return;
    };
    for (index, problem) in problems.into_iter().enumerate()
    {
        FindingDraft::new(
            "step-choices",
            &format!("step_choices.{index}"),
            Severity::Warning,
            &problem,
        )
        .detail(format!(
            "External-tool decisions in profile `{profile}` record which mod's package to apply for a              shared game file; a decision that no longer matches a shared target does nothing."
        ))
        .fix("Re-record it with `step-choice`, or clear it with `step-unchoice`.")
        .push(findings);
    }
}

/// Report catalog dependencies that are expected but absent. Optional entries
/// stay silent so a disabled optional mod does not turn into a warning.
fn collect_dependency_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    for status in super::dependencies::collect_dependency_status(game_root)
    {
        if status.found || status.optional
        {
            continue;
        }
        let mut detail = "Listed in the dependency catalog and not detected in this install.".to_string();
        if !status.required_by.is_empty()
        {
            detail = format!("Required by: {}", status.required_by.join(", "));
        }
        let mut draft = FindingDraft::new(
            "dependencies",
            &format!("dependency.{}.missing", status.id),
            Severity::Info,
            &format!("{} is not installed", status.name),
        )
        .detail(detail);
        if status.has_source
        {
            draft = draft.fix(format!(
                "Fetch it explicitly with `fetch {} --yes`",
                status.id
            ));
        }
        draft.push(findings);
    }
}

/// Report a profile whose launch target cannot resolve (unknown variant or a
/// launcher that is not under the install). `prepare-run` refuses these before
/// copying anything; doctor surfaces them before the user tries to play.
fn collect_launch_target_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    if discover_install_at(runtime_root).is_none()
    {
        return;
    }
    let profile = read_active_profile(game_root);
    let (Ok(profile_variant), Ok(profile_launcher)) = (
        profile_variant(game_root, &profile),
        profile_launch_executable(game_root, &profile),
    ) else {
        return;
    };
    let variant = crate::settings::selected_variant()
        .map(str::to_string)
        .or(profile_variant);
    let launcher = crate::settings::selected_launcher()
        .map(str::to_string)
        .or(profile_launcher);
    match game_executable_path_for_launch(runtime_root, variant.as_deref(), launcher.as_deref())
    {
        Ok(Some(_)) => {}
        Ok(None) => {
            FindingDraft::new(
                "launch",
                "launch.target",
                Severity::Error,
                "The profile's launch target has no executable",
            )
            .detail(format!(
                "variant: {}; launcher: {}",
                variant.as_deref().unwrap_or("(install default)"),
                launcher.as_deref().unwrap_or("(variant default)")
            ))
            .fix("Set a variant/launcher this install provides (`profile-variant`, `profile-launcher`).")
            .push(findings);
        }
        Err(err) => {
            FindingDraft::new(
                "launch",
                "launch.target",
                Severity::Error,
                "The profile's launch target cannot be resolved",
            )
            .detail(err.to_string())
            .fix("Set a variant/launcher this install provides (`profile-variant`, `profile-launcher`).")
            .push(findings);
        }
    }
}

fn collect_infrastructure_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let items = inspect_infrastructure(runtime_root);
    let has_exe = items.iter().any(|item| {
        item.present && (item.relative == "gta-sa.exe" || item.relative == "gta_sa.exe")
    });
    if !has_exe
    {
        FindingDraft::new(
            "bootstrap",
            "bootstrap.exe_missing",
            Severity::Error,
            "No GTA SA executable found",
        )
        .detail("Expected gta_sa.exe or gta-sa.exe in the tree the profile launches.")
        .fix("Restore the clean 1.0 US executable (or Steam-verify/re-downgrade).")
        .push(findings);
    }
    // The ASI loader is matched by its label: the installed loader file names it.
    for (key, severity, title) in [
        ("modloader.asi", Severity::Error, "ModLoader ASI is missing"),
        ("modloader", Severity::Error, "ModLoader folder is missing"),
        ("CLEO.asi", Severity::Warning, "CLEO ASI is missing"),
        ("CLEO", Severity::Warning, "CLEO folder is missing"),
        (ASI_LOADER_LABEL, Severity::Warning, "No ASI loader is installed"),
    ]
    {
        let Some(item) = items.iter().find(|item| item.relative == key || item.label == key) else {
            continue;
        };
        if item.present
        {
            continue;
        }
        let relative = item.relative.as_str();
        let wanted = infrastructure_provider_files(item);
        let providers = library_bootstrap_providers(game_root, &wanted);
        let mut detail = infrastructure_requirement(item);
        if !providers.is_empty()
        {
            detail = format!("{detail} {}", provider_hint(game_root, &providers));
        }
        FindingDraft::new("bootstrap", &format!("bootstrap.{relative}.missing"), severity, title)
            .detail(detail)
            .evidence(vec![runtime_root.join(relative).display().to_string()])
            .push(findings);
    }
    for item in items.iter().skip(BUILTIN_INFRASTRUCTURE_CHECKS).filter(|item| !item.present)
    {
        FindingDraft::new(
            "bootstrap",
            "bootstrap.extra_check_missing",
            Severity::Info,
            &format!("Configured infrastructure check missing: {}", item.label),
        )
        .detail(format!("Configured path is absent: {}", item.relative))
        .push(findings);
    }
}

fn collect_version_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(exe) = ["gta_sa.exe", "gta-sa.exe"]
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| path.exists())
    else
    {
        return;
    };
    let version = detect_game_version(&exe);
    if !version.is_cleo_supported()
    {
        FindingDraft::new(
            "bootstrap",
            "bootstrap.exe_version",
            Severity::Error,
            "Executable version is not CLEO-compatible",
        )
        .detail(format!("{} detected as {version}.", exe.display()))
        .fix("Use the clean 1.0 US executable; do not Steam-verify over the downgrade.")
        .push(findings);
        return;
    }
    FindingDraft::new(
        "bootstrap",
        "bootstrap.exe_version",
        Severity::Info,
        &format!("Executable version: {version}"),
    )
    .detail(format!("{}", exe.display()))
    .push(findings);
}
