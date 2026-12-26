//! Checking mounted library sources and file overlays for changes made during a session.

use super::{Path, BTreeMap, state_directory, safe_name, read_import_manifest, hash_tree, sha256_file};

/// The hash of each file overlay's source, by its target. One that cannot be
/// read is not compared later.
#[cfg(windows)]
pub(super) fn hash_file_overlays(plan: &super::super::vfs_plan::VfsMountPlan) -> Vec<(String, String)>
{
    return plan
        .files
        .iter()
        .filter_map(|file| {
            let sha256 = sha256_file(Path::new(&file.source)).ok()?;
            return Some((file.target.clone(), sha256));
        })
        .collect();
}

/// Library sources that were mounted are checked against the import manifest
/// captured when they were imported; file overlays are checked against the
/// hashes taken before the launch.
#[cfg(windows)]
pub(super) fn verify_vfs_drift(
    game_root: &Path,
    plan: &super::super::vfs_plan::VfsMountPlan,
    overlay_hashes: &[(String, String)],
) -> Vec<String>
{
    let mut drift = Vec::new();
    let mut expected = BTreeMap::new();
    for mount in &plan.mounts
    {
        if expected.contains_key(&mount.mod_id)
        {
            continue;
        }
        let manifest_path = state_directory(game_root)
            .join("library")
            .join(safe_name(&mount.mod_id))
            .join("import.json");
        if let Ok(manifest) = read_import_manifest(&manifest_path)
            && let Some(sha256) = manifest.source_tree_sha256
        {
            expected.insert(mount.mod_id.clone(), sha256);
        }
    }
    for (mod_id, expected_hash) in expected
    {
        let source = state_directory(game_root)
            .join("library")
            .join(safe_name(&mod_id))
            .join("source");
        match hash_tree(&source)
        {
            Ok(tree) if tree.tree_sha256 != expected_hash =>
            {
                drift.push(format!(
                    "mod {mod_id}: the library source changed during the session"
                ));
            }
            Ok(_) => {}
            Err(err) =>
            {
                drift.push(format!(
                    "mod {mod_id}: could not be verified after the session: {err}"
                ));
            }
        }
    }
    for (target, expected_hash) in overlay_hashes
    {
        let Some(file) = plan.files.iter().find(|file| &file.target == target) else {
            continue;
        };
        match sha256_file(Path::new(&file.source))
        {
            Ok(actual) if &actual != expected_hash =>
            {
                drift.push(format!(
                    "file overlay {target}: the source file changed during the session"
                ));
            }
            Ok(_) => {}
            Err(err) =>
            {
                drift.push(format!(
                    "file overlay {target}: could not be verified: {err}"
                ));
            }
        }
    }
    return drift;
}
