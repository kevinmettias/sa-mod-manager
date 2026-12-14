//! The GTA IV doctor report, its script inventory and its script-loader logs.

use super::{Path, GameInstall, DoctorReport, fs, FindingDraft, Severity, library_bootstrap_providers, provider_hint, count_files, collect_library_findings, collect_winner_findings, collect_step_choice_findings, collect_launch_target_findings, collect_run_findings, collect_profile_source_findings, collect_save_findings, DoctorReportSeed, read_active_profile, Finding, collect_files_recursive, GameAdapterId, collect_scripthook_log_findings};

pub(super) fn collect_gta_iv_doctor(game_root: &Path, install: &GameInstall) -> DoctorReport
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

/// Report GTA IV script content: the `scripts/` inventory, and ScriptHook /
/// ScriptHookDotNet loaders that the scripts need but that are absent (those
/// scripts then silently never run).
pub(super) fn collect_gta_iv_script_findings(game_root: &Path, findings: &mut Vec<Finding>)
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

pub(super) fn collect_gta_iv_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let names: Vec<&str> = GameAdapterId::GtaIv
        .runtime_log_files()
        .iter()
        .map(|log| log.path)
        .collect();
    collect_scripthook_log_findings(game_root, &names, "gta-iv", findings);
}
