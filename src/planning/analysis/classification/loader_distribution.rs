//! Recognizes a package that ships the Mod Loader runtime itself: a runtime distribution, not a mod.
use crate::prelude::TargetStrategy;

use super::{BTreeMap, InstallCandidate, PackageEntry, GameAdapterId, normalize_path, merge_install_candidate, BTreeSet, Component};

/// A package that ships the Mod Loader runtime itself (`modloader.asi` beside
/// `modloader/.data`) is a runtime distribution, not a mod: the tree holds the
/// loader's own plugins and config templates, read from the game's `modloader/`
/// folder. A package sandbox would put them where the loader never looks.
pub(in crate::planning::analysis) fn mark_loader_distribution(
    roots: &mut BTreeMap<String, InstallCandidate>,
    entries: &[PackageEntry],
    adapter: Option<GameAdapterId>,
)
{
    let is_loader_file = |entry: &PackageEntry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return !entry.is_dir && path.starts_with("modloader/");
    };
    let has_asi = entries.iter().any(|entry| {
        return !entry.is_dir && normalize_path(&entry.path).eq_ignore_ascii_case("modloader.asi");
    });
    // A pack that bundles the loader beside its own `modloader/<mod>` content
    // still sandboxes that content; only a pure runtime tree is global. A file
    // loose in `modloader/` (its `modloader.ini`, a log) is the loader's own:
    // ModLoader loads mods only from folders there.
    let runtime_only = entries.iter().all(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        let Some(rest) = path.strip_prefix("modloader/") else {
            return true;
        };
        return match rest.split_once('/')
        {
            Some((child, _)) => matches!(child, ".data" | ".profiles"),
            None => !entry.is_dir || matches!(rest, ".data" | ".profiles"),
        };
    });
    let is_distribution = adapter == Some(GameAdapterId::GtaSa) && has_asi && runtime_only;
    if !is_distribution
    {
        return;
    }
    roots.retain(|_, candidate| {
        let source = normalize_path(&candidate.source_root).to_ascii_lowercase();
        return source != "modloader" && !source.starts_with("modloader/");
    });
    let files: Vec<&PackageEntry> = entries.iter().filter(|entry| is_loader_file(entry)).collect();
    merge_install_candidate(
        roots,
        InstallCandidate {
            source_root: "modloader".to_string(),
            target_strategy: TargetStrategy::LoaderRoot.label().to_string(),
            target: TargetStrategy::LoaderRoot,
            package_component: None,
            file_count: files.len(),
            total_bytes: files.iter().map(|entry| entry.size).sum(),
            component_paths: BTreeSet::from([Component::ModLoader]),
            notes: BTreeSet::from([
                "Mod Loader's own global tree; the loader reads it from `modloader/`".to_string(),
            ]),
            file_paths: files.iter().map(|entry| normalize_path(&entry.path)).collect(),
        },
    );
}
