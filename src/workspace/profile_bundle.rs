use crate::prelude::*;

/// A wrap check compares adjacent path components.
const PATH_PAIR_WINDOW: usize = 2;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileBundleExport
{
    pub(crate) path: String,
    pub(crate) profile: String,
    pub(crate) mods: usize,
}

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

/// The in-place source a bundle config names (a dev link or adopted folder),
/// when that folder still exists. A file is not one: a library mod's `package`
/// is its download archive, which a run cannot read as a source tree. Nor is a
/// folder in any install's library: another install's library belongs to that
/// install, whose updates and removals would change this one.
fn bundled_source_path(
    object: &serde_json::Map<String, serde_json::Value>,
) -> Option<PathBuf>
{
    for key in ["source_root", "package"]
    {
        let Some(value) = object.get(key).and_then(serde_json::Value::as_str) else {
            continue;
        };
        let path = PathBuf::from(value);
        if path.is_dir() && !is_in_a_manager_library(&path)
        {
            return Some(path);
        }
    }
    return None;
}

fn is_in_a_manager_library(path: &Path) -> bool
{
    let names: Vec<String> = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_ascii_lowercase())
        .collect();
    return names
        .windows(PATH_PAIR_WINDOW)
        .any(|pair| pair[0] == ".sa-mod-manager" && pair[1] == "library");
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
    let made_for = discover_install_at(game_root).map(|install| install.adapter.as_str());
    if let (Some(made_for), Some(fields)) = (made_for, bundle.as_object_mut())
    {
        fields.insert("game".to_string(), serde_json::Value::String(made_for.to_string()));
    }
    // Separators and ModLoader priority overrides live in their own
    // per-profile files; a portable bundle must carry them too, or the
    // imported order loses its visual anchors and the run its priorities and
    // IgnoreMods. Both are written even when empty: an import replaces the
    // target's own with exactly these.
    let separators = read_separators(&state, &profile_name);
    bundle["separators"] = serde_json::to_value(&separators)
        .map_err(|err| AppError::Tool(format!("serialize separators: {err}")))?;
    let priorities = read_modloader_overrides(&state, &profile_name);
    bundle["modloader_priority"] = serde_json::to_value(&priorities)
        .map_err(|err| AppError::Tool(format!("serialize ModLoader priorities: {err}")))?;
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
fn mod_source_identity(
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
enum BundleOrigin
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
    let made_for = bundle.get("game").and_then(serde_json::Value::as_str);
    refuse_content_for_another_game(made_for, game_root, "profile bundle")?;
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


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the profile bundle under judgment is what this names.
    const SAMPLE_LOAD_ORDER: i32 = 100;

    #[test]
    fn bundle_round_trips_profile_and_mod_config()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-bundle-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("probe").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(
            state.join("library").join("probe").join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:bundle"}"#,
        )
        .fixture("write import identity");
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::write(
            state.join("mods").join("probe").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":"CLEO","kind":"cleo"}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "portable".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "probe".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: state.join("mods").join("probe").join("mod.json"),
            root_overrides: BTreeMap::new(),
        });
        profile.extra.insert(
            "skip_files".to_string(),
            serde_json::json!(["skip.cs"]),
        );
        write_profile_json(&root, &profile).fixture("write profile");
        write_separators(
            &state,
            "portable",
            &[Separator {
                id: "sep-1".to_string(),
                name: "Visuals".to_string(),
                position: 0,
            }],
        )
        .fixture("write separators");

        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        assert_eq!(export.mods, 1);
        fs::remove_file(state.join("profiles").join("portable.json")).fixture("remove profile");
        fs::remove_file(state.join("mods").join("probe").join("mod.json"))
            .fixture("remove config");

        let import = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("restored"),
        force: false,
        activate: false,
    })
        .fixture("import");
        assert_eq!(import.profile, "restored");
        assert_eq!(import.imported_mods, 1);
        assert!(
            import.content_mismatches.is_empty(),
            "the matching local source is recognized"
        );
        let read = load_profile_for_edit(&root, "restored").fixture("read profile");
        assert_eq!(read.mods.len(), 1);
        let separators = read_separators(&state, "restored");
        assert_eq!(separators.len(), 1, "the separator travels with the bundle");
        assert_eq!(separators[0].name, "Visuals");
        assert_eq!(
            read.extra
                .get("skip_files")
                .and_then(serde_json::Value::as_array)
                .map(Vec::len),
            Some(1)
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn bundle_import_reports_a_source_tree_identity_mismatch()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-bundle-identity-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("probe").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        let import_json = state.join("library").join("probe").join("import.json");
        fs::write(
            &import_json,
            r#"{"version":1,"id":"probe","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:expected"}"#,
        )
        .fixture("write import identity");
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::write(
            state.join("mods").join("probe").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write config");
        let mut profile = ProfileJson {
            name: "portable".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "probe".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: state.join("mods").join("probe").join("mod.json"),
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");
        let export = export_profile_bundle(&root, "portable", None).fixture("export");

        // The local package was re-imported from different content after the
        // bundle was written.
        fs::write(
            &import_json,
            r#"{"version":1,"id":"probe","package":"x","file_count":2,"total_bytes":9,"source_tree_sha256":"sha256:different"}"#,
        )
        .fixture("change identity");
        let import = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("restored"),
        force: false,
        activate: false,
    })
        .fixture("import");
        assert_eq!(import.content_mismatches, vec!["probe".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn bundle_import_keeps_existing_in_place_source()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-bundle-in-place-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let external = root.join("adopted").join("probe-mod");
        fs::create_dir_all(&external).fixture("create in-place fixture");
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::write(
            state.join("mods").join("probe").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":"CLEO","kind":"cleo"}}]}}"#,
                external.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "linked".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "probe".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: state.join("mods").join("probe").join("mod.json"),
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");

        let export = export_profile_bundle(&root, "linked", None).fixture("export");
        fs::remove_file(state.join("profiles").join("linked.json")).fixture("remove profile");
        fs::remove_file(state.join("mods").join("probe").join("mod.json"))
            .fixture("remove config");

        let import = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("relinked"),
        force: false,
        activate: false,
    })
        .fixture("import");
        assert_eq!(import.imported_mods, 1);
        assert_eq!(import.in_place_sources, 1);
        assert!(import.missing_library.is_empty());
        let config_text = fs::read_to_string(state.join("mods").join("probe").join("mod.json"))
            .fixture("read imported config");
        let config: serde_json::Value =
            serde_json::from_str(&config_text).fixture("parse imported config");
        assert_eq!(
            config
                .get("source_root")
                .and_then(serde_json::Value::as_str),
            Some(external.display().to_string().as_str())
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn bundle_root(name: &str) -> PathBuf
    {
        return env::temp_dir().join(format!(
            "sa-mod-manager-profile-bundle-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
    }

    fn write_empty_profile(root: &Path, name: &str)
    {
        write_profile_json(
            root,
            &ProfileJson {
                name: name.to_string(),
                ..Default::default()
            },
        )
        .fixture("write profile");
    }

    #[test]
    fn a_bundle_carries_the_profiles_modloader_priorities()
    {
        // A run layers the profile's ModLoader priority overrides onto
        // modloader.ini, and 0 puts a folder in IgnoreMods. The bundle left
        // them out, so the imported profile loaded mods the owner turned off.
        let root = bundle_root("priorities");
        let state = state_directory(&root);
        write_empty_profile(&root, "portable");
        write_modloader_overrides(&state, "portable", &BTreeMap::from([("skygfx".to_string(), 0)]))
            .fixture("write overrides");

        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("restored"),
        force: false,
        activate: false,
    })
            .fixture("import");

        assert_eq!(read_modloader_overrides(&state, "restored").get("skygfx"), Some(&0));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn importing_over_a_profile_replaces_its_separators_and_priorities()
    {
        // `--force` replaced the profile json but kept the old profile's
        // priority overrides, and its separators when the bundle had none,
        // so the imported profile ran with another profile's IgnoreMods and
        // showed its separators over a different mod list.
        let root = bundle_root("replace-companions");
        let state = state_directory(&root);
        write_empty_profile(&root, "source");
        write_empty_profile(&root, "target");
        write_modloader_overrides(&state, "target", &BTreeMap::from([("skygfx".to_string(), 0)]))
            .fixture("write overrides");
        write_separators(
            &state,
            "target",
            &[Separator {
                id: "sep-1".to_string(),
                name: "Old".to_string(),
                position: 0,
            }],
        )
        .fixture("write separators");

        let export = export_profile_bundle(&root, "source", None).fixture("export");
        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("target"),
        force: true,
        activate: false,
    })
            .fixture("import");

        assert!(read_modloader_overrides(&state, "target").is_empty(), "no stale overrides");
        assert!(read_separators(&state, "target").is_empty(), "no stale separators");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_older_bundle_without_priorities_keeps_the_profiles_own()
    {
        // A bundle written before bundles carried priority overrides says
        // nothing about them. Restoring such a pre-update snapshot over its
        // own profile must not take the overrides away.
        let root = bundle_root("older-bundle");
        let state = state_directory(&root);
        write_empty_profile(&root, "portable");
        write_modloader_overrides(&state, "portable", &BTreeMap::from([("skygfx".to_string(), 0)]))
            .fixture("write overrides");
        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        let mut bundle: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&export.path).fixture("read bundle")).fixture("parse bundle");
        bundle
            .as_object_mut()
            .fixture("bundle object")
            .remove("modloader_priority");
        fs::write(&export.path, bundle.to_string()).fixture("write older bundle");

        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("portable"),
        force: true,
        activate: false,
    })
            .fixture("import");

        assert_eq!(read_modloader_overrides(&state, "portable").get("skygfx"), Some(&0));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_imported_bundle_never_carries_its_exporters_online_consent()
    {
        // Running a modded game online is a risk only its owner can accept.
        // The bundle carried the exporter's acceptance, so a shared profile
        // launched online with mods without its new owner ever being asked.
        let root = bundle_root("online-consent");
        write_empty_profile(&root, "portable");
        crate::workspace::set_profile_online_risk_acknowledged(&root, "portable", ProfileModActivation::Enabled)
            .fixture("acknowledge");
        let export = export_profile_bundle(&root, "portable", None).fixture("export");

        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("shared"),
        force: false,
        activate: false,
    })
            .fixture("import");
        assert!(
            !crate::workspace::is_profile_online_risk_acknowledged(&root, "shared"),
            "the importer has not accepted the risk"
        );

        // Restoring the owner's own pre-update snapshot keeps their consent.
        import_profile_bundle_keeping(
            &root,
            ProfileBundleRequest {
                bundle_path: Path::new(&export.path),
                name_override: Some("portable"),
                force: true,
                activate: false,
            },
            &BTreeSet::new(),
        )
        .fixture("restore snapshot");
        assert!(crate::workspace::is_profile_online_risk_acknowledged(&root, "portable"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// The round-trip probe's import and the `source_root` it wrote.
    struct RoundTripProbe
    {
        import: ProfileBundleImport,
        source_root: Option<String>,
    }

    /// Export a profile holding one mod `probe` whose config names `package`
    /// and `source_root`, remove both, import the bundle again, and return the
    /// import with the `source_root` it wrote.
    fn round_trip_probe(
        root: &Path,
        package: &Path,
        source_root: &Path,
        imported_as: &str,
    ) -> RoundTripProbe
    {
        let state = state_directory(root);
        let config_path = state.join("mods").join("probe").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config dir")).fixture("create fixture");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": "probe",
                "package": package,
                "source_root": source_root,
                "enabled": true,
                "install_roots": [{"source": ".", "target": "CLEO", "kind": "cleo"}],
            })
            .to_string(),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "portable".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "probe".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path.clone(),
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(root, &profile).fixture("write profile");
        let export = export_profile_bundle(root, "portable", None).fixture("export");
        fs::remove_file(state.join("profiles").join("portable.json")).fixture("remove profile");
        fs::remove_file(&config_path).fixture("remove config");

        let import = import_profile_bundle(BundleImportRequest {
        game_root: root,
        bundle_path: Path::new(&export.path),
        name_override: Some(imported_as),
        force: false,
        activate: false,
    })
            .fixture("import");
        let written: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&config_path).fixture("read config")).fixture("parse config");
        let source_root = written
            .get("source_root")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        return RoundTripProbe { import, source_root };
    }

    #[test]
    fn a_library_mod_without_its_source_is_reported_missing_not_bound_elsewhere()
    {
        // A library mod whose extracted source is gone was bound to whatever
        // its config named that still existed: its download archive, which a
        // run cannot read as a folder, or another install's library, which
        // that install's updates and removals then changed under this one.
        let root = bundle_root("missing-source");
        let archive = root.join("downloads").join("SkyGfx.zip");
        fs::create_dir_all(archive.parent().fixture("downloads")).fixture("create downloads");
        fs::write(&archive, b"zip").fixture("write archive");
        let gone = state_directory(&root).join("library").join("probe").join("source");
        let probe = round_trip_probe(&root, &archive, &gone, "from-archive");
        assert_eq!(probe.import.missing_library, vec!["probe".to_string()], "the archive");
        assert_eq!(probe.import.in_place_sources, 0);
        assert_ne!(
            probe.source_root.as_deref(),
            Some(archive.display().to_string().as_str())
        );

        let other_library = root
            .join("other-install")
            .join(".sa-mod-manager")
            .join("library")
            .join("probe")
            .join("source");
        fs::create_dir_all(&other_library).fixture("create the other install's library");
        let probe = round_trip_probe(&root, &archive, &other_library, "from-other-library");
        assert_eq!(
            probe.import.missing_library,
            vec!["probe".to_string()],
            "another install's library"
        );
        assert_eq!(probe.import.in_place_sources, 0);
        assert_ne!(
            probe.source_root.as_deref(),
            Some(other_library.display().to_string().as_str())
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    #[test]
    fn a_bundle_is_named_by_the_profile_it_was_exported_from()
    {
        // A profile is identified by its file. One copied in Explorer keeps
        // the original's name inside, and the bundle carried that name, so
        // importing the copy's bundle collided with, or with --force
        // overwrote, the original profile.
        let root = bundle_root("named-by-file");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        for file in a_bundle_is_named_by_the_profile_it_was_exported_from_cases()
        {
            fs::write(profiles.join(file), r#"{"version":1,"name":"original","mods":[]}"#)
                .fixture("write profile");
        }
        let export = export_profile_bundle(&root, "copy", None).fixture("export");
        fs::remove_file(profiles.join("copy.json")).fixture("remove the copy");

        let import = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: None,
        force: false,
        activate: false,
    })
            .fixture("the copy imports as itself");

        assert_eq!(import.profile, "copy");
        assert_eq!(
            fs::read_to_string(profiles.join("original.json")).fixture("read original"),
            r#"{"version":1,"name":"original","mods":[]}"#,
            "the original is untouched"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_bundle_is_named_by_the_profile_it_was_exported_from`, declared apart from the logic that reads them.
    fn a_bundle_is_named_by_the_profile_it_was_exported_from_cases() -> Vec<&'static str>
    {
        return vec!["original.json", "copy.json"];
    }


    #[test]
    fn a_bundle_keeps_every_entry_the_profile_deploys()
    {
        // The profile reader gives an entry without `config` its default
        // mods/<id>/mod.json and the run deploys an entry whose id differs in
        // case from its config's. The bundle dropped both, and an update
        // rollback restores the profile through a bundle, so it deleted them.
        let root = bundle_root("entries");
        let state = state_directory(&root);
        for id in a_bundle_keeps_every_entry_the_profile_deploys_cases()
        {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
            fs::write(
                &config,
                format!(r#"{{"version":1,"id":"{id}","package":"x","enabled":true,"install_roots":[]}}"#),
            )
            .fixture("write config");
        }
        fs::create_dir_all(state.join("profiles")).fixture("create profiles");
        fs::write(
            state.join("profiles").join("portable.json"),
            serde_json::json!({
                "version": 1,
                "name": "portable",
                "mods": [
                    {"id": "probe", "enabled": true, "load_order": 0},
                    {
                        "id": "SkyGfx",
                        "enabled": true,
                        "load_order": 1,
                        "config": state.join("mods").join("skygfx").join("mod.json"),
                    },
                ],
            })
            .to_string(),
        )
        .fixture("write profile");

        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("restored"),
        force: false,
        activate: false,
    })
            .fixture("import");

        let restored = load_profile_for_edit(&root, "restored").fixture("read profile");
        let mut ids: Vec<String> = restored.mods.iter().map(|entry| entry.id.to_ascii_lowercase()).collect();
        ids.sort();
        assert_eq!(ids, vec!["probe".to_string(), "skygfx".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_bundle_keeps_every_entry_the_profile_deploys`, declared apart from the logic that reads them.
    fn a_bundle_keeps_every_entry_the_profile_deploys_cases() -> Vec<&'static str>
    {
        return vec!["probe", "skygfx"];
    }
    #[test]
    fn a_shared_bundle_cannot_choose_a_program_outside_the_game_to_launch()
    {
        // Which program Play starts is the owner's decision. A shared bundle
        // carried its exporter's launcher, and the launcher may be any
        // absolute path (or a relative one climbing out with `..`), so a
        // bundle naming a shell with arguments ran a command on the
        // importer's machine the first time they pressed Play.
        let root = bundle_root("shared-launcher");
        write_empty_profile(&root, "portable");
        let outside = std::env::current_exe().fixture("an executable outside the game folder");
        let share = |launcher: &str, name: &str| {
            crate::workspace::set_profile_launch_executable(&root, "portable", Some(launcher.to_string()))
                .fixture("set launcher");
            let export = export_profile_bundle(&root, "portable", None).fixture("export");
            let imported = import_profile_bundle(BundleImportRequest {
                game_root: &root,
                bundle_path: Path::new(&export.path),
                name_override: Some(name),
                force: false,
                activate: false,
            })
            .fixture("import");
            let kept = crate::workspace::profile_launch_executable(&root, name).fixture("read launcher");
            return (imported, kept, export.path);
        };

        let outside_text = outside.display().to_string();
        for (launcher, name) in shared_launcher_cases(&outside_text)
        {
            let (imported, kept, _) = share(launcher, name);
            assert_eq!(kept, None, "{launcher} is not carried into the importer's profile");
            assert_eq!(imported.dropped_launcher.as_deref(), Some(launcher), "the import names what it dropped");
        }

        let (imported, kept, _) = share("launcher/play.exe", "inside");
        assert_eq!(kept.as_deref(), Some("launcher/play.exe"), "one of the game's own programs travels");
        assert_eq!(imported.dropped_launcher, None);

        // Restoring the owner's own snapshot keeps their own choice.
        let (_, _, snapshot) = share(&outside_text, "absolute-again");
        import_profile_bundle_keeping(
            &root,
            ProfileBundleRequest {
                bundle_path: Path::new(&snapshot),
                name_override: Some("portable"),
                force: true,
                activate: false,
            },
            &BTreeSet::new(),
        )
        .fixture("restore snapshot");
        assert_eq!(
            crate::workspace::profile_launch_executable(&root, "portable").fixture("read launcher"),
            Some(outside_text.clone())
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

/// How many launcher spellings the fixture tries.
const SHARED_LAUNCHER_COUNT: usize = 2;

/// The launcher values the bundle fixture tries: an absolute outside path and
/// one that climbs out of the game folder.
fn shared_launcher_cases(outside: &str) -> [(&str, &'static str); SHARED_LAUNCHER_COUNT]
{
    return [(outside, "absolute"), ("../../outside.exe", "climbing")];
}
    const SAVE_RETENTION: usize = 3;
    #[test]
    fn a_shared_bundle_does_not_carry_its_exporters_save_folders()
    {
        // A profile's save policy can name the folder its saves are read from
        // and the folder its snapshots go to: paths on the exporter's
        // machine. A shared bundle carried both, so the importer's runs
        // snapshotted the exporter's save folder, not their own (which went
        // without a backup), and wrote snapshots wherever the exporter kept
        // theirs.
        let root = bundle_root("shared-save-folders");
        write_empty_profile(&root, "portable");
        let exporter = root.join("exporter");
        crate::workspace::set_profile_save_policy(
            &root,
            "portable",
            &crate::workspace::SavePolicyOverrides {
                mode: Some(SaveBackupMode::Snapshot),
                save_root: Some(exporter.join("GTA San Andreas User Files")),
                backup_dir: Some(exporter.join("save backups")),
                retention: Some(SAVE_RETENTION),
            },
        )
        .fixture("set the save policy");
        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        let saved_policy = |name: &str| {
            let path = state_directory(&root).join("profiles").join(format!("{name}.json"));
            let profile = read_profile_json(&path).fixture("read the profile");
            return profile.extra.get("save_policy").cloned().unwrap_or_default();
        };

        let imported = import_profile_bundle(BundleImportRequest {
            game_root: &root,
            bundle_path: Path::new(&export.path),
            name_override: Some("shared"),
            force: false,
            activate: false,
        })
        .fixture("import");
        // literal: allow: the fixture value is the specimen under judgment
        assert_eq!(imported.dropped_save_folders.len(), 2, "the import names what it dropped");

        let shared = saved_policy("shared");
        assert!(shared.get("save_root").is_none(), "the exporter's save folder stays theirs: {shared}");
        assert!(shared.get("backup_dir").is_none(), "the exporter's snapshot folder stays theirs: {shared}");
        assert_eq!(shared.get("mode").and_then(serde_json::Value::as_str), Some("snapshot"), "{shared}");
        assert_eq!(
            shared.get("retention").and_then(serde_json::Value::as_u64),
            u64::try_from(SAVE_RETENTION).ok(),
            "{shared}"
        );

        // Restoring the owner's own snapshot keeps their own folders.
        import_profile_bundle_keeping(
            &root,
            ProfileBundleRequest {
                bundle_path: Path::new(&export.path),
                name_override: Some("restored"),
                force: false,
                activate: false,
            },
            &BTreeSet::new(),
        )
        .fixture("restore snapshot");
        let restored = saved_policy("restored");
        assert!(restored.get("save_root").is_some(), "{restored}");
        assert!(restored.get("backup_dir").is_some(), "{restored}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_bundle_from_another_game_is_refused()
    {
        // A bundle did not say which game it came from. A San Andreas
        // profile imported into a GTA V folder without a word, its mods'
        // modloader/ and CLEO targets bound for a game that reads neither.
        let root = bundle_root("other-game");
        let san_andreas = root.join("sa");
        let gta_v = root.join("gtav");
        fs::create_dir_all(&san_andreas).fixture("create sa");
        fs::create_dir_all(&gta_v).fixture("create gta v");
        fs::write(san_andreas.join("gta_sa.exe"), b"exe").fixture("write sa exe");
        fs::write(gta_v.join("GTA5.exe"), b"exe").fixture("write gta v exe");
        write_empty_profile(&san_andreas, "cars");
        let export = export_profile_bundle(&san_andreas, "cars", None).fixture("export");
        let request = |game_root| BundleImportRequest {
            game_root,
            bundle_path: Path::new(&export.path),
            name_override: None,
            force: false,
            activate: false,
        };

        let refused = import_profile_bundle(request(&gta_v));

        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("GTA San Andreas"), "the refusal names the bundle's game: {message}");
        assert!(!state_directory(&gta_v).join("profiles").join("cars.json").exists());
        let same_game = BundleImportRequest { name_override: Some("cars-copy"), ..request(&san_andreas) };
        import_profile_bundle(same_game).fixture("the same game imports it");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
