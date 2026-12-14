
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

fn is_install_root_match(existing: &serde_json::Value, root: &ModInstallRootJson) -> bool
{
    let field = |key: &str| existing.get(key).and_then(serde_json::Value::as_str);
    return field("source") == Some(root.source.as_str())
        && field("target") == Some(root.target.as_str())
        && field("kind") == Some(root.kind.as_str());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
    include!("sections/part_27.rs");
    include!("sections/part_28.rs");
    include!("sections/part_29.rs");
    include!("sections/part_30.rs");
}
