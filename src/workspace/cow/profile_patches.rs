//! The profile's line patches, applied to the environment's files as a run applies them to the game.

use crate::model::CowEntryKind;
use super::{log_warn, log_info, EnvironmentBuild, CowManifest, AppError, state_directory, safe_name, read_profile_json, path_from_package_root, write_bytes_atomic, ErrorContext, fs, relative_string, entry_key, CowEntry, modified_unix, sha256_file};

pub(super) fn apply_environment_patches(
    build: &EnvironmentBuild<'_>,
    manifest: &mut CowManifest,
    overlay_paths: &mut std::collections::BTreeSet<String>,
    owed: &mut crate::planning::OwedArchiveEdits,
) -> Result<(), AppError>
{
    let EnvironmentBuild {
        root,
        game_root,
        profile_name,
    } = *build;
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path)?;
    for (target, operations) in crate::planning::parse_profile_patches(&profile.extra)?
    {
        let relative = path_from_package_root(&target)?;
        let dest = root.join(&relative);
        let holder = owed.deciding(&relative).map_or(&dest, |edit| return &edit.edit.payload);
        if !holder.is_file()
        {
            log_warn!("patch target missing in the environment, skipped: {target}");
            continue;
        }
        let rendered = crate::planning::render_profile_patch(holder, &target, &operations)?;
        for unmatched in &rendered.unmatched
        {
            log_warn!("patch matched nothing in {target}: {unmatched}");
        }
        let Some(content) = rendered.content else {
            continue;
        };
        if owed.owe_generated(game_root, &relative, &content)?
        {
            log_info!("patched {target} on its way into an archive: {} line edit(s)", rendered.applied);
            continue;
        }
        write_bytes_atomic(&dest, &content)?;
        let metadata = fs::metadata(&dest).with_context(|| format!("read metadata {}", dest.display()))?;
        let path = relative_string(&relative);
        let key = entry_key(&path);
        // The last overlay written to this path is the file the patch edited.
        let mod_id = manifest
            .overlay
            .iter()
            .rev()
            .find(|entry| entry.kind == CowEntryKind::Overlay && entry_key(&entry.path) == key)
            .and_then(|entry| entry.mod_id.clone());
        manifest.overlay.retain(|entry| entry_key(&entry.path) != key);
        manifest.overlay.push(CowEntry {
            path,
            kind: CowEntryKind::Overlay,
            bytes: metadata.len(),
            modified_unix: modified_unix(&metadata),
            nlink: None,
            sha256: Some(sha256_file(&dest)?),
            mod_id,
        });
        overlay_paths.insert(key);
        log_info!("patched {target} in the environment: {} line edit(s)", rendered.applied);
    }
    return Ok(());
}
