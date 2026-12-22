//! Setting an imported mod's review state, refusing an approval that would install nothing.

use super::{Path, PathBuf, AppError, state_directory, safe_name, write_text_atomic};

/// Update only the `review` state of an imported mod's `mod.json`, preserving
/// every other field (including hand edits). Used by the CLI and the UI to
/// approve a package whose shape requires review.
pub(crate) fn set_mod_config_review(
    game_root: &Path,
    mod_id: &str,
    review: crate::model::ReviewState,
) -> Result<PathBuf, AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let mut value = crate::parsing::read_mod_config_value(&path)?;
    if review == crate::model::ReviewState::Approved
    {
        refuse_approval_that_installs_nothing(&value, mod_id)?;
    }
    let Some(object) = value.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "mod json {} is not an object",
            path.display()
        )));
    };
    object.insert(
        "review".to_string(),
        serde_json::Value::String(review.id().to_string()),
    );
    let formatted = serde_json::to_string_pretty(&value)
        .map_err(|err| AppError::Tool(format!("serialize mod json: {err}")))?;
    write_text_atomic(&path, &format!("{formatted}\n"))?;
    return Ok(path);
}

/// An approval says the mod is ready to run. A mod with no enabled install
/// root installs nothing, so approving it hides that every profile enabling it
/// gets nothing at all (its payload is all manual steps, or no rule placed
/// it). Its pending steps must be resolved, or a root given, first.
pub(super) fn refuse_approval_that_installs_nothing(
    config: &serde_json::Value,
    mod_id: &str,
) -> Result<(), AppError>
{
    let enabled_roots = config
        .get("install_roots")
        .and_then(serde_json::Value::as_array)
        .map(|roots| {
            roots
                .iter()
                .filter(|root| {
                    root.get("enabled")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(true)
                })
                .count()
        })
        .unwrap_or(0);
    if enabled_roots > 0
    {
        return Ok(());
    }
    let manual_steps = config
        .get("manual_payloads")
        .and_then(serde_json::Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    return Err(AppError::Usage(format!(
        "cannot approve `{mod_id}`: it has no enabled install root, so it would install nothing \
         ({manual_steps} manual step(s) pending). `mod info {mod_id}` shows its roots and steps; \
         resolve them or give it an install root before approving."
    )));
}
