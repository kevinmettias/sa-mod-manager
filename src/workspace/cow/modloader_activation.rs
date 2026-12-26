//! Rendering the profile as the environment's native `ModLoader` profile in its modloader.ini.

use crate::model::CowEntryKind;
use super::{EnvironmentBuild, CowEntry, AppError, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES, TextEncoding, state_directory, safe_name, read_profile_json, render_profile_modloader_ini, fs, write_bytes_atomic, ErrorContext, modified_unix, sha256_file};

/// Render the profile as a native ModLoader profile inside the environment and
/// activate it, so per-folder priorities and load order apply exactly as in a
/// base-install run. Falls back to `Default` if the profile is unreadable.
/// `ignore_folders` are mod folders the environment holds that the profile no
/// longer places: ignored whatever priority the profile pins for them.
pub(super) fn activate_environment_modloader(
    environment: &EnvironmentBuild<'_>,
    ignore_folders: &[String],
) -> Result<Option<CowEntry>, AppError>
{
    let EnvironmentBuild {
        root,
        game_root,
        profile_name,
    } = *environment;
    let Some(layout) = crate::workspace::modloader_layout(game_root) else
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
    let modloader_folder = root.join(folder_rel);
    let ini = root.join(config_rel);
    // A clean base has no ModLoader directory at all. The profile overlay can
    // bring the loader and its folders, so render the profile into a fresh ini
    // instead of silently leaving ModLoader on its Default profile (which would
    // ignore the manager's per-folder disable/priority decisions).
    // ModLoader writes the ini in the system code page; it is read in its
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
    let mut folder_overrides = super::super::modloader_priority::read_modloader_overrides(
        &state_directory(game_root),
        profile_name,
    );
    // An override of zero or less is ModLoader's IgnoreMods.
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
            render_profile_modloader_ini(
        &text,
        profile_name,
        crate::planning::ModloaderRender {
            entries: &crate::planning::order_profile(game_root, profile)?.profile.mods,
            folder_overrides: &folder_overrides,
            ignore_files: &ignore_files,
            modloader_root: &modloader_folder,
            loader_folders: &crate::planning::LoaderFolders::of_game(game_root),
        },
    )?
        }
        Err(_) => None,
    };
    let result = match rendered
    {
        Some(rendered) => rendered,
        None => force_default_profile(&text),
    };
    if let Some(parent) = ini.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let bytes = super::super::modloader_priority::encode_ini_as_read(&result, &text, encoding)?;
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

pub(super) fn force_default_profile(text: &str) -> String
{
    let mut lines: Vec<String> = Vec::new();
    let mut replaced = false;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if !replaced
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && trimmed
                .split('=')
                .next()
                .map(|key| key.trim().eq_ignore_ascii_case("profile"))
                .unwrap_or(false)
        {
            lines.push("Profile = Default".to_string());
            replaced = true;
            continue;
        }
        lines.push(line.to_string());
    }
    let mut result = lines.join("\n");
    if !replaced
    {
        result.push_str("\n\n[Folder.Config]\nProfile = Default");
    }
    result.push('\n');
    return result;
}
