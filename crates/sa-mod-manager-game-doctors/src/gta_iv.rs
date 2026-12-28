//! Game-specific findings for a GTA IV / EFLC install.

use crate::DoctorContext;
use crate::files::{collect_files_recursive, count_files, file_name};
use crate::finding::{Finding, FindingDraft, Severity};
use crate::script_log::collect_scripthook_log_findings;
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::Path;

pub fn collect_gta_iv_findings(context: &DoctorContext<'_>, episode_variants: &[String]) -> Vec<Finding>
{
    let game_root = context.game_root;
    let mut findings = Vec::new();
    let exe = game_root.join("GTAIV.exe");
    if fs::is_file(&exe)
    {
        let bytes = fs::metadata(&exe).map(|meta| meta.len()).unwrap_or(0);
        FindingDraft::new(
            "bootstrap",
            "gta-iv.exe",
            Severity::Info,
            "GTA IV executable found",
        )
        .fact("Program", "GTAIV.exe")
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
    let update_marker = fs::read_to_string(&game_root.join("update").join("update.txt"))
        .unwrap_or_default();
    if update_marker.to_ascii_lowercase().contains("complete edition")
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.complete_edition",
            Severity::Info,
            "GTA IV Complete Edition detected",
        )
        .fact("Edition", "Complete Edition")
        .detail("update/update.txt reports Complete Edition.")
        .push(&mut findings);
    }
    let fusion = game_root
        .join("plugins")
        .join("GTAIV.EFLC.FusionFix.asi");
    if fs::is_file(&fusion)
    {
        FindingDraft::new(
            "bootstrap",
            "gta-iv.fusionfix",
            Severity::Info,
            "GTAIV.EFLC.FusionFix is installed",
        )
        .fact("FusionFix", "installed")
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
        .find(|path| fs::is_file(&path));
    match loader
    {
        Some(path) =>
        {
            FindingDraft::new(
                "bootstrap",
                "gta-iv.asi_loader",
                Severity::Info,
                "ASI loader found",
            )
            .fact("ASI loader", file_name(&path))
            .detail(path.display().to_string())
            .push(&mut findings);
        }
        None =>
        {
            let detail = context.detail_with_provider_hint(
                "ASI plugins under plugins/ will not load without one.",
                &["dinput8.dll", "dsound.dll"],
            );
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
    if fs::is_file(&game_root.join("dinput8.dll")) && fs::is_file(&game_root.join("dsound.dll"))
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
        .filter(|name| fs::is_file(&game_root.join(name)))
        .count();
    FindingDraft::new(
        "graphics",
        "gta-iv.dxvk",
        Severity::Info,
        "DXVK proxy files",
    )
    .fact("DXVK", format!("{dxvk} of 2 files"))
    .detail(format!("{dxvk} of 2 present (d3d9.dll, vulkan.dll)"))
    .push(&mut findings);
    if !episode_variants.is_empty()
    {
        FindingDraft::new(
            "layout",
            "gta-iv.episodes",
            Severity::Info,
            "Episode data present",
        )
        .fact("Episodes", episode_variants.join(", "))
        .detail(episode_variants.join(", "))
        .push(&mut findings);
    }
    FindingDraft::new(
        "layout",
        "gta-iv.plugins",
        Severity::Info,
        "plugins/ inventory",
    )
    .fact("Plugin files", count_files(&game_root.join("plugins")).to_string())
    .detail(format!(
        "{} file(s)",
        count_files(&game_root.join("plugins"))
    ))
    .push(&mut findings);
    let command_line = fs::read_to_string(&game_root.join("commandline.txt")).unwrap_or_default();
    if !command_line.trim().is_empty()
    {
        FindingDraft::new(
            "launch",
            "gta-iv.commandline",
            Severity::Info,
            "commandline.txt is present",
        )
        .fact("commandline.txt", "in use")
        .detail(command_line.trim().to_string())
        .push(&mut findings);
    }
    collect_gta_iv_script_findings(context, &mut findings);
    collect_scripthook_log_findings(game_root, context.runtime_logs, "gta-iv", &mut findings);
    return findings;
}

/// Report GTA IV script content: the `scripts/` inventory, and ScriptHook /
/// ScriptHookDotNet loaders that the scripts need but that are absent (those
/// scripts then silently never run).
fn collect_gta_iv_script_findings(context: &DoctorContext<'_>, findings: &mut Vec<Finding>)
{
    let game_root: &Path = context.game_root;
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
    .fact("Script files", script_files.len().to_string())
    .detail(scripts.display().to_string())
    .push(findings);

    let loader_present = |names: &[&str]| {
        names.iter().any(|name| {
            fs::is_file(&game_root.join(name))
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
        let detail = context.detail_with_provider_hint(
            "`.net.dll` scripts load only through ScriptHookDotNet; without it they never run.",
            &["ScriptHookDotNet.asi"],
        );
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
        let detail = context.detail_with_provider_hint(
            "ScriptHookDotNet depends on the ScriptHook.dll native loader.",
            &["ScriptHook.dll"],
        );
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
