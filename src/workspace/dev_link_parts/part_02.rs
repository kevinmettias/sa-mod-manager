
/// Re-baseline one local package after a deploy: counts, bytes and fingerprints
/// now describe the current working folder, so the next `dev-status` diff shows
/// only changes made after this point.
pub(crate) fn refresh_local_package(game_root: &Path, package_id: &str) -> Result<(), AppError>
{
    let manifest_path = state_directory(game_root)
        .join("local-packages")
        .join(package_id)
        .join("manifest.json");
    let text = fs::read_to_string(&manifest_path).map_err(|err| {
        AppError::Tool(format!(
            "read local package manifest {}: {err}",
            manifest_path.display()
        ))
    })?;
    let mut manifest: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid local package manifest: {err}")))?;
    let Some(source) = manifest
        .get("source")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
    else
    {
        return Err(AppError::Usage(format!(
            "local package {package_id} has no source folder"
        )));
    };
    let source_path = Path::new(&source);
    if !source_path.is_dir()
    {
        return Err(AppError::Usage(format!(
            "local package {package_id} source is missing: {source}"
        )));
    }
    let totals = folder_file_totals(source_path);
    let files = totals.files;
    let bytes = totals.bytes;
    let Some(object) = manifest.as_object_mut() else
    {
        return Err(AppError::Usage(
            "local package manifest is not an object".to_string(),
        ));
    };
    object.insert("files".to_string(), serde_json::json!(files));
    object.insert("bytes".to_string(), serde_json::json!(bytes));
    object.insert(
        "fingerprints".to_string(),
        serde_json::json!(folder_fingerprints(source_path)),
    );
    object.insert("refreshed_unix".to_string(), serde_json::json!(unix_now()));
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize local package manifest: {err}")))?;
    write_text_atomic(&manifest_path, &format!("{text}\n"))?;
    return Ok(());
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DevUnlinkReport
{
    pub(crate) id: String,
    /// Profiles the package was removed from.
    pub(crate) profiles: Vec<String>,
    /// The local package record and its mod config were moved to trash.
    pub(crate) package_removed: bool,
}

/// Stop using a dev folder. With `profile`, only that profile's membership is
/// removed (the package and its config stay usable elsewhere). Without it, the
/// package is removed from every profile and its record/config move to the
/// manager trash. The developer's source folder is never touched.
pub(crate) fn unlink_dev_package(
    game_root: &Path,
    package_id: &str,
    profile: Option<&str>,
) -> Result<DevUnlinkReport, AppError>
{
    let id = safe_name(package_id);
    let state = state_directory(game_root);
    let package_dir = state.join("local-packages").join(&id);
    let config_dir = state.join("mods").join(&id);
    // Only a linked local package (a dev link or an adopted folder) is
    // unlinked. Any other id is an imported mod, whose removal is `mod remove`;
    // unlinking it would drop it from every profile and orphan its library copy.
    if !package_dir.is_dir()
    {
        return Err(AppError::Usage(format!(
            "`{id}` is not a linked local package; remove an imported mod with `mod remove {id}`"
        )));
    }
    let mut profiles = Vec::new();
    if let Some(name) = profile
    {
        let name = safe_name(name);
        let mut loaded = load_profile_for_edit(game_root, &name)?;
        let removed_slots = super::separators::shown_slots(&loaded.mods, |entry| entry.id == id);
        loaded.mods.retain(|entry| entry.id != id);
        if !removed_slots.is_empty()
        {
            write_profile_json(game_root, &loaded)?;
            super::separators::shift_separators_after_removal(&state, &name, &removed_slots)?;
            profiles.push(name);
        }
    }
    else
    {
        let Ok(entries) = fs::read_dir(state.join("profiles"))
        else
        {
            return Err(AppError::Usage(format!(
                "local package `{id}` is not linked and no profiles exist"
            )));
        };
        for entry in entries.flatten()
        {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("json")
            {
                continue;
            }
            let Ok(mut loaded) = read_profile_json(&path) else {
                continue;
            };
            let removed_slots =
                super::separators::shown_slots(&loaded.mods, |entry| entry.id == id);
            loaded.mods.retain(|entry| entry.id != id);
            if !removed_slots.is_empty()
            {
                write_profile_json(game_root, &loaded)?;
                super::separators::shift_separators_after_removal(
                    &state,
                    &loaded.name,
                    &removed_slots,
                )?;
                profiles.push(loaded.name);
            }
        }
    }
    let mut package_removed = false;
    if profile.is_none()
    {
        let mut targets = Vec::new();
        if package_dir.is_dir()
        {
            targets.push(package_dir);
        }
        if config_dir.is_dir()
        {
            targets.push(config_dir);
        }
        if !targets.is_empty()
        {
            super::trash::move_paths_to_trash(game_root, "dev-unlink", &targets)?;
            package_removed = true;
        }
    }
    if profiles.is_empty() && !package_removed
    {
        return Err(AppError::Usage(format!(
            "local package `{id}` is not linked{}",
            profile
                .map(|name| format!(" to profile `{}`", safe_name(name)))
                .unwrap_or_default()
        )));
    }
    return Ok(DevUnlinkReport {
        id,
        profiles,
        package_removed,
    });
}
