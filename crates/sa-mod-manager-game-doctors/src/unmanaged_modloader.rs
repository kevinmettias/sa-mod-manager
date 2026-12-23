//! Folders under `modloader` in the game that no manager mod or permanent
//! install accounts for.

use crate::finding::{Finding, FindingDraft, Severity};
use std::collections::BTreeSet;
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::Path;

/// How many unmanaged folder names one finding lists as evidence.
const EVIDENCE_LIMIT_LONG: usize = 10;

/// One imported mod's install targets after active-profile overrides.
pub struct ModTargetInput
{
    pub id: String,
    pub name: Option<String>,
    pub targets: Vec<String>,
}

/// Package- and state-resolved inputs for unmanaged ModLoader folder findings.
pub struct UnmanagedModloaderContext<'a>
{
    pub modloader_folder: &'a Path,
    pub mods: &'a [ModTargetInput],
    /// Folders a permanent install still in place wrote, lowercased.
    pub installed_folders: &'a [String],
    pub active_profile: &'a str,
}

pub fn collect_unmanaged_modloader_findings(
    context: &UnmanagedModloaderContext<'_>,
) -> Vec<Finding>
{
    let mut findings = Vec::new();
    let modloader = context.modloader_folder;
    let Ok(entries) = fs::read_dir(modloader) else
    {
        return findings;
    };
    let mut owned: BTreeSet<String> = BTreeSet::new();
    let mut imported: Vec<(String, String, Vec<String>)> = Vec::new();
    for input in context.mods
    {
        let mut targets = Vec::new();
        for target in &input.targets
        {
            targets.push(target.clone());
            record_modloader_target(target, &mut owned);
        }
        let haystack = normalize_match_text(&format!(
            "{} {}",
            input.id,
            input.name.as_deref().unwrap_or("")
        ));
        imported.push((input.id.clone(), haystack, targets));
    }
    for folder in context.installed_folders
    {
        owned.insert(folder.to_ascii_lowercase());
    }
    let mut unmanaged = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('_')
        {
            continue;
        }
        if !owned.contains(&name.to_ascii_lowercase())
        {
            unmanaged.push(name);
        }
    }
    if unmanaged.is_empty()
    {
        return findings;
    }
    unmanaged.sort();
    let mut unmatched = Vec::new();
    for name in unmanaged
    {
        let key = normalize_match_text(&name);
        let matched = imported.iter().find(|(id, haystack, _)| {
            normalize_match_text(id) == key || haystack.contains(&key)
        });
        let Some((id, _, targets)) = matched else
        {
            unmatched.push(name);
            continue;
        };
        let target_list = if targets.is_empty()
        {
            "(none)".to_string()
        }
        else
        {
            targets.join(", ")
        };
        FindingDraft::new(
            "modloader",
            "modloader.unmanaged_matched_folder",
            Severity::Info,
            &format!("ModLoader folder `{name}` is not managed but matches imported mod `{id}`"),
        )
        .detail(format!(
            "That mod's install roots target {target_list}; `adopt --merge --apply --profile <active>` adds a per-profile identity root so this live folder is represented."
        ))
        .evidence(vec![name])
        .fix("Run `adopt --merge --apply --profile <active>` to model this live folder as a profile identity root.")
        .push(&mut findings);
    }
    if unmatched.is_empty()
    {
        return findings;
    }
    FindingDraft::new(
        "modloader",
        "modloader.unmanaged_folders",
        Severity::Info,
        &format!("{} ModLoader folder(s) are not managed", unmatched.len()),
    )
    .detail("They load normally but the manager cannot disable or reorder them.")
    .evidence(unmatched.iter().take(EVIDENCE_LIMIT_LONG).cloned().collect())
    .fix(format!(
        "Run `adopt --merge --apply --profile {}` to model them in this profile without copying files.",
        context.active_profile
    ))
    .push(&mut findings);
    return findings;
}

/// Record a mod's ModLoader target and the folder it owns.
fn record_modloader_target(target: &str, owned: &mut BTreeSet<String>)
{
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

fn normalize_match_text(value: &str) -> String
{
    let mapped: String = value
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if character == '_' || character == '-' || character == '.'
            {
                ' '
            }
            else
            {
                character
            }
        })
        .collect();
    return mapped.split_whitespace().collect::<Vec<_>>().join(" ");
}
