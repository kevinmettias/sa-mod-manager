//! Folders under `modloader/` as adoption candidates, matched to manager mods by target or by name.

use super::{Path, BTreeMap, AdoptCandidate, AppError, ErrorContext, fs, collect_files_recursive, CONFIDENCE_MANAGER_TARGET, BTreeSet, CONFIDENCE_NAME_MATCH, safe_name};

pub(super) fn folder_loader_candidates(
    game_root: &Path,
    known_folders: &BTreeMap<String, (String, String)>,
    known_ids: &BTreeMap<String, String>,
    ignored_folders: &[String],
) -> Result<Vec<AdoptCandidate>, AppError>
{
    let Some(layout) = crate::workspace::folder_loader_layout(game_root) else
    {
        return Ok(Vec::new());
    };
    let root = layout.folder;
    let entries = fs::read_dir(&root)
        .with_context(|| format!("read {}", root.display()))?;
    let mut candidates = Vec::new();
    for entry in entries
    {
        let entry = entry?;
        let folder = entry.file_name().to_string_lossy().to_string();
        let ignored = ignored_folders
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&folder));
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !entry.file_type()?.is_dir() || folder.starts_with('.') || ignored
        {
            continue;
        }
        let path = entry.path();
        let files = collect_files_recursive(&path)?;
        let bytes = files
            .iter()
            .filter_map(|file| fs::metadata(file).ok())
            .map(|metadata| metadata.len())
            .sum();
        let (matched_mod, confidence, evidence) = match known_folders.get(&folder.to_ascii_lowercase())
        {
            Some((mod_id, target)) => (
                Some(mod_id.clone()),
                CONFIDENCE_MANAGER_TARGET,
                vec![format!("manager target: {target}")],
            ),
            None => (None, 0.0, vec!["no manager mod target matched".to_string()]),
        };
        candidates.push(AdoptCandidate {
            folder,
            path: path.display().to_string(),
            files: files.len(),
            bytes,
            matched_mod,
            confidence,
            evidence,
        });
    }
    // A name alone is weak evidence. A matched mod is wired to the folder it
    // matched (an identity root), so a name may claim a mod only when no
    // folder is that mod's own target and no other folder's name claims it.
    let claimed: BTreeSet<String> = candidates
        .iter()
        .filter_map(|candidate| candidate.matched_mod.as_ref())
        .map(|mod_id| mod_id.to_ascii_lowercase())
        .collect();
    let named: Vec<Option<String>> = candidates
        .iter()
        .map(|candidate| match candidate.matched_mod
        {
            Some(_) => None,
            None => loose_name_match(&candidate.folder, known_folders, known_ids),
        })
        .collect();
    let mut claims_by_name: BTreeMap<String, usize> = BTreeMap::new();
    for mod_id in named.iter().flatten()
    {
        let claims = claims_by_name.entry(mod_id.to_ascii_lowercase()).or_default();
        *claims = claims.saturating_add(1);
    }
    for (candidate, mod_id) in candidates.iter_mut().zip(named)
    {
        let Some(mod_id) = mod_id else {
            continue;
        };
        let key = mod_id.to_ascii_lowercase();
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if claimed.contains(&key) || claims_by_name.get(&key).copied().unwrap_or(0) > 1
        {
            candidate.evidence = vec![format!(
                "folder name resembles manager mod `{mod_id}`, which another folder already \
                 claims; adopted as its own package"
            )];
            continue;
        }
        candidate.matched_mod = Some(mod_id.clone());
        candidate.confidence = CONFIDENCE_NAME_MATCH;
        candidate.evidence = vec![format!("folder name matched manager mod id: {mod_id}")];
    }
    return Ok(candidates);
}

/// The one manager mod a folder's name points at, if exactly one: an equal
/// normalized name, or a name that extends the other at a separator
/// (`skygfx` and `skygfx_3_0`, never `car` and `cartoon_shader`).
pub(super) fn loose_name_match(
    folder: &str,
    known_folders: &BTreeMap<String, (String, String)>,
    known_ids: &BTreeMap<String, String>,
) -> Option<String>
{
    let normalized = safe_name(folder);
    let by_folder: BTreeSet<&String> = known_folders
        .iter()
        .filter(|(known, (mod_id, _))| {
            safe_name(known) == normalized || safe_name(mod_id) == normalized
        })
        .map(|(_, (mod_id, _))| mod_id)
        .collect();
    if !by_folder.is_empty()
    {
        return single_choice(by_folder.into_iter().cloned().collect());
    }
    if let Some(mod_id) = known_ids.get(&normalized)
    {
        return Some(mod_id.clone());
    }
    return single_choice(
        known_ids
            .iter()
            .filter(|(known_id, _)| {
                has_extended_name(known_id, &normalized) || has_extended_name(&normalized, known_id)
            })
            .map(|(_, mod_id)| mod_id.clone())
            .collect(),
    );
}

pub(super) fn single_choice(mut matches: Vec<String>) -> Option<String>
{
    if matches.len() != 1
    {
        return None;
    }
    return matches.pop();
}

/// Whether `name` is `prefix` followed by a separator and more.
pub(super) fn has_extended_name(name: &str, prefix: &str) -> bool
{
    return name
        .strip_prefix(prefix)
        .is_some_and(|rest| rest.len() > 1 && rest.starts_with(['_', '-', '.']));
}
