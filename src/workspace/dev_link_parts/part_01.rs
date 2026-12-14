/// A clashing linked-folder name is first suffixed with this number.
const FIRST_SUFFIX: usize = 2;
use crate::prelude::{
    AppError, BTreeMap, ProfileJson, add_mod_to_profile_json, collect_files_recursive,
    normalize_path, read_profile_json, safe_name, state_directory, unix_now, write_text_atomic,
};

use super::profiles::{load_profile_for_edit, write_profile_json};
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
pub(crate) struct DevLinkRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile: &'a str,
    /// The working folder developers edit in place.
    pub(crate) source: &'a Path,
    /// Game-relative destination for the folder's contents.
    pub(crate) target: &'a str,
    /// Optional package id; the folder name is used otherwise.
    pub(crate) id: Option<&'a str>,
    /// Optional subfolder of `source` that becomes the install root (`.` by
    /// default).
    pub(crate) source_subpath: Option<&'a str>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DevLinkReport
{
    pub(crate) id: String,
    pub(crate) profile: String,
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    pub(crate) config: String,
    pub(crate) manifest: String,
}

/// Register a working folder as an in-place local package and add it to a
/// profile: the manager copies from it on every run, so edits are picked up
/// without re-importing and nothing is duplicated into the library.
pub(crate) fn link_dev_folder(request: DevLinkRequest<'_>) -> Result<DevLinkReport, AppError>
{
    // Linking writes a mod config and a profile entry: never under a live run.
    // Held here, so every caller (the command line and the UI alike) waits.
    let _run_lock = crate::planning::acquire_run_lock(request.game_root)?;
    // Recorded absolute: a relative path would resolve against the current
    // folder of whatever process deploys the link later (the UI, the shim).
    let source_path = std::path::absolute(request.source).map_err(|err| {
        AppError::Usage(format!("resolve dev source {}: {err}", request.source.display()))
    })?;
    let source_path = source_path.as_path();
    if !source_path.is_dir()
    {
        return Err(AppError::Usage(format!(
            "dev source {} is not a folder",
            source_path.display()
        )));
    }
    refuse_game_as_dev_source(source_path, request.game_root)?;
    let target = super::profiles::deployable_root_target(request.game_root, request.target)?;
    let source_subpath = relative_source_subpath(request.source_subpath.unwrap_or("."))?;
    let name = request
        .id
        .map(str::to_string)
        .or_else(|| {
            request
                .source
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "dev".to_string());
    let state = state_directory(request.game_root);
    let base = safe_name(&name);
    let taken = |candidate: &str| {
        state.join("mods").join(candidate).exists()
            || state.join("local-packages").join(candidate).exists()
    };
    let mut id = base.clone();
    let mut suffix = FIRST_SUFFIX;
    while taken(&id)
    {
        id = format!("{base}_{suffix}");
        suffix += 1;
    }
    let files = collect_files_recursive(source_path)?
        .iter()
        .filter(|file| file.is_file())
        .count();
    let bytes: u64 = collect_files_recursive(source_path)?
        .iter()
        .filter_map(|file| fs::metadata(file).ok())
        .map(|metadata| metadata.len())
        .sum();
    let manifest_dir = state.join("local-packages").join(&id);
    fs::create_dir_all(&manifest_dir)?;
    let fingerprints = folder_fingerprints(source_path);
    let manifest = serde_json::json!({
        "version": 1,
        "id": id,
        "name": name,
        "source": source_path.display().to_string(),
        "target": target.clone(),
        "kind": "dev",
        "files": files,
        "bytes": bytes,
        "fingerprints": fingerprints,
        "created_unix": unix_now(),
    });
    let manifest_path = manifest_dir.join("manifest.json");
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize dev manifest: {err}")))?;
    write_text_atomic(&manifest_path, &format!("{text}\n"))?;
    let config_dir = state.join("mods").join(&id);
    fs::create_dir_all(&config_dir)?;
    let config = serde_json::json!({
        "version": 1,
        "id": id,
        "name": name,
        "package": source_path.display().to_string(),
        "source_root": source_path.display().to_string(),
        "enabled": true,
        "shape": "mixed",
        "review": "auto",
        "install_roots": [{
            "source": source_subpath,
            "target": target.clone(),
            "kind": "direct_managed",
            "enabled": true,
            "optional": false,
        }],
    });
    let config_path = config_dir.join("mod.json");
    let text = serde_json::to_string_pretty(&config)
        .map_err(|err| AppError::Tool(format!("serialize dev config: {err}")))?;
    write_text_atomic(&config_path, &format!("{text}\n"))?;
    add_mod_to_profile_json(request.game_root, request.profile, &config_path)?;
    return Ok(DevLinkReport {
        id,
        profile: request.profile.to_string(),
        source: source_path.display().to_string(),
        target: target.clone(),
        files,
        bytes,
        config: config_path.display().to_string(),
        manifest: manifest_path.display().to_string(),
    });
}

/// Refuse a dev source a run must never copy from: the game folder, or a
/// folder that holds it (a run would copy the whole game into it, the
/// manager's journals and backups included), or a folder of the manager's own
/// state.
fn refuse_game_as_dev_source(source: &Path, game_root: &Path) -> Result<(), AppError>
{
    let game = std::path::absolute(game_root).unwrap_or_else(|_| game_root.to_path_buf());
    let state = state_directory(&game);
    let key = |path: &Path| path.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    let holds_game = key(source) == key(&game) || super::integrity::is_inside_folder(&game, source);
    if holds_game
    {
        return Err(AppError::Usage(format!(
            "dev source {} is the game folder or holds it; a run would copy the game into itself. Link the mod's own working folder",
            source.display()
        )));
    }
    let in_state = key(source) == key(&state) || super::integrity::is_inside_folder(source, &state);
    if in_state
    {
        return Err(AppError::Usage(format!(
            "dev source {} is in the manager's own state folder; link the mod's own working folder",
            source.display()
        )));
    }
    return Ok(());
}

fn relative_source_subpath(value: &str) -> Result<String, AppError>
{
    let normalized = normalize_path(value);
    if normalized.is_empty()
    {
        return Ok(".".to_string());
    }
    if normalized.split('/').any(|part| part == "..")
    {
        return Err(AppError::Usage(format!(
            "dev source subpath `{value}` escapes the working folder"
        )));
    }
    return Ok(normalized);
}

/// One registered in-place package — a `dev-link` working folder or an adopted
/// live folder — with its current state, for the development loop's inventory.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct LocalPackageStatus
{
    pub(crate) id: String,
    /// `dev` for a working folder, `adopt` for a live folder adopted in place.
    pub(crate) kind: String,
    pub(crate) source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) target: Option<String>,
    pub(crate) source_exists: bool,
    /// Counts recorded at link/adopt time.
    pub(crate) recorded_files: usize,
    pub(crate) recorded_bytes: u64,
    /// Counts now, so a working folder edited since the link shows the drift.
    pub(crate) current_files: usize,
    pub(crate) current_bytes: u64,
    /// File-level difference from the fingerprints recorded at link time, when
    /// the manifest has them and the source still exists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) drift: Option<LocalPackageDrift>,
    pub(crate) in_profile: bool,
    pub(crate) enabled: bool,
}

/// File names that changed, appeared or vanished since the link was recorded.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct LocalPackageDrift
{
    pub(crate) changed: Vec<String>,
    pub(crate) added: Vec<String>,
    pub(crate) removed: Vec<String>,
}

pub(crate) fn collect_local_packages(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<LocalPackageStatus>, AppError>
{
    let state = state_directory(game_root);
    let profile = read_profile_json(&state.join("profiles").join(format!("{profile_name}.json")))?;
    let mut statuses = Vec::new();
    let Ok(entries) = fs::read_dir(state.join("local-packages")) else {
        return Ok(statuses);
    };
    for entry in entries
    {
        let Ok(entry) = entry else {
            continue;
        };
        let manifest_path = entry.path().join("manifest.json");
        let Ok(text) = fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let local_package_status_value = local_package_status(&manifest, &state, &profile);
        statuses.push(local_package_status_value);
    }
    statuses.sort_by(|left, right| left.id.cmp(&right.id));
    return Ok(statuses);
}

fn local_package_status(
    manifest: &serde_json::Value,
    state: &Path,
    profile: &ProfileJson,
) -> LocalPackageStatus
{
    let id = manifest_string_field(manifest, "id");
    let source = manifest_string_field(manifest, "source");
    // A dev link records its target; an adopted live folder keeps it in the
    // mod config's first install root instead.
    let target = manifest
        .get("target")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .or_else(|| config_install_target(state, &id));
    let kind = manifest
        .get("kind")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("adopt")
        .to_string();
    let source_path = Path::new(&source);
    let source_exists = source_path.is_dir();
    let totals = folder_file_totals(source_path);
    let current_files = totals.files;
    let current_bytes = totals.bytes;
    let drift = if source_exists
    {
        manifest
            .get("fingerprints")
            .and_then(serde_json::Value::as_object)
            .map(|recorded| {
                let recorded: BTreeMap<String, String> = recorded
                    .iter()
                    .filter_map(|(path, value)| {
                        value
                            .as_str()
                            .map(|value| (path.clone(), value.to_string()))
                    })
                    .collect();
                return fingerprint_drift(&recorded, &folder_fingerprints(source_path));
            })
    }
    else
    {
        None
    };
    let entry = profile.mods.iter().find(|entry| entry.id == id);
    return LocalPackageStatus {
        id,
        kind,
        source,
        target,
        source_exists,
        recorded_files: manifest
            .get("files")
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or(0),
        recorded_bytes: manifest
            .get("bytes")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0),
        current_files,
        current_bytes,
        drift,
        in_profile: entry.is_some(),
        enabled: entry.map(|entry| entry.enabled).unwrap_or(false),
    };
}

fn manifest_string_field(manifest: &serde_json::Value, key: &str) -> String
{
    return manifest
        .get(key)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
}

fn config_install_target(state: &Path, id: &str) -> Option<String>
{
    let path = state.join("mods").join(id).join("mod.json");
    let text = fs::read_to_string(path).ok()?;
    let document: serde_json::Value = serde_json::from_str(&text).ok()?;
    return document
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .and_then(|roots| roots.first())
        .and_then(|root| root.get("target"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}

fn folder_file_totals(path: &Path) -> FolderFileTotals
{
    if !path.is_dir()
    {
        return FolderFileTotals { files: 0, bytes: 0 };
    }
    let Ok(files) = collect_files_recursive(path) else {
        return FolderFileTotals { files: 0, bytes: 0 };
    };
    let mut count = 0usize;
    let mut bytes = 0u64;
    for file in files.iter().filter(|file| file.is_file())
    {
        count += 1;
        bytes += fs::metadata(file)
            .map(|metadata| metadata.len())
            .unwrap_or(0);
    }
    return FolderFileTotals { files: count, bytes };
}

fn fingerprint_drift(
    recorded: &BTreeMap<String, String>,
    current: &BTreeMap<String, String>,
) -> LocalPackageDrift
{
    let mut changed = Vec::new();
    let mut added = Vec::new();
    let mut removed = Vec::new();
    for (path, fingerprint) in current
    {
        match recorded.get(path)
        {
            Some(previous) if previous == fingerprint =>
            {}
            Some(_) => changed.push(path.clone()),
            None => added.push(path.clone()),
        }
    }
    for path in recorded.keys()
    {
        if !current.contains_key(path)
        {
            removed.push(path.clone());
        }
    }
    return LocalPackageDrift {
        changed,
        added,
        removed,
    };
}

struct FolderFileTotals
{
    files: usize,
    bytes: u64,
}

/// Cheap per-file fingerprint: size and modification time. A dev working folder
/// does not need content hashes for a change overview; the copy engine still
/// compares bytes when it deploys.
fn folder_fingerprints(path: &Path) -> BTreeMap<String, String>
{
    let Ok(files) = collect_files_recursive(path) else
    {
        return BTreeMap::new();
    };
    let mut fingerprints = BTreeMap::new();
    for file in files.iter().filter(|file| file.is_file())
    {
        let Ok(relative) = file.strip_prefix(path) else
        {
            continue;
        };
        let name = relative.to_string_lossy().replace('\\', "/");
        let Ok(metadata) = fs::metadata(file) else
        {
            continue;
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        fingerprints.insert(name, format!("{}:{modified}", metadata.len()));
    }
    return fingerprints;
}
