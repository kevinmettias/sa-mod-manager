//! Infers a mod's game-version compatibility from version statements in its readme prose.
//!
//! The statement parser lives in the independent `sa-mod-manager-gta-sa-readme`
//! crate; this module maps its result onto the manager's compatibility model
//! and persists the guess.

use super::{ModGameCompatibility, GameVersionRange, Path, AppError, state_directory, safe_name, read_mod_config_json, set_mod_game_compatibility};

/// A compatibility statement from one readme document: explicit version
/// mentions paired with "requires"/"works with" (supported) or "not
/// compatible"/"do not use" (unsupported). Always `origin: "readme"`,
/// unconfirmed, and `warn`-only, so a guess never blocks a run.
#[cfg(feature = "game-support")]
pub(crate) fn compat_from_readme_text(
    adapter: &str,
    name: &str,
    text: &str,
) -> Option<ModGameCompatibility>
{
    let parsed = sa_mod_manager_gta_sa_readme::compat_from_readme_text(name, text)?;
    let range = |statement: sa_mod_manager_gta_sa_readme::ReadmeStatement| {
        return GameVersionRange {
            adapter: Some(adapter.to_string()),
            variants: statement.variants,
            label: Some(statement.label),
            ..Default::default()
        };
    };
    return Some(ModGameCompatibility {
        supported: parsed.supported.into_iter().map(range).collect(),
        unsupported: parsed.unsupported.into_iter().map(range).collect(),
        mode: crate::model::GameCompatMode::Warn,
        origin: crate::model::GameCompatOrigin::Readme,
        confidence: parsed.confidence,
        evidence: Some(parsed.evidence),
        confirmed: false,
    });
}

/// A generic core build has no GTA SA readme parser.
#[cfg(not(feature = "game-support"))]
pub(crate) fn compat_from_readme_text(
    _adapter: &str,
    _name: &str,
    _text: &str,
) -> Option<ModGameCompatibility>
{
    return None;
}

/// Fill `game_compatibility` from readme prose after an import, unless the user
/// (or a catalog) supplied an explicit, confirmed value. A stale unconfirmed
/// readme guess is replaced or cleared on re-import.
#[cfg(feature = "game-support")]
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
    if !context.compiled_readme_heuristic_enabled()
    {
        return Ok(());
    }
    let adapter = context.game_identity();
    let detected = adapter.as_deref().and_then(|adapter| {
        super::super::readme_scan::readme_documents(source_root)
            .iter()
            .find_map(|(name, text)| compat_from_readme_text(adapter, name, text))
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

#[cfg(not(feature = "game-support"))]
pub(crate) fn apply_readme_compat_heuristic(
    _game_root: &Path,
    _mod_id: &str,
    _source_root: &Path,
) -> Result<(), AppError>
{
    return Ok(());
}
