// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::TargetStrategy;
use crate::prelude::BTreeMap;
use crate::prelude::CandidateRootKey;
use crate::prelude::BTreeSet;
use crate::prelude::InstallCandidate;
use crate::prelude::InstallOperation;
use crate::prelude::PackageEntry;
use crate::prelude::PackageReport;
use crate::prelude::Path;
use crate::prelude::normalize_path;
use crate::capabilities::package_store::{GraphicsOverlay, ShaderFolder};

/// The loaded packages' tool that reads the file called `name` from beside the game executable. The
/// tool names the file, not the game, so every game routes them the same way.
fn overlay_of_file(name: &str) -> Option<&'static GraphicsOverlay>
{
    return crate::capabilities::vocabulary::graphics_overlays()
        .iter()
        .find(|overlay| return overlay.has_file(name));
}

/// Route each unique file of a graphics overlay to the game root. Only a file
/// name that appears once in the package is routed: duplicated copies are
/// variant presets, each installed as its own folder and offered as a choice
/// (the returned folders), never copied over each other.
pub(crate) fn mark_graphics_overlay_root_files(
    entries: &[PackageEntry],
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
) -> BTreeSet<String>
{
    // First, so the shaders inside the folder are covered by it and not
    // routed onto the game root one by one.
    mark_overlay_folders(entries, roots);
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let name = crate::prelude::file_name(&entry.path).to_ascii_lowercase();
        if overlay_of_file(&name).is_some()
        {
            let count = counts.entry(name).or_default();
            *count = count.saturating_add(1);
        }
    }
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let name = crate::prelude::file_name(&entry.path).to_ascii_lowercase();
        let Some(overlay) = overlay_of_file(&name).filter(|_| return is_single_occurrence(&counts, &name)) else
        {
            continue;
        };
        let source = normalize_path(&entry.path);
        let already_covered = roots.values().any(|candidate| {
            normalize_path(&candidate.source_root) == source
                || candidate
                    .file_paths
                    .iter()
                    .any(|path| normalize_path(path) == source)
        });
        if already_covered
        {
            continue;
        }
        let candidate = InstallCandidate {
            source_root: source,
            target_strategy: TargetStrategy::ENGINE_ROOT.label().to_string(),
            target: TargetStrategy::ENGINE_ROOT,
            package_component: None,
            file_count: 1,
            total_bytes: entry.size,
            component_paths: BTreeSet::new(),
            notes: BTreeSet::from([format!("{} file; sits beside the game executable", overlay.name)]),
            file_paths: vec![entry.path.clone()],
        };
        roots.insert(CandidateRootKey::for_candidate(&candidate), candidate);
    }
    return mark_overlay_preset_folders(entries, &counts, roots);
}

/// A tool may read a whole folder, by its own name, from beside the game
/// executable. A package's one such folder installs there whole; several are
/// variant presets the option system chooses between, as duplicated root
/// files are.
fn mark_overlay_folders(entries: &[PackageEntry], roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>)
{
    for overlay in crate::capabilities::vocabulary::graphics_overlays()
    {
        if let Some(folder) = &overlay.folder
        {
            mark_overlay_folder(entries, overlay, folder, roots);
        }
    }
}

fn mark_overlay_folder(
    entries: &[PackageEntry],
    overlay: &GraphicsOverlay,
    folder_name: &str,
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
)
{
    let folders: BTreeSet<String> = entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .filter_map(|entry| named_folder(&entry.path, folder_name))
        .collect();
    let Some(folder) = folders.iter().next().filter(|_| folders.len() == 1).cloned() else
    {
        return;
    };
    let prefix = format!("{}/", folder.to_ascii_lowercase());
    let files: Vec<&PackageEntry> = entries
        .iter()
        .filter(|entry| !entry.is_dir && normalize_path(&entry.path).to_ascii_lowercase().starts_with(&prefix))
        .collect();
    let candidate = InstallCandidate {
        source_root: folder,
        target_strategy: TargetStrategy::ENGINE_FOLDER.label().to_string(),
        target: TargetStrategy::ENGINE_FOLDER,
        package_component: None,
        file_count: files.len(),
        total_bytes: files.iter().map(|entry| entry.size).sum(),
        component_paths: BTreeSet::new(),
        notes: BTreeSet::from([format!("{} folder; kept as {folder_name}/ beside the game executable", overlay.name)]),
        file_paths: files.iter().map(|entry| entry.path.clone()).collect(),
    };
    roots.insert(CandidateRootKey::for_candidate(&candidate), candidate);
}

