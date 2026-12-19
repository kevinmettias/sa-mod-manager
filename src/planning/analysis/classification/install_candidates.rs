//! Classifies one package entry into an install candidate, with the script and mod roots it belongs to.
use crate::prelude::TargetStrategy;

use super::{PackageEntry, BTreeMap, InstallCandidate, EntryClassificationState, GameAdapterId, normalize_path, file_name, is_readme_name, classify_component, classify_context, classify_risk, is_documentation_path, is_uninstall_path, detect_option_group, BTreeSet, Component, detect_install_candidate_with_context};

pub(in crate::planning::analysis) const MIN_PATH_PARTS: usize = 2;

pub(in crate::planning::analysis) fn classify_package_entry(
    entry: &PackageEntry,
    roots: &mut BTreeMap<String, InstallCandidate>,
    state: &mut EntryClassificationState,
    adapter: Option<GameAdapterId>,
    package_components: &[crate::capabilities::package_store::PackageComponentRule],
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
    uses_modloader_runtime: bool,
)
{
    let path = normalize_path(&entry.path);
    let lower = path.to_ascii_lowercase();
    let name = file_name(&lower);

    if !entry.is_dir && is_readme_name(name)
    {
        let readme_path = entry.path.clone();
        state.readmes.push(readme_path);
    }

    classify_component(&lower, &mut state.component_paths);
    classify_context(&lower, &mut state.context_hints);
    classify_risk(&lower, &mut state.risks);
    classify_install_candidate(
        CandidateView {
            entry,
            path: &path,
            adapter,
            compatibility,
            uses_modloader_runtime,
        },
        roots,
        state,
        package_components,
    );
}

/// One entry being classified, with the adapter context.
pub(in crate::planning::analysis) struct CandidateView<'a>
{
    pub(in crate::planning::analysis) entry: &'a PackageEntry,
    pub(in crate::planning::analysis) path: &'a str,
    pub(in crate::planning::analysis) adapter: Option<GameAdapterId>,
    pub(in crate::planning::analysis) compatibility: Option<&'a crate::capabilities::package_store::CompatibilitySpec>,
    pub(in crate::planning::analysis) uses_modloader_runtime: bool,
}

pub(in crate::planning::analysis) fn classify_install_candidate(
    candidate: CandidateView<'_>,
    roots: &mut BTreeMap<String, InstallCandidate>,
    state: &mut EntryClassificationState,
    package_components: &[crate::capabilities::package_store::PackageComponentRule],
)
{
    let CandidateView {
        entry,
        path,
        adapter,
        compatibility,
        uses_modloader_runtime,
    } = candidate;
    // Example/template/docs folders carry reference material, not payload; a
    // readme root or detector must not install them.
    if is_documentation_path(path)
    {
        return;
    }
    // Uninstall content restores the game's originals; installing it would undo
    // the mod. It is reported as a removal step, never planned as a root.
    if is_uninstall_path(path)
    {
        return;
    }
    if entry.is_dir
    {
        if let Some(option) = detect_option_group(path)
        {
            state.option_roots.insert(option);
        }
        return;
    }

    let gta_scripts = match compatibility
    {
        Some(compatibility) => compatibility.content.scripts_folder_root,
        None => adapter
            .map(|adapter| adapter.has_scripts_folder())
            .unwrap_or(false),
    };
    // One scripts root, regardless of file type, so the whole folder lands in
    // scripts/ instead of being classified as ModLoader content; under a
    // release wrapper folder too.
    if gta_scripts && let Some(source_root) = scripts_source_root(path)
    {
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::Scripts);
        let mut notes = BTreeSet::new();
        notes.insert("GTA scripts load from the scripts/ folder".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root,
                target_strategy: TargetStrategy::ScriptsFolder.label().to_string(),
                target: TargetStrategy::ScriptsFolder,
                package_component: None,
                file_count: 1,
                total_bytes: entry.size,
                component_paths,
                notes,
                file_paths: vec![path.to_string()],
            },
        );
        return;
    }
    let saints_row = match compatibility
    {
        Some(compatibility) => compatibility.content.mods_folder_mod_root,
        None => adapter
            .map(|adapter| adapter.is_mods_folder_mod_root())
            .unwrap_or(false),
    };
    // SR2's Juiced patch loads each Mods/<mod> as one mod; keep that root so
    // a package's Mods tree is preserved, under a release wrapper folder too.
    if saints_row && let Some(source_root) = mods_source_root(path)
    {
        let mut notes = BTreeSet::new();
        notes.insert("Saints Row mods load from Mods/<mod>".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root,
                target_strategy: TargetStrategy::ModsFolder.label().to_string(),
                target: TargetStrategy::ModsFolder,
                package_component: None,
                file_count: 1,
                total_bytes: entry.size,
                component_paths: BTreeSet::new(),
                notes,
                file_paths: vec![path.to_string()],
            },
        );
        return;
    }

    if let Some(candidate) =
        detect_install_candidate_with_context(path, entry.size, adapter, compatibility, uses_modloader_runtime)
    {
        merge_install_candidate(roots, candidate);
        return;
    }
    let lower_for_components = path.to_ascii_lowercase();
    if let Some(rule) = package_components
        .iter()
        .find(|rule| rule.matches(&lower_for_components))
    {
        let mut notes = BTreeSet::new();
        notes.insert("package-defined content component".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root: path.to_string(),
                target_strategy: TargetStrategy::PackageComponent.label().to_string(),
                target: TargetStrategy::PackageComponent,
                package_component: Some(rule.id.as_str().to_string()),
                file_count: 1,
                total_bytes: entry.size,
                component_paths: BTreeSet::new(),
                notes,
                file_paths: vec![path.to_string()],
            },
        );
    }
}

