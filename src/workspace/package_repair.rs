// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::{
    AppError, ErrorContext, MAX_CONTROL_FILE_BYTES, Path, PathBuf, StateWriteKind,
    before_game_state_write, read_capped, safe_name, state_directory, write_text_atomic,
};

/// Recover a path whose non-ASCII characters were double-encoded: the UTF-8
/// bytes of the real name were read as Latin-1 and stored as characters
/// (`Animação` became `AnimaÃ§Ã£o`). Returns the real path only when it exists.
pub(crate) fn repair_lossy_path(path: &Path) -> Option<PathBuf>
{
    let text = path.to_str()?;
    if text.is_ascii()
    {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len());
    for character in text.chars()
    {
        let code = character as u32;
        if code > u32::from(u8::MAX)
        {
            return None;
        }
        bytes.push(code as u8);
    }
    let decoded = std::str::from_utf8(&bytes).ok()?;
    if decoded == text
    {
        return None;
    }
    let candidate = PathBuf::from(decoded);
    return candidate.exists().then_some(candidate);
}

/// Repair one mod config's `package` path when its characters were
/// double-encoded and the recovered file exists. Every other field, including
/// hand edits, is preserved. Returns the recovered path.
pub(crate) fn repair_mod_config_package(
    game_root: &Path,
    mod_id: &str,
) -> Result<PathBuf, AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read mod config {}", path.display()))?;
    let mut value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid mod json {}: {err}", path.display())))?;
    let Some(object) = value.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "mod json {} is not an object",
            path.display()
        )));
    };
    let Some(package) = object.get("package").and_then(serde_json::Value::as_str) else {
        return Err(AppError::Usage(format!(
            "mod json {} has no package path",
            path.display()
        )));
    };
    let Some(repaired) = repair_lossy_path(Path::new(package)) else {
        return Err(AppError::Usage(format!(
            "mod `{mod_id}`: package path `{package}` is not a recoverable double-encoded path with an existing file"
        )));
    };
    object.insert(
        "package".to_string(),
        serde_json::Value::String(repaired.display().to_string()),
    );
    before_game_state_write(
        game_root,
        &format!("repair-mod-config:{mod_id}"),
        StateWriteKind::Destructive,
    )?;
    let formatted = serde_json::to_string_pretty(&value)
        .map_err(|err| AppError::Tool(format!("serialize mod json: {err}")))?;
    write_text_atomic(&path, &format!("{formatted}\n"))?;
    return Ok(repaired);
}