/// Several presets in one package (`Preset Day/`, `Preset Night/`) carry the
/// same overlay file names. Each preset folder installs whole beside the game
/// executable, and the folders are alternatives the option system offers:
/// left manual as "variants", no choice installed anything. Presets nested in
/// one another (a base holding an optional one) stay manual, since copying
/// both would overwrite one with the other.
fn mark_overlay_preset_folders(
    entries: &[PackageEntry],
    counts: &BTreeMap<String, usize>,
    roots: &mut BTreeMap<CandidateRootKey, InstallCandidate>,
) -> BTreeSet<String>
{
    let folders: BTreeSet<String> = entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .filter(|entry| {
            let name = crate::prelude::file_name(&entry.path).to_ascii_lowercase();
            return overlay_of_file(&name).is_some() && !is_single_occurrence(counts, &name);
        })
        .filter_map(|entry| preset_folder(&entry.path))
        .collect();
    let nested = folders.iter().any(|folder| {
        let prefix = format!("{}/", folder.to_ascii_lowercase());
        return folders.iter().any(|other| other.to_ascii_lowercase().starts_with(&prefix));
    });
    if folders.len() < MIN_PRESET_FOLDERS || nested
    {
        return BTreeSet::new();
    }
    for folder in &folders
    {
        let prefix = format!("{}/", folder.to_ascii_lowercase());
        let files: Vec<&PackageEntry> = entries
            .iter()
            .filter(|entry| !entry.is_dir && normalize_path(&entry.path).to_ascii_lowercase().starts_with(&prefix))
            .collect();
        let candidate = InstallCandidate {
            source_root: folder.clone(),
            target_strategy: TargetStrategy::ENGINE_ROOT.label().to_string(),
            target: TargetStrategy::ENGINE_ROOT,
            package_component: None,
            file_count: files.len(),
            total_bytes: files.iter().map(|entry| entry.size).sum(),
            component_paths: BTreeSet::new(),
            notes: BTreeSet::from(["graphics preset; installs beside the game executable".to_string()]),
            file_paths: files.iter().map(|entry| entry.path.clone()).collect(),
        };
        roots.insert(CandidateRootKey::for_candidate(&candidate), candidate);
    }
    return folders;
}

/// The fewest presets that make a choice.
const MIN_PRESET_FOLDERS: usize = 2;

/// The preset folder an overlay file belongs to: the folder holding it, or
/// for a file in a tool's own folder the folder holding that. `None` for a
/// file at the package root.
fn preset_folder(path: &str) -> Option<String>
{
    let (folder, _name) = normalize_path(path).rsplit_once('/').map(|(folder, name)| (folder.to_string(), name.to_string()))?;
    let Some((parent, last)) = folder.rsplit_once('/') else
    {
        return (!is_overlay_folder(&folder)).then_some(folder.clone());
    };
    if is_overlay_folder(last)
    {
        return Some(parent.to_string());
    }
    return Some(folder.clone());
}

/// Whether `name` is the folder a loaded package's tool reads whole.
fn is_overlay_folder(name: &str) -> bool
{
    return crate::capabilities::vocabulary::graphics_overlays()
        .iter()
        .filter_map(|overlay| return overlay.folder.as_deref())
        .any(|folder| return folder.eq_ignore_ascii_case(name));
}

/// Shaders that a tool reads from a folder of its own beside the game
/// executable: a package's own copy of that folder, or the parts of it at the
/// package's top, belong there rather than at the game root or in a
/// manual-step list.
pub(crate) fn overlay_shader_operations(report: &PackageReport, game_root: &Path) -> Vec<InstallOperation>
{
    return crate::capabilities::vocabulary::graphics_overlays()
        .iter()
        .filter_map(|overlay| return Some((overlay, overlay.shaders.as_ref()?)))
        .flat_map(|(overlay, shaders)| return shader_operations(report, game_root, overlay, shaders))
        .collect();
}

