//! Recognizes a package that ships the Mod Loader runtime itself: a runtime distribution, not a mod.
use crate::prelude::{CandidateRootKey, TargetStrategy};

use super::{BTreeMap, InstallCandidate, PackageEntry, normalize_path, merge_install_candidate, BTreeSet, Component};
use crate::workspace::ModloaderLayout;

/// A package that ships the Mod Loader runtime itself (`modloader.asi` beside
/// the loader's reserved folders) is a runtime distribution, not a mod: the
/// tree holds the loader's own plugins and config templates, read from the
/// game's package-declared runtime folder. A package sandbox would put them
/// where the loader never looks.
pub(in crate::planning::analysis) fn mark_loader_distribution(
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
    entries: &[PackageEntry],
    layout: Option<&ModloaderLayout>,
)
{
    let Some(layout) = layout else
    {
        return;
    };
    let folder = normalize_path(&layout.folder_relative).trim_matches('/').to_ascii_lowercase();
    if folder.is_empty()
    {
        return;
    }
    let prefix = format!("{folder}/");
    let is_loader_file = |entry: &PackageEntry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return !entry.is_dir && path.starts_with(prefix.as_str());
    };
    let has_asi = entries.iter().any(|entry| {
        if entry.is_dir
        {
            return false;
        }
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        let name = path.rsplit('/').next().unwrap_or_default();
        return layout
            .asi_names
            .iter()
            .any(|asi| asi.eq_ignore_ascii_case(name));
    });
    // A pack that bundles the loader beside its own mod content still sandboxes
    // that content; only a pure runtime tree is global. Reserved entries
    // (dot-folders and runtime infrastructure files) belong to the loader.
    let runtime_only = entries.iter().all(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        let Some(rest) = path.strip_prefix(prefix.as_str()) else
        {
            return true;
        };
        if rest.starts_with('.')
        {
            return true;
        }
        if !rest.contains('/')
        {
            return !entry.is_dir && layout.infrastructure_files.contains(&rest.to_string());
        }
        return false;
    });
    if !has_asi || !runtime_only
    {
        return;
    }
    roots.retain(|_, candidate| {
        let source = normalize_path(&candidate.source_root).to_ascii_lowercase();
        return source != folder && !source.starts_with(prefix.as_str());
    });
    let files: Vec<&PackageEntry> = entries.iter().filter(|entry| is_loader_file(entry)).collect();
    let loader_label = crate::model::ContentCategory::viewer_label(
        crate::model::ContentViewerKind::LoaderFolders,
        "Loader",
    );
    let note = format!(
        "{loader_label}'s own global tree; the loader reads it from `{}`",
        layout.folder_relative
    );
    let mut component_paths = BTreeSet::new();
    if let Some(component) = crate::parsing::component_for_role("loader")
    {
        component_paths.insert(component);
    }
    merge_install_candidate(
        roots,
        InstallCandidate {
            source_root: normalize_path(&layout.folder_relative),
            target_strategy: TargetStrategy::LOADER_ROOT.label().to_string(),
            target: TargetStrategy::LOADER_ROOT,
            package_component: None,
            file_count: files.len(),
            total_bytes: files.iter().map(|entry| entry.size).sum(),
            component_paths,
            notes: BTreeSet::from([note]),
            file_paths: files.iter().map(|entry| normalize_path(&entry.path)).collect(),
        },
    );
}
