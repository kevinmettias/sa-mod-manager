//! Editing and appending install roots in an existing mod.json.

use super::{Path, ModInstallRootJson, AppError, read_capped, MAX_CONTROL_FILE_BYTES, before_game_state_write, StateWriteKind, write_text_atomic, OsStr};

pub(crate) fn update_mod_config_install_root(
    config_path: &Path,
    root_index: usize,
    root: &ModInstallRootJson,
) -> Result<(), AppError>
{
    let text = read_capped(config_path, MAX_CONTROL_FILE_BYTES)?;
    let mut json: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid mod json {}: {err}", config_path.display()))
    })?;
    let roots = json
        .get_mut("install_roots")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| {
            AppError::Usage(format!(
                "mod json missing install_roots array: {}",
                config_path.display()
            ))
        })?;
    let Some(slot) = roots.get_mut(root_index) else {
        return Err(AppError::Usage(format!(
            "install root index {root_index} out of range for {}",
            config_path.display()
        )));
    };
    *slot = serde_json::to_value(root)
        .map_err(|err| AppError::Tool(format!("failed to serialize install root: {err}")))?;
    let formatted = serde_json::to_string_pretty(&json)
        .map_err(|err| AppError::Tool(format!("failed to write mod json: {err}")))?;
    if let Some(game_root) = state_game_root(config_path)
    {
        before_game_state_write(game_root, "mod-config-root", StateWriteKind::Routine)?;
    }
    write_text_atomic(config_path, &format!("{formatted}\n"))?;
    return Ok(());
}

pub(super) fn state_game_root(config_path: &Path) -> Option<&Path>
{
    return config_path
        .ancestors()
        .find(|ancestor| {
            ancestor
                .file_name()
                .and_then(OsStr::to_str)
                .is_some_and(|name| name == ".sa-mod-manager")
        })
        .and_then(Path::parent);
}

/// Append an install root to an existing mod config, preserving every other
/// field. Returns `false` without writing when a root with the same
/// source/target/kind is already present, so accepting the same readme proposal
/// twice is a harmless no-op rather than a duplicate.
pub(crate) fn append_mod_config_install_root(
    config_path: &Path,
    root: &ModInstallRootJson,
) -> Result<bool, AppError>
{
    let text = read_capped(config_path, MAX_CONTROL_FILE_BYTES)?;
    let mut json: serde_json::Value = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid mod json {}: {err}", config_path.display()))
    })?;
    let roots = json
        .get_mut("install_roots")
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| {
            AppError::Usage(format!(
                "mod json missing install_roots array: {}",
                config_path.display()
            ))
        })?;
    if roots
        .iter()
        .any(|existing| is_install_root_match(existing, root))
    {
        return Ok(false);
    }
    let value = serde_json::to_value(root)
        .map_err(|err| AppError::Tool(format!("failed to serialize install root: {err}")))?;
    roots.push(value);
    let formatted = serde_json::to_string_pretty(&json)
        .map_err(|err| AppError::Tool(format!("failed to write mod json: {err}")))?;
    if let Some(game_root) = state_game_root(config_path)
    {
        before_game_state_write(game_root, "mod-config-root", StateWriteKind::Routine)?;
    }
    write_text_atomic(config_path, &format!("{formatted}\n"))?;
    return Ok(true);
}

pub(super) fn is_install_root_match(existing: &serde_json::Value, root: &ModInstallRootJson) -> bool
{
    let field = |key: &str| existing.get(key).and_then(serde_json::Value::as_str);
    return field("source") == Some(root.source.as_str())
        && field("target") == Some(root.target.as_str())
        && field("kind") == Some(root.kind.as_str());
}
