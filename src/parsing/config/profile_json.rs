//! Reading a profile file (`<game>/.sa-mod-manager/profiles/<name>.json`) into a `ProfileJson`, accepting legacy root-override forms.

use super::{Deserialize, Path, ProfileJson, AppError, read_capped, MAX_CONTROL_FILE_BYTES, PathBuf, BTreeMap, ProfileOrderRule, OsStr, ProfileModEntry, state_directory, ProfileRootOverride};

/// ModLoader's default folder priority when a config omits one.
pub(super) const DEFAULT_LOAD_ORDER: i32 = 100;

/// Highest profile-format version this manager can read. A profile stamped with
/// a higher version is rejected rather than silently misinterpreted.
pub(super) const CURRENT_PROFILE_VERSION: u32 = 1;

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
    let mods: Vec<ProfileModEntry> = raw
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
    let mut seen_mod_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in &mods
    {
        if !seen_mod_ids.insert(entry.id.to_ascii_lowercase())
        {
            return Err(AppError::Usage(format!(
                "profile {} declares mod `{}` more than once",
                path.display(),
                entry.id
            )));
        }
        let mut override_sources: std::collections::BTreeSet<String> =
            std::collections::BTreeSet::new();
        for source in entry.root_overrides.keys()
        {
            let normalized = source.replace('\\', "/").to_ascii_lowercase();
            if !override_sources.insert(normalized)
            {
                return Err(AppError::Usage(format!(
                    "profile {} mod `{}` declares root override `{source}` more than once",
                    path.display(),
                    entry.id
                )));
            }
        }
    }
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
pub(super) struct ProfileJsonFile
{
    pub(super) version: Option<u32>,
    pub(super) name: Option<String>,
    pub(super) game_root: Option<String>,
    /// Launch variant inside the install (`iv-ce`, `eflc`, ...).
    pub(super) variant: Option<String>,
    /// Launcher executable under the install root (`PlayGTAIV.exe`, ...).
    pub(super) launch_executable: Option<String>,
    #[serde(default)]
    pub(super) mods: Vec<ProfileModEntryFile>,
    pub(super) launch_args: Option<Vec<String>>,
    pub(super) launch_env: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub(super) load_order_rules: Vec<ProfileOrderRule>,
    /// Any field this manager does not model, kept so hand-added profile data is
    /// preserved verbatim across edits instead of silently dropped.
    #[serde(flatten)]
    pub(super) extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
pub(super) struct ProfileModEntryFile
{
    pub(super) id: Option<String>,
    pub(super) enabled: Option<bool>,
    pub(super) load_order: Option<i32>,
    pub(super) config: Option<PathBuf>,
    pub(super) root_overrides: Option<BTreeMap<String, RootOverrideFile>>,
}

/// A root override is read as either the legacy bare bool (enable/disable) or
/// the richer object form, so older profiles keep working.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum RootOverrideFile
{
    Enabled(bool),
    Full {
        enabled: Option<bool>,
        target: Option<String>,
    },
}

/// Whether `path` is `<game>/.sa-mod-manager/profiles/<name>.json`.
pub(super) fn is_stored_profile_path(path: &Path) -> bool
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

pub(super) fn profile_name_from_path(path: &Path) -> String
{
    return path
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("default")
        .to_string();
}

pub(super) fn game_root_from_profile_path(path: &Path) -> PathBuf
{
    return path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(crate::settings::default_game_root);
}

pub(super) fn profile_mod_entry_from_json(entry: ProfileModEntryFile, game_root: &Path) -> ProfileModEntry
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

pub(super) fn default_mod_config_path(game_root: &Path, id: &str) -> PathBuf
{
    let state_root = state_directory(game_root);
    return state_root.join("mods").join(id).join("mod.json");
}

pub(super) fn root_override_from_file(raw: RootOverrideFile) -> ProfileRootOverride
{
    return match raw {
        RootOverrideFile::Enabled(enabled) => ProfileRootOverride {
            enabled: Some(enabled),
            target: None,
        },
        RootOverrideFile::Full { enabled, target } => ProfileRootOverride { enabled, target },
    };
}
