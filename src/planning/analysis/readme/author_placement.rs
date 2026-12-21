//! Readme placements that outrank the detector: a folder the author puts in the game folder, or names as the one source.
use crate::prelude::TargetStrategy;

use super::{PackageReport, BTreeSet, ReadmeAction, normalize_path, BTreeMap, InstallCandidate, Component, is_path_under_source, has_alternative_list_instruction, ReadmeInstruction, path_component_words, quoted_spans_in_text};

/// A high-confidence readme sentence that places a named package folder in the
/// game folder outranks the detector's loader mirror for that same folder: the
/// author has said where the folder goes. Only the mirror is replaced — a
/// component split that routes files somewhere specific keeps its routing, and
/// a sentence below the auto threshold changes nothing.
pub(in crate::planning::analysis) fn apply_readme_placement_instructions(report: &mut PackageReport)
{
    let auto_confidence = crate::settings::readme_auto_confidence();
    let placements: BTreeSet<String> = report
        .readme_instructions
        .iter()
        .filter(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .filter(|instruction| instruction.confidence >= auto_confidence)
        .filter(|instruction| instruction.target.as_deref() == Some("."))
        .filter_map(|instruction| instruction.source.as_deref())
        .map(|source| normalize_path(source).to_ascii_lowercase())
        .collect();
    if placements.is_empty()
    {
        return;
    }
    // Only a folder the detector mirrored into the loader needs correcting; a
    // folder already placed elsewhere agrees with the author.
    let mirrored_sources: BTreeSet<String> = report
        .install_candidates
        .iter()
        .filter(|candidate| crate::parsing::target_routes_through_loader(&candidate.target))
        .map(|candidate| normalize_path(&candidate.source_root).to_ascii_lowercase())
        .filter(|source| placements.contains(source))
        .collect();
    if mirrored_sources.is_empty()
    {
        return;
    }
    // The sentence places the whole folder, so its split candidates (one for
    // the ASI, one for a config, ...) collapse into one folder root. Otherwise
    // the split copies only the recognised files and leaves the rest behind.
    let mut merged: BTreeMap<String, InstallCandidate> = BTreeMap::new();
    let mut kept = Vec::new();
    for candidate in std::mem::take(&mut report.install_candidates)
    {
        let source = normalize_path(&candidate.source_root).to_ascii_lowercase();
        if !mirrored_sources.contains(&source)
        {
            kept.push(candidate);
            continue;
        }
        let entry = merged.entry(source).or_insert_with(|| InstallCandidate {
            source_root: candidate.source_root.clone(),
            target_strategy: String::new(),
            // Overwritten below once the package's readme placement is known.
            target: TargetStrategy::OTHER,
            package_component: None,
            file_count: 0,
            total_bytes: 0,
            component_paths: BTreeSet::new(),
            notes: BTreeSet::new(),
            file_paths: Vec::new(),
        });
        entry.component_paths.extend(candidate.component_paths);
        entry.notes.extend(candidate.notes);
        entry.file_paths.extend(candidate.file_paths);
    }
    let mut placed = Vec::new();
    for (_, mut candidate) in merged
    {
        candidate.target = TargetStrategy::README_PLACEMENT;
        candidate.target_strategy = candidate.target.label().to_string();
        if let Some(loader_content) = crate::parsing::component_for_role("loader-content")
        {
            candidate.component_paths.remove(&loader_content);
        }
        let source_path = normalize_path(&candidate.source_root);
        candidate.file_paths = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| normalize_path(&entry.path))
            .filter(|path| {
                is_path_under_source(path, &source_path) && !is_runtime_payload_path(path)
            })
            .collect();
        candidate.file_count = candidate.file_paths.len();
        candidate.total_bytes = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .filter(|entry| !is_runtime_payload_path(&normalize_path(&entry.path)))
            .filter(|entry| is_path_under_source(&normalize_path(&entry.path), &source_path))
            .map(|entry| entry.size)
            .sum();
        placed.push(candidate.source_root.clone());
        kept.push(candidate);
    }
    report.install_candidates = kept;
    placed.sort();
    report.context_hints.insert(format!(
        "readme places {} in the game folder; the loader mirror was dropped",
        placed.join(", ")
    ));
}

/// Target strategy for a folder the author places in the game folder: a direct
/// managed copy at the game root, not the bootstrap kind a literal "game root"
/// would select.
pub(in crate::planning::analysis) const README_PLACEMENT_TARGET_STRATEGY: &str = "game directory (readme placement)";

/// Loader proxies and game executables are runtime content a run never copies;
/// keeping them out of the merged candidate's file list also keeps the folder
/// root out of the bootstrap kind.
pub(in crate::planning::analysis) fn is_runtime_payload_path(path: &str) -> bool
{
    let Some(name) = path.rsplit('/').next() else {
        return false;
    };
    return crate::constants::is_runtime_layer_name(name);
}

/// When a package's readme names exactly one source folder with high
/// confidence, that folder is the author's install even if the shared-payload
/// heuristic grouped it with a sibling as an alternative (a base pack beside a
/// one-model alternate). A package whose readme names several sources may
/// genuinely describe choices, so its option groups are left alone.
pub(in crate::planning::analysis) fn apply_readme_author_sources(report: &mut PackageReport)
{
    let auto_confidence = crate::settings::readme_auto_confidence();
    let sources: BTreeSet<String> = report
        .readme_instructions
        .iter()
        .filter(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .filter(|instruction| instruction.confidence >= auto_confidence)
        .filter(|instruction| has_quoted_source_name(instruction))
        .filter(|instruction| !has_alternative_list_instruction(&instruction.text))
        .filter(|instruction| !has_optional_content_mention(&instruction.text))
        .filter_map(|instruction| instruction.source.as_deref())
        .map(|source| normalize_path(source).to_ascii_lowercase())
        .collect();
    if sources.is_empty()
    {
        return;
    }
    // The author's named folder is the install; option groups that are the
    // folder itself or live inside it are alternatives of its contents, not of
    // the folder as a whole.
    report.option_groups.retain(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        return !sources.iter().any(|source| {
            return option == *source || option.starts_with(&(source.clone() + "/"));
        });
    });
}

/// A sentence offering optional content ("optional urbanizations", Portuguese
/// "opcionais", an "extras" folder) is a choice, not the package install; its
/// quoted source must not be taken out of the option list.
pub(in crate::planning::analysis) fn has_optional_content_mention(text: &str) -> bool
{
    let lowered = format!(" {} ", text.to_ascii_lowercase());
    return [" optional", " opcional", " opcionais", " extras", " extra ", " bonus", " bônus", " choose", " escolha", " elige", " select one"]
        .iter()
        .any(|word| lowered.contains(word));
}

/// Whether the sentence explicitly quotes the folder it names. Prose that
/// describes choices ("options (Waxed or Pubic Hair)") can also resolve to one
/// source at high confidence; only an explicit, quoted folder instruction is
/// strong enough to override the alternative grouping.
pub(in crate::planning::analysis) fn has_quoted_source_name(instruction: &ReadmeInstruction) -> bool
{
    let Some(source) = instruction.source.as_deref() else {
        return false;
    };
    // A quoted name is the source's last component; a quoted path
    // ("Speedo/Extras") its last components.
    let wanted = path_component_words(source);
    return quoted_spans_in_text(&instruction.text).iter().any(|quoted| {
        let named = path_component_words(quoted);
        return !named.is_empty() && wanted.ends_with(&named);
    });
}
