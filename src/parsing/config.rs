use crate::prelude::*;

/// ModLoader's default folder priority when a config omits one.
const DEFAULT_LOAD_ORDER: i32 = 100;

/// Highest profile-format version this manager can read. A profile stamped with
/// a higher version is rejected rather than silently misinterpreted.
const CURRENT_PROFILE_VERSION: u32 = 1;
/// Highest mod-config format this manager can read. Versionless legacy configs
/// load as version 1.
const CURRENT_MOD_CONFIG_VERSION: u32 = 1;

pub(crate) fn read_profile_json(path: &Path) -> Result<ProfileJson, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)?;
    let raw: ProfileJsonFile = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid profile json {}: {err}", path.display()))
    })?;
    if let Some(version) = raw.version
        && version > CURRENT_PROFILE_VERSION
    {
        return Err(AppError::Usage(format!(
            "profile {} is format version {version}, newer than this manager supports (max {CURRENT_PROFILE_VERSION}); update sa-mod-manager",
            path.display()
        )));
    }
    // A profile stored in a game's `profiles/` directory is identified by its
    // file: listings show the file stem, and every edit is written back by
    // name. A declared name that differs (a copied profile keeps the original's
    // name; a dropped-in file can declare a path) would send the edit to
    // another profile or outside the directory. A portable profile file
    // elsewhere keeps the name it declares.
    let name = if is_stored_profile_path(path)
    {
        profile_name_from_path(path)
    }
    else
    {
        raw.name.unwrap_or_else(|| profile_name_from_path(path))
    };
    // An explicit `game_root` makes a profile portable; otherwise derive it from
    // the profile's location under `<game>/.sa-mod-manager/profiles/`. The explicit
    // value is retained so it round-trips through a manager edit.
    let game_root_override = raw
        .game_root
        .filter(|root| !root.trim().is_empty())
        .map(PathBuf::from);
    let game_root = game_root_override
        .clone()
        .unwrap_or_else(|| game_root_from_profile_path(path));
    // A stored profile names its mods' configs inside the state folder it
    // lives in, as that folder was: after the game folder moved, the same
    // configs are under the folder it lives in now.
    let own_state = is_stored_profile_path(path)
        .then(|| path.parent().and_then(Path::parent))
        .flatten();
    let mods = raw
        .mods
        .into_iter()
        .map(|entry| profile_mod_entry_from_json(entry, &game_root))
        .map(|mut entry| {
            if let Some(state_root) = own_state
            {
                entry.config = crate::reporting::rehome_state_path(&entry.config, state_root);
            }
            return entry;
        })
        .collect();
    let launch_args = raw.launch_args.unwrap_or_default();
    let launch_env = raw.launch_env.unwrap_or_default();
    return Ok(ProfileJson {
        name,
        mods,
        launch_args,
        launch_env,
        extra: raw.extra,
        game_root_override,
        variant: raw.variant,
        launch_executable: raw.launch_executable,
        load_order_rules: raw.load_order_rules,
    });
}

