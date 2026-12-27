//! Locating, reading and updating the user's JSON config file.

use super::{log_warn, PathBuf, Path, CLI_CONFIG_PATH, environment_variable_nonempty, AppError, before_global_state_write, StateWriteKind, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, fs, write_text_atomic, SettingsFile};

/// The per-user manager configuration directory (`%APPDATA%\sa-mod-manager`),
/// where cross-install data such as the game instance registry lives.
pub(crate) fn manager_config_directory() -> Option<PathBuf>
{
    return config_file_path().and_then(|path| path.parent().map(Path::to_path_buf));
}

/// The config file path: `--config` if supplied, else `SA_MOD_MANAGER_CONFIG`,
/// else a per-user location under the platform config directory.
pub fn config_file_path() -> Option<PathBuf>
{
    if let Some(cli) = CLI_CONFIG_PATH.get()
    {
        return Some(cli.clone());
    }
    if let Some(explicit) = environment_variable_nonempty("SA_MOD_MANAGER_CONFIG")
    {
        return Some(PathBuf::from(explicit));
    }
    let base = environment_variable_nonempty("APPDATA")
        .map(PathBuf::from)
        .or_else(|| environment_variable_nonempty("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| environment_variable_nonempty("HOME").map(|home| PathBuf::from(home).join(".config")))
        .or_else(|| {
            environment_variable_nonempty("USERPROFILE").map(|home| PathBuf::from(home).join(".config"))
        })?;
    return Some(base.join("sa-mod-manager").join("config.json"));
}

/// Merge top-level keys into the user config file, preserving keys this build
/// does not model. Settings resolve once per process, so schedule/scope changes
/// take effect on the next start.
pub fn update_user_config(
    updates: serde_json::Value,
) -> Result<PathBuf, AppError>
{
    before_global_state_write("user-config", StateWriteKind::Routine)?;
    let path = config_file_path().ok_or_else(|| {
        AppError::Usage("no user config path is available".to_string())
    })?;
    let mut root = if path.is_file()
    {
        // Read as the settings are read: a byte-order mark is no reason to
        // refuse a config every other reader takes.
        let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
            .with_context(|| format!("read config {}", path.display()))?;
        serde_json::from_str::<serde_json::Value>(&text).map_err(|err| {
            AppError::Usage(format!("invalid config {}: {err}", path.display()))
        })?
    }
    else
    {
        serde_json::json!({})
    };
    let Some(object) = root.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "config {} is not a JSON object",
            path.display()
        )));
    };
    merge_config_object(object, &updates);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&root)
        .map_err(|err| AppError::Tool(format!("serialize config: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

/// Merge known top-level keys into a parsed config object, leaving keys this
/// build does not model untouched.
pub(super) fn merge_config_object(
    object: &mut serde_json::Map<String, serde_json::Value>,
    updates: &serde_json::Value,
)
{
    if let Some(values) = updates.as_object()
    {
        for (key, value) in values
        {
            object.insert(key.clone(), value.clone());
        }
    }
}

pub(super) fn read_config_file() -> SettingsFile
{
    let Some(path) = config_file_path() else {
        return SettingsFile::default();
    };
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
        return SettingsFile::default();
    };
    let settings = serde_json::from_str(&text).and_then(|mut value| {
        sa_mod_manager_packages::published_names::update_settings(&mut value);
        return serde_json::from_value(value);
    });
    return match settings
    {
        Ok(file) => file,
        Err(err) => {
            log_warn!("ignoring invalid config {}: {err}", path.display());
            SettingsFile::default()
        }
    };
}
