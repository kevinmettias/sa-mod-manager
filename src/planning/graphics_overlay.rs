use crate::prelude::{BTreeMap, BTreeSet, InstallCandidate, PackageEntry, normalize_path};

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

fn appears_once(counts: &BTreeMap<String, usize>, name: &str) -> bool
{
    return counts.get(name).copied().unwrap_or(0) == 1;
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
        if !is_graphics_overlay_file(&name) || !appears_once(&counts, &name)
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

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn engine_file_names_are_recognized_but_ordinary_content_is_not()
    {
        for name in [
            "enbseries.ini",
            "enblocal.ini",
            "enbbloom.fx",
            "enbclouds.bmp",
            "enbsunsprite.tga",
            "ReShade.ini",
        ]
        {
            assert!(is_graphics_overlay_file(name), "{name} is engine payload");
        }
        for name in [
            "readme.txt",
            "enbseries.dll",
            "enbconfig.json",
            "sky.fx",
            "handling.cfg",
        ]
        {
            assert!(!is_graphics_overlay_file(name), "{name} is not engine payload");
        }
    }
}