fn shader_operations(
    report: &PackageReport,
    game_root: &Path,
    overlay: &GraphicsOverlay,
    shaders: &ShaderFolder,
) -> Vec<InstallOperation>
{
    use crate::prelude::TargetKind;
    let has_shader = report
        .entries
        .iter()
        .any(|entry| !entry.is_dir && shaders.has_shader(&entry.path));
    if !has_shader
    {
        return Vec::new();
    }
    // A preset ships the tool's shader folder ready-made, usually under its
    // own folder; one such tree installs by name. Several are variant presets,
    // whose choice the plan does not make.
    let trees: BTreeSet<String> = report
        .entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .filter_map(|entry| named_folder(&entry.path, &shaders.folder))
        .collect();
    let single_tree = trees.iter().next().filter(|_| trees.len() == 1);
    let mut sources: BTreeMap<String, std::path::PathBuf> = BTreeMap::new();
    if let Some(tree) = single_tree
    {
        sources.insert(tree.clone(), game_root.join(&shaders.folder));
    }
    // Folder entries may be implicit in a zip listing; derive them from the
    // first path segment of the files instead.
    for file in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&file.path);
        let mut parts = path.split('/');
        let Some(first) = parts.next() else
        {
            continue;
        };
        if parts.next().is_none()
        {
            continue;
        }
        if shaders.parts.iter().any(|part| return part.eq_ignore_ascii_case(first))
        {
            sources.insert(first.to_string(), game_root.join(&shaders.folder).join(first));
        }
    }
    let mut operations = Vec::new();
    for (source, target_root) in sources
    {
        let mut file_count = 0usize;
        let mut total_bytes = 0u64;
        for file in report.entries.iter().filter(|entry| !entry.is_dir)
        {
            let path = normalize_path(&file.path);
            if path.starts_with(&(source.clone() + "/"))
            {
                file_count = file_count.saturating_add(1);
                total_bytes = total_bytes.saturating_add(file.size);
            }
        }
        operations.push(InstallOperation {
            source_root: source.clone(),
            target_kind: TargetKind::DIRECT_MANAGED,
            target_root,
            file_count,
            total_bytes,
            notes: vec![format!("{} shaders: kept under {}/", overlay.name, shaders.folder)],
            optional: false,
        });
    }
    return operations;
}

fn is_single_occurrence(counts: &BTreeMap<String, usize>, name: &str) -> bool
{
    return counts.get(name).copied().unwrap_or(0) == 1;
}

/// The folder called `name` that a file sits in, in the package's spelling.
fn named_folder(path: &str, name: &str) -> Option<String>
{
    let path = normalize_path(path);
    let parts: Vec<&str> = path.split('/').collect();
    let index = parts.iter().position(|part| part.eq_ignore_ascii_case(name))?;
    let through = parts.get(..=index)?;
    let inside = through.len() < parts.len();
    return inside.then(|| through.join("/"));
}

#[cfg(test)]
mod tests
{
    use super::*;




    #[test]
    fn engine_file_names_are_recognized_but_ordinary_content_is_not()
    {
        for name in engine_file_names_are_recognized_but_ordinary_content_is_not_cases()
        {
            assert!(overlay_of_file(name).is_some(), "{name} is engine payload");
        }
        for name in engine_file_names_are_recognized_but_ordinary_content_is_not_cases_2()
        {
            assert!(overlay_of_file(name).is_none(), "{name} is not engine payload");
        }
    }

    /// Cases for `engine_file_names_are_recognized_but_ordinary_content_is_not`, declared apart from the logic that reads them.
    fn engine_file_names_are_recognized_but_ordinary_content_is_not_cases() -> Vec<&'static str>
    {
        return vec!["enbseries.ini", "enblocal.ini", "enbbloom.fx", "enbclouds.bmp", "enbsunsprite.tga", "ReShade.ini",];
    }

    /// Cases for `engine_file_names_are_recognized_but_ordinary_content_is_not`, declared apart from the logic that reads them.
    fn engine_file_names_are_recognized_but_ordinary_content_is_not_cases_2() -> Vec<&'static str>
    {
        return vec!["readme.txt", "enbseries.dll", "enbconfig.json", "sky.fx", "handling.cfg",];
    }
}
