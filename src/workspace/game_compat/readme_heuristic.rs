//! Infers a mod's game-version compatibility from version statements in its readme prose.
//!
//! The statement parser is the package-declared `readme_compatibility` plugin
//! operation; this module maps its result onto the manager's compatibility
//! model and persists the guess.

use super::{ModGameCompatibility, Path, AppError, state_directory, safe_name, read_mod_config_json, set_mod_game_compatibility};

/// Fill `game_compatibility` from readme prose after an import, unless the user
/// (or a catalog) supplied an explicit, confirmed value. A stale unconfirmed
/// readme guess is replaced or cleared on re-import.
pub(crate) fn apply_readme_compat_heuristic(
    game_root: &Path,
    mod_id: &str,
    source_root: &Path,
) -> Result<(), AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let config = read_mod_config_json(&path)?;
    let heuristic_existing = config
        .game_compatibility
        .as_ref()
        .map(|compatibility| {
            compatibility.origin == crate::model::GameCompatOrigin::Readme && !compatibility.confirmed
        })
        .unwrap_or(false);
    if config.game_compatibility.is_some() && !heuristic_existing
    {
        return Ok(());
    }
    let context = crate::game::GameContext::resolve(game_root);
    let Some(plugin) = context.plugin_for_operation(crate::capabilities::PluginOperation::ReadmeCompatibility)
    else
    {
        return Ok(());
    };
    let adapter = context.game_identity();
    let detected = adapter.as_deref().and_then(|adapter| {
        super::super::readme_scan::readme_documents(source_root)
            .iter()
            .find_map(|(name, text)| {
                let payload = serde_json::json!({
                    "adapter": adapter,
                    "name": name,
                    "text": text,
                });
                let response = match crate::adapter_codecs::CodecSet::invoke_plugin(
                    plugin,
                    game_root,
                    crate::capabilities::PluginOperation::ReadmeCompatibility.id(),
                    &payload,
                )
                {
                    Ok(response) => response,
                    Err(error) =>
                    {
                        crate::logging::log_warn!(
                            "readme compatibility plugin `{}` failed: {error}",
                            plugin.id
                        );
                        return None;
                    }
                };
                let value = response.get("compatibility")?;
                if value.is_null()
                {
                    return None;
                }
                return serde_json::from_value::<ModGameCompatibility>(value.clone()).ok();
            })
    });
    match (detected, heuristic_existing)
    {
        (Some(compatibility), _) =>
        {
            set_mod_game_compatibility(game_root, mod_id, Some(&compatibility))?;
        }
        (None, true) =>
        {
            set_mod_game_compatibility(game_root, mod_id, None)?;
        }
        (None, false) => {}
    }
    return Ok(());
}
