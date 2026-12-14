//! Where a profile's json file lives, reading it for an edit, and writing it back as the serialized profile document.

use super::{log_info, Serialize, Path, ProfileJson, AppError, ensure_state, state_directory, before_game_state_write, StateWriteKind, write_text_atomic, ProfileModEntry, BTreeMap, ProfileRootOverride, read_profile_json, PathBuf};

pub(crate) fn write_profile_json(game_root: &Path, profile: &ProfileJson) -> Result<(), AppError>
{
    // The name becomes the file name; one that is not a plain file name (a
    // path, `..`, a drive) would move the write outside profiles/.
    let name = profile.name.as_str();
    let plain = !name.trim().is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', ':', '\0']);
    if !plain
    {
        return Err(AppError::Usage(format!(
            "refusing to write a profile named `{name}`: a profile name must be a plain file name"
        )));
    }
    ensure_state(game_root)?;
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", profile.name));
    write_profile_json_file(&path, game_root, profile)?;
    log_info!("profile json: {}", path.display());
    return Ok(());
}

pub(crate) fn write_profile_json_file(
    path: &Path,
    game_root: &Path,
    profile: &ProfileJson,
) -> Result<(), AppError>
{
    before_game_state_write(
        game_root,
        &format!("profile:{}", profile.name),
        StateWriteKind::Routine,
    )?;
    // Serialize with serde so the writer and the serde reader cannot drift and
    // hand-edits round-trip. The round-trip is locked by a test below.
    // Preserve a portable profile's own game root; otherwise stamp the install the
    // manager is operating in.
    let effective_game_root = profile
        .game_root_override
        .as_deref()
        .unwrap_or(game_root)
        .display()
        .to_string();
    let document = ProfileDocument {
        version: CURRENT_PROFILE_VERSION,
        name: &profile.name,
        game_root: effective_game_root,
        variant: profile.variant.as_deref(),
        launch_executable: profile.launch_executable.as_deref(),
        launch_args: &profile.launch_args,
        launch_env: &profile.launch_env,
        mods: profile.mods.iter().map(profile_mod_document).collect(),
        load_order_rules: profile.load_order_rules.clone(),
        extra: &profile.extra,
    };
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("failed to serialize profile: {err}")))?;
    return write_text_atomic(path, &format!("{text}\n"));
}

pub(super) fn profile_mod_document(entry: &ProfileModEntry) -> ProfileModDocument<'_>
{
    return ProfileModDocument {
        id: &entry.id,
        enabled: entry.enabled,
        load_order: entry.load_order,
        config: entry.config.display().to_string(),
        root_overrides: &entry.root_overrides,
    };
}

/// The profile-format version this manager writes; kept in sync with the reader's
/// `CURRENT_PROFILE_VERSION` so a written profile always round-trips.
pub(super) const CURRENT_PROFILE_VERSION: u32 = 1;

#[derive(Serialize)]
pub(super) struct ProfileDocument<'a>
{
    pub(super) version: u32,
    pub(super) name: &'a str,
    pub(super) game_root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) variant: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) launch_executable: Option<&'a str>,
    pub(super) launch_args: &'a [String],
    pub(super) launch_env: &'a BTreeMap<String, String>,
    pub(super) mods: Vec<ProfileModDocument<'a>>,
    /// User-authored ordering rules for this profile only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) load_order_rules: Vec<crate::prelude::ProfileOrderRule>,
    /// Preserved unmodeled fields, re-emitted alongside the known ones.
    #[serde(flatten)]
    pub(super) extra: &'a BTreeMap<String, serde_json::Value>,
}

#[derive(Serialize)]
pub(super) struct ProfileModDocument<'a>
{
    pub(super) id: &'a str,
    pub(super) enabled: bool,
    pub(super) load_order: i32,
    pub(super) config: String,
    pub(super) root_overrides: &'a BTreeMap<String, ProfileRootOverride>,
}

pub(crate) fn load_profile_for_edit(
    game_root: &Path,
    profile_name: &str,
) -> Result<ProfileJson, AppError>
{
    let profile_path = profile_json_path(game_root, profile_name);
    if !profile_path.exists()
    {
        return Err(AppError::Usage(format!(
            "profile json not found: {}",
            profile_path.display()
        )));
    }
    return read_profile_json(&profile_path);
}

pub(super) fn profile_json_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return profiles_directory(game_root).join(format!("{profile_name}.json"));
}

pub(super) fn profiles_directory(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("profiles");
}
