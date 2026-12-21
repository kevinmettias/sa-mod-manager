//! Splits a translation container into one choice per language folder.

use super::{PackageEntry, BTreeMap, InstallCandidate, EntryClassificationState, normalize_path, is_translation_folder_name, BTreeSet, is_path_under_source};
use crate::prelude::CandidateRootKey;

pub(in crate::planning::analysis) const MATCH_MIN_CHILDREN: usize = 2;

/// A translation container's immediate language folders are the choices. One
/// candidate for the whole container would copy
/// `cleo_text/<language>/file`, but CLEO reads text files flat, so split the
/// container into one candidate per language; each is an option and copies
/// its own files directly into the target.
pub(in crate::planning::analysis) fn split_translation_container_candidates(
    entries: &[PackageEntry],
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
    state: &mut EntryClassificationState,
)
{
    let container_keys: Vec<CandidateRootKey> = roots
        .iter()
        .filter(|(_, candidate)| {
            normalize_path(&candidate.source_root)
                .rsplit('/')
                .next()
                .is_some_and(is_translation_folder_name)
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in container_keys
    {
        let Some(candidate) = roots.remove(&key) else {
            continue;
        };
        let container = normalize_path(&candidate.source_root);
        let children = translation_language_folders(entries, &container);
        if children.len() < MATCH_MIN_CHILDREN
        {
            roots.insert(key, candidate);
            continue;
        }
        // The language folders are the choices; the container itself no
        // longer names a source, so it does not belong in the option list.
        state
            .option_roots
            .retain(|option| !option.eq_ignore_ascii_case(&container));
        for child in children
        {
            let files = candidate
                .file_paths
                .iter()
                .filter(|path| is_path_under_source(&normalize_path(path), &child))
                .cloned()
                .collect::<Vec<_>>();
            if files.is_empty()
            {
                continue;
            }
            let (file_count, total_bytes) = entries
                .iter()
                .filter(|entry| !entry.is_dir)
                .filter(|entry| is_path_under_source(&normalize_path(&entry.path), &child))
                .fold((0usize, 0u64), |(count, bytes), entry| {
                    (count.saturating_add(1), bytes.saturating_add(entry.size))
                });
            let mut notes = candidate.notes.clone();
            notes.insert(format!("language folder of {container}"));
            roots.insert(
                CandidateRootKey::for_source(
                    child.clone(),
                    candidate.target.clone(),
                    candidate.package_component.clone(),
                ),
                InstallCandidate {
                    source_root: child.clone(),
                    target_strategy: candidate.target_strategy.clone(),
                    target: candidate.target.clone(),
                    package_component: candidate.package_component.clone(),
                    file_count,
                    total_bytes,
                    component_paths: candidate.component_paths.clone(),
                    notes,
                    file_paths: files,
                },
            );
            state.option_roots.insert(child);
        }
    }
}

/// The immediate child folders of a translation container that hold files.
pub(in crate::planning::analysis) fn translation_language_folders(entries: &[PackageEntry], container: &str) -> BTreeSet<String>
{
    let container_parts: Vec<&str> = container.split('/').filter(|part| !part.is_empty()).collect();
    let mut folders = BTreeSet::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let Some(folder_parts) = parts.get(..=container_parts.len()) else {
            continue;
        };
        let shares_container = folder_parts
            .iter()
            .zip(&container_parts)
            .all(|(part, container)| part.eq_ignore_ascii_case(container));
        if !shares_container
        {
            continue;
        }
        folders.insert(folder_parts.join("/"));
    }
    return folders;
}