#[derive(Deserialize)]
struct ProfileJsonFile
{
    version: Option<u32>,
    name: Option<String>,
    game_root: Option<String>,
    /// Launch variant inside the install (`iv-ce`, `eflc`, ...).
    variant: Option<String>,
    /// Launcher executable under the install root (`PlayGTAIV.exe`, ...).
    launch_executable: Option<String>,
    #[serde(default)]
    mods: Vec<ProfileModEntryFile>,
    launch_args: Option<Vec<String>>,
    launch_env: Option<BTreeMap<String, String>>,
    #[serde(default)]
    load_order_rules: Vec<ProfileOrderRule>,
    /// Any field this manager does not model, kept so hand-added profile data is
    /// preserved verbatim across edits instead of silently dropped.
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct ProfileModEntryFile
{
    id: Option<String>,
    enabled: Option<bool>,
    load_order: Option<i32>,
    config: Option<PathBuf>,
    root_overrides: Option<BTreeMap<String, RootOverrideFile>>,
}

/// A root override is read as either the legacy bare bool (enable/disable) or
/// the richer object form, so older profiles keep working.
#[derive(Deserialize)]
#[serde(untagged)]
enum RootOverrideFile
{
    Enabled(bool),
    Full {
        enabled: Option<bool>,
        target: Option<String>,
    },
}

/// Whether `path` is `<game>/.sa-mod-manager/profiles/<name>.json`.
fn is_stored_profile_path(path: &Path) -> bool
{
    let parent = path.parent();
    let in_profiles = parent
        .and_then(Path::file_name)
        .is_some_and(|name| name.eq_ignore_ascii_case("profiles"));
    let in_state = parent
        .and_then(Path::parent)
        .and_then(Path::file_name)
        .is_some_and(|name| name.eq_ignore_ascii_case(".sa-mod-manager"));
    return in_profiles && in_state;
}

fn profile_name_from_path(path: &Path) -> String
{
    return path
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("default")
        .to_string();
}

fn game_root_from_profile_path(path: &Path) -> PathBuf
{
    return path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(crate::settings::default_game_root);
}

fn profile_mod_entry_from_json(entry: ProfileModEntryFile, game_root: &Path) -> ProfileModEntry
{
    let id = entry.id.unwrap_or_else(|| "unnamed".to_string());
    let enabled = entry.enabled.unwrap_or(true);
    let load_order = entry.load_order.unwrap_or(DEFAULT_LOAD_ORDER);
    let config = entry
        .config
        .unwrap_or_else(|| default_mod_config_path(game_root, &id));
    let root_overrides = entry
        .root_overrides
        .unwrap_or_default()
        .into_iter()
        .map(|(source, raw)| (source, root_override_from_file(raw)))
        .collect();
    return ProfileModEntry {
        id,
        enabled,
        load_order,
        config,
        root_overrides,
    };
}

fn default_mod_config_path(game_root: &Path, id: &str) -> PathBuf
{
    let state_root = state_directory(game_root);
    return state_root.join("mods").join(id).join("mod.json");
}

fn root_override_from_file(raw: RootOverrideFile) -> ProfileRootOverride
{
    return match raw {
        RootOverrideFile::Enabled(enabled) => ProfileRootOverride {
            enabled: Some(enabled),
            target: None,
        },
        RootOverrideFile::Full { enabled, target } => ProfileRootOverride { enabled, target },
    };
}

pub(crate) fn read_mod_config_json(path: &Path) -> Result<ModConfigJson, AppError>
{
    if !path.exists()
    {
        return Err(missing_mod_config_error(path));
    }
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)?;
    let raw: ModConfigJsonFile = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid mod json {}: {err}", path.display())))?;
    if let Some(version) = raw.version
        && version > CURRENT_MOD_CONFIG_VERSION
    {
        return Err(AppError::Usage(format!(
            "mod config {} is format version {version}, newer than this manager supports (max {CURRENT_MOD_CONFIG_VERSION}); update sa-mod-manager",
            path.display()
        )));
    }
    let id = raw.id.unwrap_or_else(|| mod_id_from_path(path));
    let package = raw.package.ok_or_else(|| {
        AppError::Usage(format!("mod config missing package: {}", path.display()))
    })?;
    let mut source_root = raw.source_root;
    // A stored config's library source (and a package kept in the state
    // folder) were recorded into the state folder as it was: after the game
    // folder moved they are under the state folder the config lives in now.
    let mut package = package;
    if let Some(state_root) = stored_mod_config_state(path)
    {
        source_root = source_root.map(|source| crate::reporting::rehome_state_path(&source, state_root));
        package = crate::reporting::rehome_state_path(&package, state_root);
    }
    let enabled = raw.enabled.unwrap_or(true);
    let install_roots = raw
        .install_roots
        .into_iter()
        .map(mod_install_root_from_json)
        .collect();
    let shape = raw.shape.and_then(|shape| {
        let parsed = PackageShape::from_str(shape.trim());
        if parsed.is_none()
        {
            log_warn!(
                "mod config {} has unknown shape `{shape}`; treating it as unclassified",
                path.display()
            );
        }
        parsed.map(|shape| shape.as_str().to_string())
    });
    let review = raw.review.map(|review| {
        let normalized = review.trim().to_ascii_lowercase();
        if matches!(
            normalized.as_str(),
            "approved" | "needs-review" | "auto"
        )
        {
            normalized
        }
        else
        {
            // The gate fails closed: no state at all deploys as if approved.
            log_warn!(
                "mod config {} has unknown review state `{review}`; holding it for review",
                path.display()
            );
            NEEDS_REVIEW.to_string()
        }
    });
    return Ok(ModConfigJson {
        id,
        name: raw.name,
        package,
        source_root,
        enabled,
        shape,
        review,
        requires: raw.requires,
        conflicts: raw.conflicts,
        priority_above: raw.priority_above,
        manual_payloads: raw.manual_payloads,
        package_metadata: raw.package_metadata,
        available_options: raw.available_options,
        included_options: raw.included_options,
        notes: raw.notes,
        readme_order: raw.readme_order,
        readme_conflicts: raw.readme_conflicts,
        install_roots,
        release_version: raw
            .release_version
            .map(|version| version.trim().to_string())
            .filter(|version| !version.is_empty()),
        version_scheme: raw
            .version_scheme
            .map(|scheme| scheme.trim().to_ascii_lowercase())
            .filter(|scheme| !scheme.is_empty()),
        update_source: raw.update_source,
        update_policy: raw.update_policy,
        game_compatibility: raw.game_compatibility,
    });
}

