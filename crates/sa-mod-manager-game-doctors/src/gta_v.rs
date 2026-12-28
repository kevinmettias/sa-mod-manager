//! Game-specific findings for a GTA V install.

use sa_mod_manager_file_system::sandbox_fs as fs;
use crate::DoctorContext;
use crate::files::{collect_files_recursive, file_name};
use crate::finding::{Finding, FindingDraft, Severity};
use crate::script_log::collect_scripthook_log_findings;

pub fn collect_gta_v_findings(context: &DoctorContext<'_>) -> Vec<Finding>
{
    let game_root = context.game_root;
    let mut findings = Vec::new();
    let legacy = fs::is_file(&game_root.join("GTA5.exe"));
    let enhanced = fs::is_file(&game_root.join("GTA5_Enhanced.exe"));
    if legacy
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.exe",
            Severity::Info,
            "GTA V (Legacy) executable found",
        )
        .fact("Program", "GTA5.exe")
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
        .fact("Program", "GTA5_Enhanced.exe")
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
    if fs::is_dir(&game_root.join("BattlEye")) || fs::is_file(&game_root.join("GTA5_BE.exe"))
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
    if fs::is_file(&game_root.join("GTAVLauncher.exe"))
    {
        FindingDraft::new(
            "launch",
            "gta-v.launcher",
            Severity::Info,
            "GTAVLauncher.exe present",
        )
        .fact("Launcher", "GTAVLauncher.exe")
        .detail("The Social Club launcher; PlayGTAV.exe/GTA5.exe are used for direct launches.")
        .push(&mut findings);
    }
    let asi_loader = ["dinput8.dll", "version.dll"]
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| fs::is_file(&path));
    match asi_loader
    {
        Some(path) =>
        {
            FindingDraft::new(
                "bootstrap",
                "gta-v.asi_loader",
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
                "ScriptHookV and .asi mods will not load without a proxy loader.",
                &["dinput8.dll", "version.dll"],
            );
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
    if fs::is_file(&game_root.join("ScriptHookV.dll"))
    {
        FindingDraft::new(
            "bootstrap",
            "gta-v.scripthookv",
            Severity::Info,
            "ScriptHookV.dll found",
        )
        .fact("ScriptHookV", "installed")
        .detail(game_root.join("ScriptHookV.dll").display().to_string())
        .push(&mut findings);
    }
    else
    {
        let detail = context.detail_with_provider_hint(
            ".asi mods need ScriptHookV; install it beside GTA5.exe.",
            &["ScriptHookV.dll"],
        );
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
        .fact("Script files", script_files.len().to_string())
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
    if net_scripts > 0 && !fs::is_file(&game_root.join("ScriptHookVDotNet.asi"))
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
    if fs::is_dir(&game_root.join("mods"))
    {
        let mods_update_rpf = game_root.join("mods").join("update").join("update.rpf");
        FindingDraft::new(
            "layout",
            "gta-v.mods_folder",
            Severity::Info,
            "mods/ folder present",
        )
        .fact("mods folder", "present")
        .detail(if fs::is_file(&mods_update_rpf)
        {
            "OpenIV mods folder is active (mods/update/update.rpf); the game loads it over update/."
                .to_string()
        }
        else
        {
            "No mods/update/update.rpf; the mods folder is not redirecting update.rpf.".to_string()
        })
        .push(&mut findings);
    }
    if fs::is_dir(&game_root.join("update"))
    {
        FindingDraft::new(
            "layout",
            "gta-v.update_overlay",
            Severity::Info,
            "update/ overlay present",
        )
        .fact("update folder", "present")
        .detail(game_root.join("update").display().to_string())
        .push(&mut findings);
    }
    if fs::is_dir(&game_root.join("x64"))
    {
        FindingDraft::new(
            "layout",
            "gta-v.x64",
            Severity::Info,
            "x64/ data folder present",
        )
        .fact("x64 folder", "present")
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
    collect_scripthook_log_findings(game_root, context.runtime_logs, "gta-v", &mut findings);
    return findings;
}
