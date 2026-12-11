/// A clashing linked-folder name is first suffixed with this number.
const FIRST_SUFFIX: usize = 2;
use crate::prelude::{
    AppError, BTreeMap, ProfileJson, add_mod_to_profile_json, collect_files_recursive,
    normalize_path, read_profile_json, safe_name, state_directory, unix_now, write_text_atomic,
};
use crate::workspace::compose::relative_target_path;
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

/// Register a working folder as an in-place local package and add it to a
/// profile: the manager copies from it on every run, so edits are picked up
/// without re-importing and nothing is duplicated into the library.
pub(crate) fn link_dev_folder(request: DevLinkRequest<'_>) -> Result<DevLinkReport, AppError>
{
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
    relative_target_path(request.target)?;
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
        "target": normalize_path(request.target),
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
            "target": normalize_path(request.target),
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
        target: normalize_path(request.target),
        files,
        bytes,
        config: config_path.display().to_string(),
        manifest: manifest_path.display().to_string(),
    });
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

fn manifest_string_field(manifest: &serde_json::Value, key: &str) -> String
{
    return manifest
        .get(key)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_string();
}

struct FolderFileTotals
{
    files: usize,
    bytes: u64,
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

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the linked folder under judgment is what these name.
    const SAMPLE_LOAD_ORDER: i32 = 10;
    const SAMPLE_BYTES: u64 = 3;
    const SAMPLE_FILE_COUNT: usize = 2;
    const SAMPLE_TOTAL_BYTES: u64 = 6;
    use std::env;
    use std::path::PathBuf;

