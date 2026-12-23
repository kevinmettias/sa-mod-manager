//! Reading a profile bundle back into an install: mod configs, the profile, its companion files and what a shared bundle may not carry.

use super::{Serialize, Path, AppError, BTreeSet, before_game_state_write, StateWriteKind, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, refuse_content_for_another_game, BTreeMap, state_directory, unix_now, fs, write_text_atomic, read_profile_json, safe_name, PathBuf, read_import_manifest, bundled_source_path, write_profile_json, Separator, write_modloader_overrides, set_active_profile};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileBundleImport
{
    pub(crate) profile: String,
    pub(crate) imported_mods: usize,
    pub(crate) kept_existing: usize,
    /// Mods whose bundle config points at an existing in-place folder outside
    /// the library (a dev link or adopted folder); the path is kept as-is.
    pub(crate) in_place_sources: usize,
    pub(crate) missing_library: Vec<String>,
    /// Mods whose local imported source tree hash differs from the bundle's
    /// recorded identity. The profile still imports; the environment it
    /// reproduces is not the exported one for those mods.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) content_mismatches: Vec<String>,
    /// A shared bundle's launcher that names a program outside the game
    /// folder. Which program Play starts is the owner's decision, so it is
    /// not carried into their profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) dropped_launcher: Option<String>,
    /// A shared bundle's save folder and snapshot folder: folders on the
    /// exporter's machine, so this install goes on resolving its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) dropped_save_folders: Vec<String>,
}

/// Import a bundle into the target game root.
/// A bundle import: which file, at which install, and how to name/force/activate it.
pub(crate) struct BundleImportRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) bundle_path: &'a Path,
    pub(crate) name_override: Option<&'a str>,
    pub(crate) force: bool,
    pub(crate) activate: bool,
}

pub(crate) fn import_profile_bundle(
    request: BundleImportRequest<'_>,
) -> Result<ProfileBundleImport, AppError>
{
    let BundleImportRequest {
        game_root,
        bundle_path,
        name_override,
        force,
        activate,
    } = request;
    return import_bundle(
        game_root,
        ProfileBundleRequest {
            bundle_path,
            name_override,
            force,
            activate,
        },
        &BTreeSet::new(),
        BundleOrigin::Shared,
    );
}

/// Whose profile a bundle holds: one shared by someone, or the owner's own
/// snapshot restored after a failed update.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BundleOrigin
{
    Shared,
    OwnSnapshot,
}

pub(crate) struct ProfileBundleRequest<'a>
{
    pub(crate) bundle_path: &'a Path,
    pub(crate) name_override: Option<&'a str>,
    pub(crate) force: bool,
    pub(crate) activate: bool,
}

/// Import a profile bundle, leaving the existing mod configs of `keep_configs`
/// as they are even under `force`: an update rollback whose restore of a mod
/// failed keeps that mod's config matching its live source.
pub(crate) fn import_profile_bundle_keeping(
    game_root: &Path,
    request: ProfileBundleRequest<'_>,
    keep_configs: &BTreeSet<String>,
) -> Result<ProfileBundleImport, AppError>
{
    return import_bundle(game_root, request, keep_configs, BundleOrigin::OwnSnapshot);
}

pub(super) fn import_bundle(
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
    let made_for = bundle.get("game").and_then(serde_json::Value::as_str);
    refuse_content_for_another_game(made_for, game_root, "profile bundle")?;
    let raw_profile = bundle
        .get("profile")
        .cloned()
        .ok_or_else(|| AppError::Usage("bundle has no profile".to_string()))?;
    // A bundle written before priorities travelled has no such key and says
    // nothing about them; one that has it, even empty, is authoritative.
    let loader_label = crate::model::ContentCategory::viewer_label(
        crate::model::ContentViewerKind::LoaderFolders,
        "Loader",
    );
    let priorities: Option<BTreeMap<String, i32>> = bundle
        .get(super::super::modloader_priority::BUNDLE_PRIORITY_KEY)
        .map(|value| {
            return serde_json::from_value(value.clone()).map_err(|err| {
                AppError::Usage(format!("invalid {loader_label} priorities in profile bundle: {err}"))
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
    let mut seen_mod_ids: BTreeSet<String> = BTreeSet::new();
    for entry in entries
    {
        let id = safe_name(
            entry
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("mod"),
        );
        if !seen_mod_ids.insert(id.clone())
        {
            return Err(AppError::Usage(format!(
                "profile bundle declares mod `{id}` more than once"
            )));
        }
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
            in_place_sources = in_place_sources.saturating_add(1);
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
            kept_existing = kept_existing.saturating_add(1);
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
            imported_mods = imported_mods.saturating_add(1);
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
    let mut replaced = vec![super::super::separators::separators_path(&state, &name)];
    if priorities.is_some()
    {
        let overrides_path_value_2 = super::super::modloader_priority::overrides_path(&state, &name);
        replaced.push(overrides_path_value_2);
    }
    replaced.retain(|path| path.is_file());
    crate::workspace::trash::move_paths_to_trash(game_root, "profiles", &replaced)?;
    if !separators.is_empty()
    {
        super::super::separators::replace_separators(&state, &name, &separators)?;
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

/// Take the folder paths out of a profile's save policy, keeping its mode and
/// retention, and return what was taken. An emptied policy is removed.
pub(super) fn drop_machine_save_folders(extra: &mut BTreeMap<String, serde_json::Value>) -> Vec<String>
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