fn mod_id_from_path(path: &Path) -> String
{
    return path
        .parent()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .unwrap_or("mod")
        .to_string();
}

#[derive(Deserialize)]
struct ModConfigJsonFile
{
    version: Option<u32>,
    id: Option<String>,
    name: Option<String>,
    package: Option<PathBuf>,
    source_root: Option<PathBuf>,
    enabled: Option<bool>,
    shape: Option<String>,
    review: Option<String>,
    #[serde(default)]
    requires: Vec<String>,
    #[serde(default)]
    conflicts: Vec<String>,
    #[serde(default)]
    priority_above: Vec<String>,
    #[serde(default)]
    manual_payloads: Vec<ManualPayload>,
    #[serde(default)]
    package_metadata: Vec<PackageMetadata>,
    #[serde(default)]
    available_options: Vec<String>,
    #[serde(default)]
    included_options: Vec<String>,
    #[serde(default)]
    notes: Vec<String>,
    #[serde(default)]
    readme_order: Vec<ReadmeOrderEntry>,
    #[serde(default)]
    readme_conflicts: Vec<ReadmeConflictEntry>,
    #[serde(default)]
    install_roots: Vec<ModInstallRootJsonFile>,
    release_version: Option<String>,
    version_scheme: Option<String>,
    update_source: Option<ModUpdateSource>,
    update_policy: Option<ModUpdatePolicy>,
    game_compatibility: Option<ModGameCompatibility>,
}

#[derive(Deserialize)]
struct ModInstallRootJsonFile
{
    source: Option<String>,
    target: Option<String>,
    kind: Option<String>,
    enabled: Option<bool>,
    optional: Option<bool>,
}

/// The state folder of a config stored at `<state>/mods/<id>/mod.json`.
fn stored_mod_config_state(path: &Path) -> Option<&Path>
{
    let mods = path.parent()?.parent()?;
    let state = mods.parent()?;
    let in_mods = mods
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("mods"));
    let in_state = state
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(".sa-mod-manager"));
    return (in_mods && in_state).then_some(state);
}

/// A mod config as JSON, for an edit that must keep every key it holds (hand
/// edits, planner data). A missing config names the mod, as
/// [`read_mod_config_json`] does.
pub(crate) fn read_mod_config_value(path: &Path) -> Result<serde_json::Value, AppError>
{
    if !path.exists()
    {
        return Err(missing_mod_config_error(path));
    }
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read mod config {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid mod json {}: {err}", path.display())));
}

fn mod_install_root_from_json(object: ModInstallRootJsonFile) -> ModInstallRootJson
{
    let source = object.source.unwrap_or_else(|| ".".to_string());
    let target = object.target.unwrap_or_else(|| ".".to_string());
    let kind = object.kind.unwrap_or_else(|| "modloader".to_string());
    let enabled = object.enabled.unwrap_or(true);
    let optional = object.optional.unwrap_or(false);
    return ModInstallRootJson {
        source,
        target,
        kind,
        enabled,
        optional,
    };
}

/// The error for a mod config that is not there. In the state folder it is
/// `mods/<id>/mod.json` for an id someone typed, so the error names the mod,
/// not the operating system's "cannot find the path".
fn missing_mod_config_error(path: &Path) -> AppError
{
    let is_state_config = path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("mod.json"));
    let id = path.parent().and_then(Path::file_name).filter(|_folder| is_state_config);
    return match id
    {
        Some(id) => AppError::Usage(format!(
            "no imported mod `{}` (`mod list` shows the imported ids): {} does not exist",
            id.to_string_lossy(),
            path.display()
        )),
        None => AppError::Usage(format!("mod config {} does not exist", path.display())),
    };
}

/// The review state a run holds back until the user approves it.
const NEEDS_REVIEW: &str = "needs-review";

#[cfg(test)]
mod tests
{
    use super::*;

    struct TemporaryProfile<'a>
    {
        name: &'a str,
        contents: &'a str,
    }

