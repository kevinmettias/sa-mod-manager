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
    let mods = raw
        .mods
        .into_iter()
        .map(|entry| profile_mod_entry_from_json(entry, &game_root))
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

fn profile_name_from_path(path: &Path) -> String
{
    return path
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("default")
        .to_string();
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
    let source_root = raw.source_root;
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
    let review = raw.review.and_then(|review| {
        let normalized = review.trim().to_ascii_lowercase();
        if matches!(
            normalized.as_str(),
            "approved" | "needs-review" | "auto"
        )
        {
            Some(normalized)
        }
        else
        {
            log_warn!(
                "mod config {} has unknown review state `{review}`; ignoring it",
                path.display()
            );
            None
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

fn mod_id_from_path(path: &Path) -> String
{
    return path
        .parent()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .unwrap_or("mod")
        .to_string();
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
                .expect("the test fixture is created before this assertion reads it")
                .parent()
                .expect("the test fixture is created before this assertion reads it")
                .parent()
                .expect("the test fixture is created before this assertion reads it"),
        )
        .expect("the test fixture is created before this assertion reads it");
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
            .expect("the test fixture is created before this assertion reads it");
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
                .expect("the test fixture is created before this assertion reads it")
                .parent()
                .expect("the test fixture is created before this assertion reads it")
                .parent()
                .expect("the test fixture is created before this assertion reads it"),
        )
        .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn mod_config_rejects_newer_versions_and_normalizes_shape_review()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modcfg-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let path = root.join("mod.json");
        fs::write(
            &path,
            r#"{"version":2,"id":"m","package":"x","install_roots":[]}"#,
        )
        .expect("write fixture");
        let err = match read_mod_config_json(&path)
        {
            Ok(_) => panic!("newer version must be refused"),
            Err(err) => err.to_string(),
        };
        assert!(err.contains("format version 2"));

        fs::write(
            &path,
            r#"{"version":1,"id":"m","package":"x","shape":"cleo-package","review":"approved","install_roots":[]}"#,
        )
        .expect("write fixture");
        let config = read_mod_config_json(&path).expect("read config");
        assert_eq!(config.shape.as_deref(), Some("cleo-package"));
        assert_eq!(config.review.as_deref(), Some("approved"));

        fs::write(
            &path,
            r#"{"version":1,"id":"m","package":"x","shape":"future-shape","review":"maybe","install_roots":[]}"#,
        )
        .expect("write fixture");
        let config = read_mod_config_json(&path).expect("read config");
        assert!(config.shape.is_none(), "unknown shape is not trusted");
        assert!(config.review.is_none(), "unknown review is not trusted");
        fs::remove_dir_all(&root).expect("remove fixture");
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
                .expect("the test fixture is created before this assertion reads it"),
        )
        .expect("the test fixture is created before this assertion reads it");
        fs::write(&path, contents)
            .expect("the test fixture is created before this assertion reads it");
        return path;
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
        fs::create_dir_all(&dir).expect("create fixture");
        fs::write(
            dir.join("mod.json"),
            r#"{"version":1,"id":"m","package":"C:/pkg.zip","available_options":["1 - High","2 - Medium"],"notes":["readme option-set 78%"]}"#,
        )
        .expect("write fixture");
        let config =
            read_mod_config_json(&dir.join("mod.json")).expect("read mod config");
        assert_eq!(config.available_options, vec!["1 - High", "2 - Medium"]);
        assert_eq!(config.notes, vec!["readme option-set 78%"]);
        fs::remove_dir_all(&root).expect("remove fixture");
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
        fs::create_dir_all(&dir).expect("create fixture");
        fs::write(
            dir.join("mod.json"),
            r#"{"version":1,"id":"m","package":"C:/pkg.zip","included_options":["en","Optionals/HD"]}"#,
        )
        .expect("write fixture");
        let config = read_mod_config_json(&dir.join("mod.json")).expect("read mod config");
        assert_eq!(config.included_options, vec!["en", "Optionals/HD"]);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
