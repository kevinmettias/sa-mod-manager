
fn import_bundle(
    game_root: &Path,
    request: ProfileBundleRequest<'_>,
    keep_configs: &BTreeSet<String>,
    origin: BundleOrigin,
) -> Result<ProfileBundleImport, AppError>
{
    let bundle_path = request.bundle_path;
    let name_override = request.name_override;
    let force = request.force;
    let activate = request.activate;
    before_game_state_write(
        game_root,
        "import-profile-bundle",
        StateWriteKind::Destructive,
    )?;
    let text = read_capped(bundle_path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read profile bundle {}", bundle_path.display()))?;
    let bundle: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid profile bundle: {err}")))?;
    if bundle.get("kind").and_then(serde_json::Value::as_str) != Some("samm-profile")
    {
        return Err(AppError::Usage(
            "not a sa-mod-manager profile bundle".to_string(),
        ));
    }
    if bundle
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0)
        > 1
    {
        return Err(AppError::Usage(
            "profile bundle is newer than this manager supports".to_string(),
        ));
    }
    refuse_other_game(&bundle, game_root)?;
    let raw_profile = bundle
        .get("profile")
        .cloned()
        .ok_or_else(|| AppError::Usage("bundle has no profile".to_string()))?;
    // A bundle written before priorities travelled has no such key and says
    // nothing about them; one that has it, even empty, is authoritative.
    let priorities: Option<BTreeMap<String, i32>> = bundle
        .get("modloader_priority")
        .map(|value| {
            return serde_json::from_value(value.clone()).map_err(|err| {
                AppError::Usage(format!("invalid ModLoader priorities in profile bundle: {err}"))
            });
        })
        .transpose()?;
    let state = state_directory(game_root);
    let temp = state
        .join("tmp")
        .join(format!("bundle-profile-{}.json", unix_now()));
    if let Some(parent) = temp.parent()
    {
        fs::create_dir_all(parent)?;
    }
    write_text_atomic(
        &temp,
        &serde_json::to_string_pretty(&raw_profile)
            .map_err(|err| AppError::Tool(format!("serialize bundle profile: {err}")))?,
    )?;
    let mut profile = match read_profile_json(&temp)
    {
        Ok(profile) => profile,
        Err(err) => {
            let _ = fs::remove_file(&temp);
            return Err(err);
        }
    };
    let _ = fs::remove_file(&temp);

    let name = name_override
        .map(safe_name)
        .unwrap_or_else(|| safe_name(&profile.name));
    let profile_path = state.join("profiles").join(format!("{name}.json"));
    if profile_path.exists() && !force
    {
        return Err(AppError::Usage(format!(
            "profile `{name}` already exists; pass --force to overwrite it"
        )));
    }

    let mut config_paths: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut imported_mods = 0usize;
    let mut kept_existing = 0usize;
    let mut missing_library = Vec::new();
    let mut content_mismatches = Vec::new();
    let mut in_place_sources = 0usize;
    let entries = bundle
        .get("mods")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    for entry in entries
    {
        let id = safe_name(
            entry
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("mod"),
        );
        let Some(mut config) = entry.get("config").cloned() else {
            continue;
        };
        let Some(object) = config.as_object_mut() else {
            continue;
        };
        object.insert(
            "id".to_string(),
            serde_json::Value::String(id.clone()),
        );
        let local_source = state.join("library").join(&id).join("source");
        if local_source.is_dir()
        {
            object.insert(
                "source_root".to_string(),
                serde_json::Value::String(local_source.display().to_string()),
            );
            let expected = entry
                .get("identity")
                .and_then(|identity| identity.get("source_tree_sha256"))
                .and_then(serde_json::Value::as_str);
            let local = read_import_manifest(
                &state.join("library").join(&id).join("import.json"),
            )
            .ok()
            .and_then(|manifest| manifest.source_tree_sha256);
            if expected.is_some_and(|expected| local.as_deref() != Some(expected))
            {
                content_mismatches.push(id.clone());
            }
        }
        else if let Some(existing) = bundled_source_path(object)
        {
            // A dev link or adopted folder lives outside the library by design;
            // keep its in-place path when it still exists on this machine.
            in_place_sources += 1;
            object.insert(
                "source_root".to_string(),
                serde_json::Value::String(existing.display().to_string()),
            );
        }
        else
        {
            // A source path that exists but is no in-place source (another
            // install's library, an archive) must not stand in for this
            // mod's: a run would read it. Name this install's library, where
            // a re-import puts the source.
            let bundled_source_exists = object
                .get("source_root")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|value| Path::new(value).exists());
            if bundled_source_exists
            {
                object.insert(
                    "source_root".to_string(),
                    serde_json::Value::String(local_source.display().to_string()),
                );
            }
            missing_library.push(id.clone());
        }
        let config_path = state.join("mods").join(&id).join("mod.json");
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if config_path.exists() && (!force || keep_configs.contains(&id))
        {
            kept_existing += 1;
        }
        else
        {
            if let Some(parent) = config_path.parent()
            {
                fs::create_dir_all(parent)?;
            }
            let config_text = serde_json::to_string_pretty(&config)
                .map_err(|err| AppError::Tool(format!("serialize mod config: {err}")))?;
            write_text_atomic(&config_path, &format!("{config_text}\n"))?;
            imported_mods += 1;
        }
        config_paths.insert(id, config_path);
    }

    // A profile entry can name its mod in another case than the mod's own id
    // (the run deploys it through its config either way); match it the same.
    let config_for = |entry_id: &str| {
        let entry_id = safe_name(entry_id);
        return config_paths
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(&entry_id))
            .map(|(_, path)| path.clone());
    };
    for entry in &mut profile.mods
    {
        if let Some(path) = config_for(&entry.id)
        {
            entry.config = path;
        }
    }
    profile.mods.retain(|entry| config_for(&entry.id).is_some());
    profile.name = name.clone();
    profile.game_root_override = None;
    let mut dropped_launcher = None;
    let mut dropped_save_folders = Vec::new();
    if origin == BundleOrigin::Shared
    {
        // Accepting the risk of running mods online is the owner's own
        // decision, as the game root is the owner's own install: the
        // exporter's acceptance does not travel with their profile.
        profile.extra.remove("online_risk_acknowledged");
        // So is which program Play starts. A shared profile may name one of
        // the game's own programs, but not one elsewhere on this machine (a
        // shell, given the profile's launch arguments as its command).
        dropped_launcher = profile
            .launch_executable
            .take_if(|launcher| !crate::reporting::is_contained_relative_path(launcher));
        // So are the folders its saves are read from and its snapshots go to:
        // folders on the exporter's machine. Kept, runs here snapshotted the
        // exporter's save folder, not the importer's own.
        dropped_save_folders = drop_machine_save_folders(&mut profile.extra);
    }
    write_profile_json(game_root, &profile)?;
    let separators: Vec<Separator> = bundle
        .get("separators")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| serde_json::from_value(item.clone()).ok())
                .collect()
        })
        .unwrap_or_default();
    // The bundle's companion files replace whatever this name had: another
    // profile's under --force, or ones a deleted profile left behind.
    let mut replaced = vec![super::separators::separators_path(&state, &name)];
    if priorities.is_some()
    {
        let overrides_path_value_2 = super::modloader_priority::overrides_path(&state, &name);
        replaced.push(overrides_path_value_2);
    }
    replaced.retain(|path| path.is_file());
    crate::workspace::trash::move_paths_to_trash(game_root, "profiles", &replaced)?;
    if !separators.is_empty()
    {
        super::separators::replace_separators(&state, &name, &separators)?;
    }
    if let Some(priorities) = priorities.filter(|priorities| !priorities.is_empty())
    {
        write_modloader_overrides(&state, &name, &priorities)?;
    }
    if activate
    {
        set_active_profile(game_root, &name)?;
    }
    return Ok(ProfileBundleImport {
        profile: name,
        imported_mods,
        kept_existing,
        in_place_sources,
        missing_library,
        content_mismatches,
        dropped_launcher,
        dropped_save_folders,
    });
}

