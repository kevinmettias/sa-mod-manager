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
