//! Readme evidence for manual payload steps, and choice groups among sibling installer payloads.

use super::{PackageReport, BTreeMap, has_choice_marker_mention, ReadmeDocument};

pub(in crate::planning::analysis) const MATCH_MIN_MEMBERS: usize = 2;

pub(in crate::planning::analysis) const MATCH_MIN_PATH_PARTS: usize = 2;

pub(in crate::planning::analysis) const MATCH_MIN_EVIDENCE_CHARS: usize = 5;

/// A readme often describes what each shipped file is (`RSE5.3_StandardFull.oiv
/// => Full Mod`, `Fivem Files Folder => server files`). That prose was only
/// used for install instructions, so a manual step lost the author's own
/// description. Attach the first readme line naming the payload's file (or its
/// parent folder) as evidence.
pub(in crate::planning::analysis) fn attach_readme_payload_evidence(report: &mut PackageReport)
{
    for payload in &mut report.manual_payloads
    {
        // A step built from a readme statement already carries that line, which
        // is more specific than a later name match.
        if payload.readme_evidence.is_some()
        {
            continue;
        }
        let keys = payload_evidence_keys(&payload.path);
        payload.readme_evidence = find_readme_line(&report.readme_documents, &keys);
    }
}

/// Sibling installer payloads that are alternatives — one `.oiv` per version
/// (`Realism Version` / `Variety Version`), `StandardFull` / `Only Sound` —
/// share a choice group, so the step list shows one decision instead of two
/// files that look jointly required. Sequential installers (`PART ONE` /
/// `PART TWO`) are cumulative and never grouped.
pub(in crate::planning::analysis) fn mark_manual_payload_choice_groups(report: &mut PackageReport)
{
    let mut groups: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
    for (index, payload) in report.manual_payloads.iter().enumerate()
    {
        let lower = payload.path.to_ascii_lowercase();
        let Some((_, extension)) = lower.rsplit_once('.') else {
            continue;
        };
        let name = lower.rsplit('/').next().unwrap_or(&lower);
        if is_sequential_installer_name(name)
        {
            continue;
        }
        if !has_choice_marker_mention(name, "")
        {
            continue;
        }
        let parent = lower
            .rsplit_once('/')
            .map(|(parent, _)| parent)
            .unwrap_or("");
        groups
            .entry((parent.to_string(), extension.to_string(), payload.tool.clone()))
            .or_default()
            .push(index);
    }
    for ((parent, extension, _), members) in groups
    {
        if members.len() < MATCH_MIN_MEMBERS
        {
            continue;
        }
        let count = members.len();
        let label = if parent.is_empty()
        {
            "installer choice".to_string()
        }
        else
        {
            parent.clone()
        };
        for index in members
        {
            let Some(payload) = report.manual_payloads.get_mut(index) else {
                continue;
            };
            payload.choice_group = Some(label.clone());
        }
        let location = if parent.is_empty() {
            "at the package root".to_string()
        } else {
            format!("under `{parent}`")
        };
        report.context_hints.insert(format!(
            "{count} alternative `.{extension}` packages {location} — apply one"
        ));
    }
}

/// Installer parts that belong together: `PART ONE`/`PART TWO`, disks and
/// volumes are cumulative, not alternatives.
pub(in crate::planning::analysis) fn is_sequential_installer_name(name: &str) -> bool
{
    return name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| matches!(token, "part" | "disk" | "disc" | "volume"));
}

pub(in crate::planning::analysis) fn payload_evidence_keys(path: &str) -> Vec<String>
{
    let lower = path.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    let mut keys = Vec::new();
    let Some(name) = parts.last() else {
        return keys;
    };
    // An extensionless name (`WEAPONS`, `EXPLOSIONS`) is an ordinary word and
    // matches prose; only names with an extension are strong evidence keys.
    if name.contains('.')
    {
        keys.push((*name).to_string());
    }
    let parent_index = parts.len().checked_sub(MATCH_MIN_PATH_PARTS);
    if let Some(&parent) = parent_index.and_then(|index| parts.get(index))
    {
        // Generic folder names would match almost any readme sentence. Only a
        // distinctive (multi-word or separated) parent is evidence: `textures`
        // appears in ordinary prose ("HD blood textures"), `Fivem Files` does
        // not.
        let generic = [
            "files", "file", "data", "folder", "mods", "add-on", "addon", "replace",
        ];
        let is_distinctive = parent.contains(' ') || parent.contains('-') || parent.contains('_');
        let is_evidence_folder = parent.len() >= MATCH_MIN_EVIDENCE_CHARS && is_distinctive && !generic.contains(&parent);
        if is_evidence_folder
        {
            keys.push(parent.to_string());
        }
    }
    return keys;
}

pub(in crate::planning::analysis) fn find_readme_line(documents: &[ReadmeDocument], keys: &[String]) -> Option<String>
{
    for document in documents
    {
        let found = document.text.lines().enumerate().find_map(|(index, raw)| {
            let line = raw.trim();
            if line.is_empty()
            {
                return None;
            }
            let lower = line.to_ascii_lowercase();
            if !keys.iter().any(|key| lower.contains(key))
            {
                return None;
            }
            return Some(format!("{} line {}: {line}", document.path, index.saturating_add(1)));
        });
        if found.is_some()
        {
            return found;
        }
    }
    return None;
}