/// A bundle names the game its profile was made for, whose folders its mods
/// target; one for another game is refused rather than imported for a game
/// that reads none of them. A bundle written before the game travelled, a
/// game this build does not know, or a folder no game is detected in says
/// nothing.
fn refuse_other_game(bundle: &serde_json::Value, game_root: &Path) -> Result<(), AppError>
{
    let made_for = bundle.get("game").and_then(serde_json::Value::as_str).and_then(GameAdapterId::from_key);
    let (Some(made_for), Some(install)) = (made_for, discover_install_at(game_root)) else {
        return Ok(());
    };
    if made_for == install.adapter
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "this profile bundle is for {}, and {} is a {} folder; import it into a {} folder",
        made_for.display_name(),
        game_root.display(),
        install.adapter.display_name(),
        made_for.display_name()
    )));
}

/// Take the folder paths out of a profile's save policy, keeping its mode and
/// retention, and return what was taken. An emptied policy is removed.
fn drop_machine_save_folders(extra: &mut BTreeMap<String, serde_json::Value>) -> Vec<String>
{
    let Some(policy) = extra
        .get_mut("save_policy")
        .and_then(serde_json::Value::as_object_mut)
    else
    {
        return Vec::new();
    };
    let dropped: Vec<String> = ["save_root", "backup_dir"]
        .into_iter()
        .filter_map(|key| policy.remove(key))
        .map(|value| value.as_str().map_or_else(|| value.to_string(), str::to_string))
        .collect();
    if policy.is_empty()
    {
        extra.remove("save_policy");
    }
    return dropped;
}

fn absolute_config_path(game_root: &Path, path: &Path) -> PathBuf
{
    return if path.is_absolute() {
        path.to_path_buf()
    } else {
        game_root.join(path)
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
}