    #[test]
    fn rejects_profile_with_future_format_version()
    {
        let path = temporary_profile(TemporaryProfile {
            name: "future",
            contents: "{\"version\": 99, \"name\": \"future\", \"mods\": []}",
        });
        let err = read_profile_json(&path).unwrap_err().to_string();
        assert!(err.contains("newer than this manager supports"), "{err}");
        fs::remove_dir_all(
            path.parent()
                .fixture("the test fixture is created before this assertion reads it")
                .parent()
                .fixture("the test fixture is created before this assertion reads it")
                .parent()
                .fixture("the test fixture is created before this assertion reads it"),
        )
        .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn honors_explicit_game_root_and_preserves_unknown_fields()
    {
        // An explicit game_root overrides the location-derived one, and a mod
        // entry with no config path resolves under it.
        let path = temporary_profile(TemporaryProfile {
            name: "portable",
            contents: "{\"name\": \"portable\", \"game_root\": \"Z:/Custom Install\", \"custom_note\": \"keep me\", \"mods\": [{\"id\": \"cleo\"}]}",
        });
        let profile = read_profile_json(&path)
            .fixture("the test fixture is created before this assertion reads it");
        // The mod config resolves under the explicit game root (the `Z:/…` prefix
        // is preserved verbatim in the joined path root).
        assert!(
            profile.mods[0]
                .config
                .to_string_lossy()
                .starts_with("Z:/Custom Install"),
            "config was {}",
            profile.mods[0].config.display()
        );
        // The unmodeled top-level field is preserved.
        assert_eq!(
            profile
                .extra
                .get("custom_note")
                .and_then(serde_json::Value::as_str),
            Some("keep me")
        );
        fs::remove_dir_all(
            path.parent()
                .fixture("the test fixture is created before this assertion reads it")
                .parent()
                .fixture("the test fixture is created before this assertion reads it")
                .parent()
                .fixture("the test fixture is created before this assertion reads it"),
        )
        .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn mod_config_rejects_newer_versions_and_normalizes_shape_review()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modcfg-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("mod.json");
        fs::write(
            &path,
            r#"{"version":2,"id":"m","package":"x","install_roots":[]}"#,
        )
        .fixture("write fixture");
        let err = match read_mod_config_json(&path)
        {
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            Ok(_) => panic!("newer version must be refused"),
            Err(err) => err.to_string(),
        };
        assert!(err.contains("format version 2"));

        fs::write(
            &path,
            r#"{"version":1,"id":"m","package":"x","shape":"cleo-package","review":"approved","install_roots":[]}"#,
        )
        .fixture("write fixture");
        let config = read_mod_config_json(&path).fixture("read config");
        assert_eq!(config.shape.as_deref(), Some("cleo-package"));
        assert_eq!(config.review.as_deref(), Some("approved"));

        fs::write(
            &path,
            r#"{"version":1,"id":"m","package":"x","shape":"future-shape","review":"maybe","install_roots":[]}"#,
        )
        .fixture("write fixture");
        let config = read_mod_config_json(&path).fixture("read config");
        assert!(config.shape.is_none(), "unknown shape is not trusted");
        assert_eq!(config.review.as_deref(), Some("needs-review"), "unknown review is not trusted");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn reads_available_options_and_notes_from_mod_config()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modconfig-options-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let dir = root.join("mods").join("m");
        fs::create_dir_all(&dir).fixture("create fixture");
        fs::write(
            dir.join("mod.json"),
            r#"{"version":1,"id":"m","package":"C:/pkg.zip","available_options":["1 - High","2 - Medium"],"notes":["readme option-set 78%"]}"#,
        )
        .fixture("write fixture");
        let config =
            read_mod_config_json(&dir.join("mod.json")).fixture("read mod config");
        assert_eq!(config.available_options, vec!["1 - High", "2 - Medium"]);
        assert_eq!(config.notes, vec!["readme option-set 78%"]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn reads_the_stored_option_selection()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modconfig-includes-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let dir = root.join("mods").join("m");
        fs::create_dir_all(&dir).fixture("create fixture");
        fs::write(
            dir.join("mod.json"),
            r#"{"version":1,"id":"m","package":"C:/pkg.zip","included_options":["en","Optionals/HD"]}"#,
        )
        .fixture("write fixture");
        let config = read_mod_config_json(&dir.join("mod.json")).fixture("read mod config");
        assert_eq!(config.included_options, vec!["en", "Optionals/HD"]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_with_an_unreadable_review_state_stays_held_for_review()
    {
        // The review gate holds a risky package until the user approves it.
        // A review state the manager cannot read (`needs reveiw`, typed into
        // mod.json by hand) was dropped as no state at all, which a run deploys
        // as if approved: the gate opened on a typo. Unread, it now holds.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modcfg-review-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let path = root.join("mod.json");
        fs::write(
            &path,
            r#"{"version":1,"id":"m","package":"x","shape":"direct-game-tree","review":"needs reveiw","install_roots":[]}"#,
        )
        .fixture("write fixture");

        let config = read_mod_config_json(&path).fixture("read config");

        assert!(!crate::planning::is_mod_config_deployable(&config), "the package is still held for review");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn temporary_profile(profile: TemporaryProfile<'_>) -> PathBuf
    {
        let name = profile.name;
        let contents = profile.contents;
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-cfg-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let path = root
            .join(".sa-mod-manager")
            .join("profiles")
            .join(format!("{name}.json"));
        fs::create_dir_all(
            path.parent()
                .fixture("the test fixture is created before this assertion reads it"),
        )
        .fixture("the test fixture is created before this assertion reads it");
        fs::write(&path, contents)
            .fixture("the test fixture is created before this assertion reads it");
        return path;
    }

}