    fn unlink_fixture(name: &str) -> (PathBuf, PathBuf)
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-dev-unlink-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).expect("clear fixture");
        }
        let state = state_directory(&root);
        let source = root.join("DevSource");
        fs::create_dir_all(&source).expect("create source");
        fs::write(source.join("a.cfg"), b"dev").expect("write source");
        fs::create_dir_all(state.join("local-packages").join("dev1")).expect("package dir");
        fs::write(
            state.join("local-packages").join("dev1").join("manifest.json"),
            serde_json::json!({
                "version": 1,
                "id": "dev1",
                "name": "DevSource",
                "source": source.display().to_string(),
                "target": "modloader/DevSource",
            })
            .to_string(),
        )
        .expect("write manifest");
        fs::create_dir_all(state.join("mods").join("dev1")).expect("config dir");
        fs::write(
            state.join("mods").join("dev1").join("mod.json"),
            serde_json::json!({
                "version": 1,
                "id": "dev1",
                "package": "x",
                "enabled": true,
                "install_roots": [{
                    "source": ".",
                    "target": "modloader/DevSource",
                    "kind": "modloader",
                    "enabled": true,
                    "optional": false,
                }],
            })
            .to_string(),
        )
        .expect("write config");
        for profile in ["p1", "p2"]
        {
            fs::create_dir_all(state.join("profiles")).expect("profiles");
            fs::write(
                state.join("profiles").join(format!("{profile}.json")),
                serde_json::json!({
                    "version": 1,
                    "name": profile,
                    "mods": [{"id": "dev1", "enabled": true, "load_order": 0, "config": "dev1"}],
                })
                .to_string(),
            )
            .expect("write profile");
        }
        return (root, source);
    }

    #[test]
    fn unlink_removes_the_package_config_and_every_profile_membership()
    {
        let (root, source) = unlink_fixture("full");
        let state = state_directory(&root);
        let report = unlink_dev_package(&root, "dev1", None).expect("unlink");
        assert!(report.package_removed);
        assert_eq!(report.profiles, vec!["p1".to_string(), "p2".to_string()]);
        assert!(!state.join("local-packages").join("dev1").exists());
        assert!(!state.join("mods").join("dev1").exists());
        assert!(source.is_dir(), "the developer's folder is never touched");
        assert!(
            load_profile_for_edit(&root, "p1")
                .expect("read profile")
                .mods
                .is_empty()
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn unlink_refuses_an_imported_mod_that_is_not_a_local_package()
    {
        // Nothing checked the id named a linked local package, so
        // `dev-unlink plain` dropped an ordinary imported mod from every
        // profile and trashed its config, orphaning its library copy.
        let (root, _source) = unlink_fixture("imported");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("plain")).expect("config dir");
        fs::write(
            state.join("mods").join("plain").join("mod.json"),
            r#"{"version":1,"id":"plain","package":"plain.zip","enabled":true,"install_roots":[]}"#,
        )
        .expect("write config");
        let mut profile = load_profile_for_edit(&root, "p1").expect("read p1");
        profile.mods.push(crate::prelude::ProfileModEntry {
            id: "plain".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: state.join("mods").join("plain").join("mod.json"),
            ..Default::default()
        });
        write_profile_json(&root, &profile).expect("write p1");

        let refused = unlink_dev_package(&root, "plain", None);

        assert!(refused.is_err(), "an imported mod is not unlinked");
        assert!(state.join("mods").join("plain").join("mod.json").is_file());
        assert!(
            load_profile_for_edit(&root, "p1")
                .expect("read p1")
                .mods
                .iter()
                .any(|entry| entry.id == "plain"),
            "its profile membership stays"
        );
        assert!(unlink_dev_package(&root, "plain", Some("p1")).is_err());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn profile_scoped_unlink_keeps_the_package_for_other_profiles()
    {
        let (root, _source) = unlink_fixture("scoped");
        let state = state_directory(&root);
        let report = unlink_dev_package(&root, "dev1", Some("p1")).expect("unlink");
        assert!(!report.package_removed);
        assert_eq!(report.profiles, vec!["p1".to_string()]);
        assert!(state.join("local-packages").join("dev1").is_dir());
        assert!(state.join("mods").join("dev1").is_dir());
        assert!(
            load_profile_for_edit(&root, "p1")
                .expect("read p1")
                .mods
                .is_empty()
        );
        assert_eq!(
            load_profile_for_edit(&root, "p2")
                .expect("read p2")
                .mods
                .len(),
            1,
            "the other profile keeps its membership"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn local_package_status_reports_drift_profile_state_and_missing_sources()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-dev-status-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).expect("clear fixture");
        }
        let state = state_directory(&root);
        let source = root.join("MyDevMod");
        fs::create_dir_all(&source).expect("create source");
        fs::write(source.join("a.cfg"), b"abc").expect("write source");
        fs::write(source.join("b.cfg"), b"def").expect("write source");
        let packages = state.join("local-packages");
        fs::create_dir_all(packages.join("mymod")).expect("create manifest dir");
        fs::write(
            packages.join("mymod").join("manifest.json"),
            serde_json::json!({
                "version": 1,
                "id": "mymod",
                "name": "MyDevMod",
                "source": source.display().to_string(),
                "target": "modloader/MyDevMod",
                "kind": "dev",
                "files": 1,
                "bytes": SAMPLE_BYTES,
                "created_unix": 1,
            })
            .to_string(),
        )
        .expect("write manifest");
        fs::create_dir_all(packages.join("gone")).expect("create manifest dir");
        fs::write(
            packages.join("gone").join("manifest.json"),
            serde_json::json!({
                "version": 1,
                "id": "gone",
                "name": "gone",
                "source": root.join("absent").display().to_string(),
            })
            .to_string(),
        )
        .expect("write manifest");
        let gone_config = state.join("mods").join("gone");
        fs::create_dir_all(&gone_config).expect("create config dir");
        fs::write(
            gone_config.join("mod.json"),
            serde_json::json!({
                "version": 1,
                "id": "gone",
                "package": "x",
                "enabled": false,
                "install_roots": [{
                    "source": ".",
                    "target": "modloader/Gone",
                    "kind": "modloader",
                    "enabled": true,
                    "optional": false,
                }],
            })
            .to_string(),
        )
        .expect("write config");
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create profiles");
        fs::write(
            profiles.join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": [{"id": "mymod", "enabled": true, "load_order": 0, "config": "x.json"}],
            })
            .to_string(),
        )
        .expect("write profile");

        let statuses = collect_local_packages(&root, "p").expect("collect local packages");
        assert_eq!(statuses.len(), SAMPLE_FILE_COUNT);
        let linked = statuses.iter().find(|status| status.id == "mymod").expect("linked");
        assert_eq!(linked.kind, "dev");
        assert_eq!(linked.target.as_deref(), Some("modloader/MyDevMod"));
        assert!(linked.source_exists);
        assert_eq!(linked.recorded_files, 1);
        assert_eq!(linked.current_files, SAMPLE_FILE_COUNT);
        assert_eq!(linked.current_bytes, SAMPLE_TOTAL_BYTES);
        assert!(linked.in_profile);
        assert!(linked.enabled);

        let missing = statuses.iter().find(|status| status.id == "gone").expect("gone");
        assert_eq!(missing.kind, "adopt");
        assert_eq!(missing.target.as_deref(), Some("modloader/Gone"));
        assert!(!missing.source_exists);
        assert_eq!(missing.current_files, 0);
        assert!(!missing.in_profile);
        assert!(!missing.enabled);
        assert!(
            linked.drift.is_none(),
            "a manifest without fingerprints cannot claim a file-level diff"
        );
        refresh_local_package(&root, "mymod").expect("refresh baseline");
        let refreshed = collect_local_packages(&root, "p").expect("collect after refresh");
        let linked = refreshed
            .iter()
            .find(|status| status.id == "mymod")
            .expect("linked");
        assert_eq!(linked.recorded_files, SAMPLE_FILE_COUNT, "refresh records the current counts");
        assert!(
            linked
                .drift
                .as_ref()
                .is_some_and(|drift| drift.changed.is_empty()
                    && drift.added.is_empty()
                    && drift.removed.is_empty()),
            "refresh makes the current files the baseline"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_relative_dev_source_is_recorded_as_an_absolute_path()
    {
        // The source was recorded as typed. A relative path then resolved
        // against the current folder of whatever process deployed it later
        // (the UI, the Steam shim, another shell), so the dev mod silently
        // went missing from runs.
        let stamp = format!("{}-{}", std::process::id(), unix_now());
        let top = PathBuf::from("target").join(format!("dev-link-relative-{stamp}"));
        let relative = top.join("MyMod");
        fs::create_dir_all(relative.join("scripts")).expect("create source");
        fs::write(relative.join("scripts").join("a.cs"), b"abc").expect("write source");
        let root = env::temp_dir().join(format!("sa-mod-manager-dev-relative-{stamp}"));

        let report = link_dev_folder(DevLinkRequest {
            game_root: &root,
            profile: "dev",
            source: &relative,
            target: "CLEO",
            id: None,
            source_subpath: None,
        })
        .expect("link dev folder");

        assert!(Path::new(&report.source).is_absolute(), "{}", report.source);
        let config = crate::prelude::read_mod_config_json(
            &state_directory(&root).join("mods").join(&report.id).join("mod.json"),
        )
        .expect("read config");
        assert!(
            config.source_root.as_ref().is_some_and(|source| source.is_absolute()),
            "{:?}",
            config.source_root
        );
        fs::remove_dir_all(&root).expect("remove fixture");
        fs::remove_dir_all(&top).expect("remove source fixture");
    }

    #[test]
    fn dev_link_fingerprints_report_file_drift()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-dev-drift-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join("MyDevMod");
        fs::create_dir_all(source.join("scripts")).expect("create source");
        fs::write(source.join("scripts").join("a.cs"), b"abc").expect("write source");
        fs::write(source.join("scripts").join("b.cs"), b"def").expect("write source");

        let report = link_dev_folder(DevLinkRequest {
            game_root: &root,
            profile: "dev",
            source: &source,
            target: "CLEO",
            id: Some("mymod"),
            source_subpath: None,
        })
        .expect("link dev folder");
        assert_eq!(report.files, SAMPLE_FILE_COUNT);

        let statuses = collect_local_packages(&root, "dev").expect("collect");
        let status = statuses
            .iter()
            .find(|status| status.id == "mymod")
            .expect("linked package");
        let drift = status.drift.as_ref().expect("fingerprints are recorded");
        assert!(
            drift.changed.is_empty() && drift.added.is_empty() && drift.removed.is_empty(),
            "a just-linked folder has no drift"
        );

        fs::write(source.join("scripts").join("a.cs"), b"abcd").expect("edit source");
        fs::write(source.join("scripts").join("c.cs"), b"new").expect("add source");
        fs::remove_file(source.join("scripts").join("b.cs")).expect("remove source");
        let statuses = collect_local_packages(&root, "dev").expect("collect again");
        let drift = statuses
            .iter()
            .find(|status| status.id == "mymod")
            .expect("linked package")
            .drift
            .as_ref()
            .expect("fingerprints are recorded");
        assert_eq!(drift.changed, vec!["scripts/a.cs".to_string()]);
        assert_eq!(drift.added, vec!["scripts/c.cs".to_string()]);
        assert_eq!(drift.removed, vec!["scripts/b.cs".to_string()]);

        refresh_local_package(&root, "mymod").expect("refresh baseline");
        let statuses = collect_local_packages(&root, "dev").expect("collect after refresh");
        let status = statuses
            .iter()
            .find(|status| status.id == "mymod")
            .expect("linked package");
        assert_eq!(status.recorded_files, status.current_files);
        let drift = status.drift.as_ref().expect("fingerprints are recorded");
        assert!(
            drift.changed.is_empty() && drift.added.is_empty() && drift.removed.is_empty(),
            "a refreshed baseline reports no drift"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