/// `[<wrapper>/]scripts` for a path inside a GTA IV/V `scripts/` folder, in
/// the package's own spelling, or `None` outside one. Only a top-level
/// `scripts/` was recognised, so a release wrapping the folder fell to the
/// wrapper fallback and installed as `<game>/<wrapper>/`, where no script hook
/// loads it. The root was also always spelled `scripts`, which names no files
/// of a package whose folder is `Scripts/`.
pub(in crate::planning::analysis) fn scripts_source_root(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let scripts = parts.iter().position(|part| part.eq_ignore_ascii_case("scripts"))?;
    return Some(parts.get(..=scripts)?.join("/"));
}

/// `[<wrapper>/]Mods/<mod>` for a path inside a Saints Row `Mods/` tree,
/// preserving case, or `None` outside one. Release archives often wrap their
/// tree in a folder named after the release; only a top-level `Mods/` was
/// recognised, so a wrapped mod was planned as loose files in the game folder
/// (SR3) or not at all (SR2).
pub(in crate::planning::analysis) fn mods_source_root(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let mods = parts.iter().position(|part| part.eq_ignore_ascii_case("mods"))?;
    let end = mods.saturating_add(MIN_PATH_PARTS).min(parts.len());
    return Some(parts.get(..end)?.join("/"));
}

pub(in crate::planning::analysis) fn merge_install_candidate(
    roots: &mut BTreeMap<String, InstallCandidate>,
    candidate: InstallCandidate,
)
{
    // Keyed by source *and* destination: two detectors can classify different
    // files inside one folder toward different places (a CLEO script beside
    // CLEO text, an ASI beside its root-level config). Collapsing those by
    // source alone loses the finer destination and strands files in the wrong
    // root.
    let key = format!("{}\u{1f}{}", candidate.source_root, candidate.target_strategy);
    roots
        .entry(key)
        .and_modify(|existing| {
            existing.file_count = existing.file_count.saturating_add(candidate.file_count);
            existing.total_bytes = existing.total_bytes.saturating_add(candidate.total_bytes);
            let component_paths = candidate.component_paths.clone();
            existing.component_paths.extend(component_paths);
            let notes = candidate.notes.clone();
            existing.notes.extend(notes);
            existing.file_paths.extend(candidate.file_paths.iter().cloned());
        })
        .or_insert(candidate);
}
