//! Findings from modloader.ini: the activated profile and stale manager profile
//! sections.

use crate::finding::{Finding, FindingDraft, Severity};
use sa_mod_manager_modloader_ini::{LoaderFacts, modloader_active_profile, parse_modloader_priorities_for};
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::Path;

/// Stale manager-owned profile sections and an active profile reset the host
/// computed for `modloader.ini`.
pub struct StalePruneInput
{
    pub removed_profiles: Vec<String>,
    pub reset_active_profile: bool,
}

/// Package- and manager-resolved inputs for ModLoader ini findings.
pub struct ModloaderIniContext<'a>
{
    /// What the package declares about the loader.
    pub declared: &'a LoaderFacts,
    pub modloader_folder: &'a Path,
    pub config_file: &'a Path,
    pub asi_names: &'a [String],
    pub runtime_root: &'a Path,
    /// The decoded ini text, when the file could be read.
    pub ini_text: Option<&'a str>,
    /// Manager active profile name.
    pub manager_profile: &'a str,
    /// Managed ModLoader profile name for `manager_profile`.
    pub managed_profile: &'a str,
    /// The game plays from this folder through the manager, which names the
    /// managed profile at the start; what the file activates does not count.
    pub is_started_by_manager: bool,
}

/// The program's own sections for profiles that no longer exist.
pub fn collect_modloader_stale_findings(prune: &StalePruneInput) -> Vec<Finding>
{
    let mut findings = Vec::new();
    if prune.removed_profiles.is_empty() && !prune.reset_active_profile
    {
        return findings;
    }
    let mut evidence = prune.removed_profiles.clone();
    if prune.reset_active_profile
    {
        evidence.push("[Folder.Config] Profile points at a missing managed profile".to_string());
    }
    FindingDraft::new(
        "modloader",
        "modloader.stale_managed_profiles",
        Severity::Info,
        "modloader.ini contains stale managed profile sections",
    )
    .detail("These sections belong to profiles the manager no longer has; they are safe to prune.")
    .evidence(evidence)
    .fix("Run `modloader prune` to remove them through a journaled edit.")
    .push(&mut findings);
    return findings;
}

pub fn collect_modloader_ini_findings(context: &ModloaderIniContext<'_>) -> (Vec<Finding>, Option<String>)
{
    let mut findings = Vec::new();
    let ini_path = context.config_file;
    let Some(text) = context.ini_text else
    {
        if context
            .asi_names
            .iter()
            .any(|name| fs::exists(&context.runtime_root.join(name)))
        {
            // A run takes out again what it wrote, so this is how the folder looks between runs.
            FindingDraft::new(
                "modloader",
                "modloader.ini_missing",
                Severity::Info,
                "modloader.ini comes with a run",
            )
            .fact("modloader.ini", "comes with a run")
            .detail("The manager writes this file when your mods need an order of their own, and takes it out again after the game.")
            .push(&mut findings);
        }
        return (findings, None);
    };
    let managed = context.managed_profile;
    let has_managed_section = text.contains(&format!("[Profiles.{managed}.Priority]"));
    let active = if has_managed_section && context.is_started_by_manager
    {
        managed.to_string()
    }
    else
    {
        modloader_active_profile(text, context.declared)
    };
    // Any profile this manager owns left active is a mismatch worth
    // reporting, even when the intended profile was never materialized: the
    // game would load a managed tree the manager is not driving.
    let foreign_managed = context.declared.is_managed(&active);
    let differs = !active.eq_ignore_ascii_case(managed);
    let manager_tree_involved = has_managed_section || foreign_managed;
    if differs && manager_tree_involved
    {
        let pending = if has_managed_section
        {
            ""
        }
        else
        {
            " The managed profile has not been materialized yet."
        };
        let title = if has_managed_section
        {
            "Managed ModLoader profile is present but not active"
        }
        else
        {
            "Another managed ModLoader profile is active"
        };
        FindingDraft::new(
            "activation",
            "activation.managed_profile_inactive",
            Severity::Warning,
            title,
        )
        .detail(format!(
            "modloader.ini activates `{active}`, while the manager profile is `{managed}`.{pending}"
        ))
        .evidence(vec![ini_path.display().to_string()])
        .fix(format!("Launch with `-modprof {managed}` or run `prepare-run --activate`."))
        .push(&mut findings);
    }
    // The game runs the manager profile's ModLoader profile (`-modprof`). Read
    // the ini the profile actually launches (the environment's copy when one is
    // active), not the untouched install's.
    let priorities = parse_modloader_priorities_for(
        text,
        if has_managed_section
        {
            managed
        }
        else
        {
            &active
        },
        context.declared,
    );
    let proper = priorities.by_folder.get("proper fixes");
    let rosa = priorities.by_folder.get("rosa project evolved");
    if let (Some(proper), Some(rosa)) = (proper, rosa)
        && proper <= rosa
    {
        FindingDraft::new(
            "compatibility",
            "compatibility.proper_fixes_priority",
            Severity::Error,
            "Proper Fixes priority is not above RoSA",
        )
        .detail(format!(
            "Proper Fixes = {proper}, RoSA Project Evolved = {rosa}; the RoSA-adapted Proper Fixes must load after RoSA."
        ))
        .evidence(vec![ini_path.display().to_string()])
        .fix("Raise the Proper Fixes folder priority above RoSA Project Evolved.")
        .push(&mut findings);
    }
    // A priority entry can outlive a disabled mod's folder; only a deployed
    // folder means ModLoader may actually load Storyline Improvement.
    let storyline_present = fs::read_dir(context.modloader_folder)
        .ok()
        .is_some_and(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("100_storyline_improvement")
            })
        });
    if storyline_present
    {
        FindingDraft::new(
            "modloader",
            "modloader.storyline_present",
            Severity::Info,
            "Storyline Improvement folder is present",
        )
        .detail("Confirm it is intentional for this profile; it is ignored when listed under IgnoreMods.")
        .push(&mut findings);
    }
    return (findings, Some(active));
}
