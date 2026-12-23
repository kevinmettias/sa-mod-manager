//! The registered emulator profiles persisted in emulators.json: reading, registering and writing them.

use super::{Serialize, Deserialize, EmulatorProfile, Path, read_capped, MAX_CONTROL_FILE_BYTES, AppError, safe_name, PathBuf, state_directory, before_game_state_write, StateWriteKind, write_text_atomic};

pub(super) const EMULATOR_STORE_VERSION: u32 = 1;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct EmulatorStore
{
    pub(super) version: u32,
    pub(super) profiles: Vec<EmulatorProfile>,
}

pub(crate) fn read_emulator_profiles(state_root: &Path) -> Vec<EmulatorProfile>
{
    let Ok(text) = read_capped(&emulator_store_path(state_root), MAX_CONTROL_FILE_BYTES)
    else
    {
        return Vec::new();
    };
    return serde_json::from_str::<EmulatorStore>(&text)
        .map(|store| store.profiles)
        .unwrap_or_default();
}

pub(crate) fn register_emulator(
    game_root: &Path,
    profile: EmulatorProfile,
) -> Result<EmulatorProfile, AppError>
{
    let id = safe_name(&profile.id);
    if id.is_empty() || id == "unnamed"
    {
        return Err(AppError::Usage(
            "emulator profile needs a non-empty id".to_string(),
        ));
    }
    if profile.core_id.trim().is_empty()
    {
        return Err(AppError::Usage(
            "emulator profile needs a core id (for example pcsx2)".to_string(),
        ));
    }
    let executable = PathBuf::from(profile.executable.trim());
    if !executable.is_file()
    {
        return Err(AppError::Usage(format!(
            "emulator executable does not exist: {}",
            executable.display()
        )));
    }
    let state_root = state_directory(game_root);
    let mut profiles = read_emulator_profiles(&state_root);
    let mut seen_ids: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for existing in &profiles
    {
        if !seen_ids.insert(existing.id.as_str())
        {
            return Err(AppError::Usage(format!(
                "emulator profile `{}` is registered more than once",
                existing.id
            )));
        }
    }
    profiles.retain(|existing| existing.id != id);
    profiles.push(EmulatorProfile {
        id: id.clone(),
        core_id: profile.core_id.trim().to_ascii_lowercase(),
        executable: executable.display().to_string(),
        arguments: profile.arguments,
        notes: profile.notes,
    });
    profiles.sort_by(|left, right| left.id.cmp(&right.id));
    write_emulator_profiles(&state_root, &profiles)?;
    return profiles
        .into_iter()
        .find(|profile| profile.id == id)
        .ok_or_else(|| AppError::Tool("registered emulator profile disappeared".to_string()));
}

pub(super) fn write_emulator_profiles(
    state_root: &Path,
    profiles: &[EmulatorProfile],
) -> Result<(), AppError>
{
    if let Some(game_root) = state_root.parent()
    {
        before_game_state_write(game_root, "emulators", StateWriteKind::Routine)?;
    }
    crate::reporting::ensure_store_replaceable::<EmulatorStore>(
        &emulator_store_path(state_root),
        MAX_CONTROL_FILE_BYTES,
        "emulator profiles",
    )?;
    let store = EmulatorStore {
        version: EMULATOR_STORE_VERSION,
        profiles: profiles.to_vec(),
    };
    let mut text = serde_json::to_string_pretty(&store)
        .map_err(|err| AppError::Usage(format!("serialize emulator profiles: {err}")))?;
    text.push('\n');
    return write_text_atomic(&emulator_store_path(state_root), &text);
}

pub(super) fn emulator_store_path(state_root: &Path) -> PathBuf
{
    return state_root.join("emulators.json");
}
