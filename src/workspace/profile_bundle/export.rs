//! Writing a profile, its mod configs, separators and `ModLoader` priorities out as a portable bundle.

use super::{Serialize, Path, AppError, safe_name, state_directory, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, read_profile_json, OsStr, unix_now, read_separators, read_modloader_overrides, fs, write_text_atomic, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileBundleExport
{
    pub(crate) path: String,
    pub(crate) profile: String,
    pub(crate) mods: usize,
}

/// Export a profile plus its mod configs (not sources) as a portable JSON
/// bundle. Re-importing recreates the profile and rewrites config paths; mod
/// sources must exist locally (re-import the packages or use `wrap export`).
pub(crate) fn export_profile_bundle(
    game_root: &Path,
    profile_name: &str,
    output: Option<&Path>,
) -> Result<ProfileBundleExport, AppError>
{
    let profile_name = safe_name(profile_name);
    let state = state_directory(game_root);
    let profile_path = state
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile_text = read_capped(&profile_path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read profile {}", profile_path.display()))?;
    let mut profile: serde_json::Value = serde_json::from_str(&profile_text)
        .map_err(|err| AppError::Usage(format!("invalid profile json: {err}")))?;
    // A profile is identified by its file; the name written inside can be the
    // original's in a copy made outside the manager, and the import would
    // then land on that other profile.
    if let Some(object) = profile.as_object_mut()
    {
        object.insert("name".to_string(), serde_json::Value::String(profile_name.clone()));
    }
    let mut mods = Vec::new();
    // Entries as the profile reader resolves them, as a run reads them: one
    // without `config` names its default mods/<id>/mod.json.
    for entry in read_profile_json(&profile_path)?.mods
    {
        let path = absolute_config_path(game_root, &entry.config);
        let config = crate::parsing::read_mod_config_value(&path)?;
        let id = config
            .get("id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_else(|| {
                path.parent()
                    .and_then(Path::file_name)
                    .and_then(OsStr::to_str)
                    .unwrap_or("mod")
            })
            .to_string();
        let identity = mod_source_identity(&state, &id);
        mods.push(serde_json::json!({
            "id": id,
            "config": config,
            "identity": identity,
        }));
    }
    let mut bundle = serde_json::json!({
        "version": 1,
        "kind": "samm-profile",
        "exported_unix": unix_now(),
        "profile": profile,
        "mods": mods,
    });
    // The game the profile was made for: its mods' targets are that game's
    // folders, so an import into another game is refused.
    let made_for = crate::game::GameContext::resolve(game_root).game_identity();
    if let (Some(made_for), Some(fields)) = (made_for, bundle.as_object_mut())
    {
        fields.insert("game".to_string(), serde_json::Value::String(made_for));
    }
    // Separators and ModLoader priority overrides live in their own
    // per-profile files; a portable bundle must carry them too, or the
    // imported order loses its visual anchors and the run its priorities and
    // IgnoreMods. Both are written even when empty: an import replaces the
    // target's own with exactly these.
    let separators = read_separators(&state, &profile_name);
    let separators = serde_json::to_value(&separators)
        .map_err(|err| AppError::Tool(format!("serialize separators: {err}")))?;
    let priorities = read_modloader_overrides(&state, &profile_name);
    let loader_label = crate::model::ContentCategory::viewer_label(
        crate::model::ContentViewerKind::LoaderFolders,
        "Loader",
    );
    let priorities = serde_json::to_value(&priorities)
        .map_err(|err| AppError::Tool(format!("serialize {loader_label} priorities: {err}")))?;
    if let Some(fields) = bundle.as_object_mut()
    {
        fields.insert("separators".to_string(), separators);
        fields.insert(
            super::super::modloader_priority::BUNDLE_PRIORITY_KEY.to_string(),
            priorities,
        );
    }
    let text = serde_json::to_string_pretty(&bundle)
        .map_err(|err| AppError::Tool(format!("serialize profile bundle: {err}")))?;
    let output = output.map(Path::to_path_buf).unwrap_or_else(|| {
        state
            .join("exports")
            .join(format!("{profile_name}.samm-profile.json"))
    });
    if let Some(parent) = output.parent()
    {
        fs::create_dir_all(parent)?;
    }
    write_text_atomic(&output, &format!("{text}\n"))?;
    return Ok(ProfileBundleExport {
        path: output.display().to_string(),
        profile: profile_name,
        mods: mods.len(),
    });
}

/// The recorded identity of one imported mod's source tree, read from its
/// `import.json`. Bundles carry it so an import can report when a local package
/// is not the content the exported environment used.
pub(super) fn mod_source_identity(
    state: &Path,
    id: &str,
) -> Option<serde_json::Value>
{
    let path = state
        .join("library")
        .join(safe_name(id))
        .join("import.json");
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    let tree = manifest.get("source_tree_sha256")?;
    if tree.is_null()
    {
        return None;
    }
    return Some(serde_json::json!({
        "source_tree_sha256": tree,
        "archive_sha256": manifest.get("archive_sha256").cloned().unwrap_or(serde_json::Value::Null),
        "file_count": manifest.get("file_count").cloned().unwrap_or(serde_json::Value::Null),
        "total_bytes": manifest.get("total_bytes").cloned().unwrap_or(serde_json::Value::Null),
    }));
}

pub(super) fn absolute_config_path(game_root: &Path, path: &Path) -> PathBuf
{
    return if path.is_absolute() {
        path.to_path_buf()
    } else {
        game_root.join(path)
    };
}
