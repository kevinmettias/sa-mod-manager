//! Rendering the profile into the config of an environment's loader.

use crate::model::CowEntryKind;
use super::{EnvironmentBuild, CowEntry, AppError, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES, TextEncoding, state_directory, safe_name, read_profile_json, render_profile_loader_config, fs, write_bytes_atomic, ErrorContext, modified_unix, sha256_file};

/// Render the profile as a native loader profile inside the environment and
/// activate it, so per-folder priorities and load order apply exactly as in a
/// base-install run. Falls back to `Default` if the profile is unreadable.
/// `ignore_folders` are mod folders the environment holds that the profile no
/// longer places: ignored whatever priority the profile pins for them.
pub(super) fn activate_environment_folder_loader(
    environment: &EnvironmentBuild<'_>,
    ignore_folders: &[String],
) -> Result<Option<CowEntry>, AppError>
{
    let EnvironmentBuild {
        root,
        game_root,
        profile_name,
    } = *environment;
    let Some(layout) = crate::workspace::folder_loader_layout(game_root) else
    {
        return Ok(None);
    };
    let (Ok(folder_rel), Some(config_rel)) = (
        layout.folder.strip_prefix(game_root),
        layout
            .config_file
            .as_deref()
            .and_then(|path| path.strip_prefix(game_root).ok()),
    ) else
    {
        return Ok(None);
    };
    let rules = crate::planning::LoaderRules::of_game(game_root);
    let Some(profiles) = rules.profiles() else
    {
        return Ok(None);
    };
    let loader_mod_folder = root.join(folder_rel);
    let ini = root.join(config_rel);
    // A clean base has no loader directory at all. The profile overlay can
    // bring the loader and its folders, so render the profile into a fresh ini
    // instead of silently leaving the loader on its Default profile (which would
    // ignore the manager's per-folder disable/priority decisions).
    // The loader writes the ini in the system code page; it is read in its
    // own encoding and written back in it, so folder names keep their bytes.
    let (text, encoding) = if ini.is_file()
    {
        read_text_any_encoding_capped(&ini, MAX_CONTROL_FILE_BYTES)?
    }
    else
    {
        (String::new(), TextEncoding::Utf8)
    };
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let mut folder_overrides = super::super::loader_priority::read_priority_overrides(
        &state_directory(game_root),
        profile_name,
    );
    // An override of zero or less makes the loader ignore the folder.
    for folder in ignore_folders
    {
        folder_overrides.insert(folder.clone(), 0);
    }
    let rendered = match read_profile_json(&profile_path)
    {
        Ok(profile) => {
            let ignore_files: Vec<String> = profile
                .extra
                .get("ignore_files")
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            render_profile_loader_config(
        &text,
        profile_name,
        crate::planning::FolderLoaderRender {
            entries: &crate::planning::order_profile(game_root, profile)?.profile.mods,
            folder_overrides: &folder_overrides,
            ignore_files: &ignore_files,
            loader_root_folder: &loader_mod_folder,
            loader_folders: &crate::planning::LoaderFolders::of_game(game_root),
            rules: &rules,
        },
    )?
        }
        Err(_) => None,
    };
    let result = match rendered
    {
        Some(rendered) => rendered,
        None => profiles.activate(&text, profiles.default_name()),
    };
    if let Some(parent) = ini.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let bytes = super::super::loader_priority::encode_ini_as_read(&result, &text, encoding)?;
    write_bytes_atomic(&ini, &bytes)?;
    let metadata = fs::metadata(&ini)
        .with_context(|| format!("read metadata {}", ini.display()))?;
    return Ok(Some(CowEntry {
        path: config_rel.to_string_lossy().replace('\\', "/"),
        kind: CowEntryKind::Overlay,
        bytes: metadata.len(),
        modified_unix: modified_unix(&metadata),
        nlink: None,
        sha256: Some(sha256_file(&ini)?),
        mod_id: None,
    }));
}
