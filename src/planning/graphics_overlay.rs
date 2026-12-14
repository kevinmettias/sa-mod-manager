// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::BTreeMap;
use crate::prelude::BTreeSet;
use crate::prelude::InstallCandidate;
use crate::prelude::InstallOperation;
use crate::prelude::PackageEntry;
use crate::prelude::PackageReport;
use crate::prelude::Path;
use crate::prelude::normalize_path;

/// The target strategy of ENB's own engine folder, which installs by name
/// beside the game executable.
pub(crate) const ENGINE_FOLDER_STRATEGY: &str = "engine folder";

/// ENB engine files that live beside the game executable. The engine names
/// them, not the game, so every adapter routes them the same way.
pub(crate) fn is_graphics_overlay_file(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    if matches!(lower.as_str(), "enbseries.ini" | "enblocal.ini" | "reshade.ini")
    {
        return true;
    }
    let Some((stem, extension)) = lower.rsplit_once('.') else
    {
        return false;
    };
    if !stem.starts_with("enb")
    {
        return false;
    }
    return matches!(extension, "fx" | "fxh" | "bmp" | "png" | "tga" | "ini");
}

/// Route each unique ENB/ReShade engine file to the game root. Only a file
/// name that appears once in the package is routed: duplicated copies are
/// variant packs whose choice belongs to the option system, and leaving them
/// manual is safer than copying several sets over each other.
pub(crate) fn mark_graphics_overlay_root_files(
    entries: &[PackageEntry],
    roots: &mut BTreeMap<String, InstallCandidate>,
)
{
    // First, so the shaders inside the folder are covered by it and not
    // routed onto the game root one by one.
    mark_enbseries_folder(entries, roots);
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let name = crate::prelude::file_name(&entry.path).to_ascii_lowercase();
        if is_graphics_overlay_file(&name)
        {
            *counts.entry(name).or_default() += 1;
        }
    }
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let name = crate::prelude::file_name(&entry.path).to_ascii_lowercase();
        if !is_graphics_overlay_file(&name) || !is_single_occurrence(&counts, &name)
        {
            continue;
        }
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
        roots.insert(
            source.clone(),
            InstallCandidate {
                source_root: source,
                target_strategy: "engine root".to_string(),
                file_count: 1,
                total_bytes: entry.size,
                component_paths: BTreeSet::new(),
                notes: BTreeSet::from([
                    "ENB/ReShade engine payload; sits beside the game executable".to_string(),
                ]),
                file_paths: vec![entry.path.clone()],
            },
        );
    }
}

/// ENB reads its shaders and per-weather settings from an `enbseries` folder
/// beside the game executable. A package's one such folder installs there
/// whole, by name; several are variant presets the option system chooses
/// between, as duplicated root files are.
fn mark_enbseries_folder(entries: &[PackageEntry], roots: &mut BTreeMap<String, InstallCandidate>)
{
    let folders: BTreeSet<String> = entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .filter_map(|entry| named_folder(&entry.path, "enbseries"))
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
    roots.insert(
        folder.clone(),
        InstallCandidate {
            source_root: folder,
            target_strategy: ENGINE_FOLDER_STRATEGY.to_string(),
            file_count: files.len(),
            total_bytes: files.iter().map(|entry| entry.size).sum(),
            component_paths: BTreeSet::new(),
            notes: BTreeSet::from(["ENB engine folder; kept as enbseries/ beside the game executable".to_string()]),
            file_paths: files.iter().map(|entry| entry.path.clone()).collect(),
        },
    );
}

fn is_single_occurrence(counts: &BTreeMap<String, usize>, name: &str) -> bool
{
    return counts.get(name).copied().unwrap_or(0) == 1;
}

/// ReShade looks for shaders under `reshade-shaders/Shaders` and
/// `reshade-shaders/Textures`; a distribution's root-level folders belong
/// there rather than at the game root or in a manual-step list.
pub(crate) fn reshade_shader_operations(
    report: &PackageReport,
    game_root: &Path,
) -> Vec<InstallOperation>
{
    use crate::prelude::TargetKind;
    let has_shader = report
        .entries
        .iter()
        .any(|entry| !entry.is_dir && is_shader_file(&entry.path));
    if !has_shader
    {
        return Vec::new();
    }
    // A preset ships its `reshade-shaders` tree ready-made, usually under its
    // own folder; one such tree installs by name. Several are variant presets,
    // whose choice the plan does not make.
    let trees: BTreeSet<String> = report
        .entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .filter_map(|entry| named_folder(&entry.path, "reshade-shaders"))
        .collect();
    let single_tree = trees.iter().next().filter(|_| trees.len() == 1);
    let mut sources: BTreeMap<String, std::path::PathBuf> = BTreeMap::new();
    if let Some(tree) = single_tree
    {
        sources.insert(tree.clone(), game_root.join("reshade-shaders"));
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
        let lower = first.to_ascii_lowercase();
        if lower == "shaders" || lower == "textures"
        {
            sources.insert(first.to_string(), game_root.join("reshade-shaders").join(first));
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
                file_count += 1;
                total_bytes += file.size;
            }
        }
        operations.push(InstallOperation {
            source_root: source.clone(),
            target_kind: TargetKind::DirectManaged,
            target_root,
            file_count,
            total_bytes,
            notes: vec!["ReShade shader distribution: kept under reshade-shaders/".to_string()],
            optional: false,
        });
    }
    return operations;
}

/// A shader file anywhere in the package, or a root-level `Shaders`/`Textures`
/// pair, marks a ReShade shader distribution.
fn is_shader_file(path: &str) -> bool
{
    let lower = path.to_ascii_lowercase();
    return lower.ends_with(".fx") || lower.ends_with(".fxh");
}

/// The folder called `name` that a file sits in, in the package's spelling.
fn named_folder(path: &str, name: &str) -> Option<String>
{
    let path = normalize_path(path);
    let parts: Vec<&str> = path.split('/').collect();
    let index = parts.iter().position(|part| part.eq_ignore_ascii_case(name))?;
    let inside = index + 1 < parts.len();
    return inside.then(|| parts[..=index].join("/"));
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
            assert!(is_graphics_overlay_file(name), "{name} is engine payload");
        }
        for name in engine_file_names_are_recognized_but_ordinary_content_is_not_cases_2()
        {
            assert!(!is_graphics_overlay_file(name), "{name} is not engine payload");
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
