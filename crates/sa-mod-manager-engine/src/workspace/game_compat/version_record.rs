//! Reads, writes and refreshes the persisted game version record, counting a generation per detected update.

use super::{Serialize, GameVersionInfo, Path, AppError, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, ensure_state, detect_game_version_info, unix_now, fs, write_text_atomic, PathBuf, state_directory};

#[derive(Clone, Debug, Serialize)]
pub struct GameVersionRefresh
{
    pub info: GameVersionInfo,
    pub changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_display: Option<String>,
}

pub fn read_game_version_info(
    game_root: &Path,
) -> Result<Option<GameVersionInfo>, AppError>
{
    let path = version_path(game_root);
    if !path.is_file()
    {
        return Ok(None);
    }
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read game version {}", path.display()))?;
    let info = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid game version {}: {err}", path.display())))?;
    return Ok(Some(info));
}

/// Detect and persist the installed version. A changed adapter, variant, build
/// id or executable fingerprint increments the generation and records when.
pub fn refresh_game_version(
    game_root: &Path,
) -> Result<GameVersionRefresh, AppError>
{
    ensure_state(game_root)?;
    let mut info = detect_game_version_info(game_root)?;
    let previous = read_game_version_info(game_root)?;
    // A field this manager only recently started recording (or that a game
    // dropped) is not evidence of an update: compare only when both sides are
    // present, so an upgraded record does not trigger a false "game updated".
    fn has_option_changed<Compared: PartialEq>(old: Option<Compared>, current: Option<Compared>) -> bool
    {
        return matches!((old, current), (Some(old), Some(current)) if old != current);
    }
    let changed = previous
        .as_ref()
        .map(|old| {
            old.adapter != info.adapter
                || old.variant != info.variant
                || has_option_changed(old.build_id, info.build_id)
                || has_option_changed(old.steam_last_updated, info.steam_last_updated)
                || has_option_changed(old.exe_fingerprint.clone(), info.exe_fingerprint.clone())
        })
        .unwrap_or(false);
    if let Some(old) = &previous
    {
        info.generation = old.generation.saturating_add(u64::from(changed));
        if !changed
        {
            info.changed_unix = old.changed_unix;
        }
    }
    if changed
    {
        info.changed_unix = Some(unix_now());
    }
    match &previous
    {
        Some(old) if is_same_record(old, &info) => info.detected_unix = old.detected_unix,
        _ =>
        {
            info.detected_unix = unix_now();
            write_game_version_info(game_root, &info)?;
        }
    }
    return Ok(GameVersionRefresh {
        info,
        changed,
        previous_display: previous.map(|old| old.display),
    });
}

/// Whether `current` says nothing `old` does not, apart from when it was found.
fn is_same_record(old: &GameVersionInfo, current: &GameVersionInfo) -> bool
{
    let mut current = current.clone();
    current.detected_unix = old.detected_unix;
    return matches!(
        (serde_json::to_value(old), serde_json::to_value(&current)),
        (Ok(old), Ok(current)) if old == current
    );
}

pub(super) fn write_game_version_info(game_root: &Path, info: &GameVersionInfo) -> Result<(), AppError>
{
    let path = version_path(game_root);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(info)
        .map_err(|err| AppError::Tool(format!("serialize game version: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(());
}

pub(super) fn version_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("game").join("version.json");
}
