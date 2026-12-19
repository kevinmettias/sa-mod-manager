//! Refusing a profile bundle or wrap that a manager export made for another game.

use super::{Path, AppError, GameAdapterId, GameContext};

/// Refuse content a manager export made for another game: a profile bundle's
/// or a `.wrap`'s install targets are the folders of the game it names, which
/// `game_root`'s game does not read. Content naming no game, a compiled game
/// id this build does not know, or a folder no game is detected in is not
/// refused.
pub(crate) fn refuse_content_for_another_game(made_for: Option<&str>, game_root: &Path, what: &str) -> Result<(), AppError>
{
    let Some(made_for) = made_for.map(str::trim).filter(|text| !text.is_empty()) else
    {
        return Ok(());
    };
    let context = GameContext::resolve(game_root);
    let (target_identity, target_display, target_is_external) = if let Some(install) = context.install.as_ref()
    {
        (
            install.adapter.as_str().to_string(),
            install.display_name.clone(),
            false,
        )
    }
    else if let Some(external) = context.external_install()
    {
        (
            external.game.as_str().to_string(),
            external.display_name,
            true,
        )
    }
    else
    {
        return Ok(());
    };
    if made_for.eq_ignore_ascii_case(&target_identity)
    {
        return Ok(());
    }
    let made_for_adapter = GameAdapterId::from_key(made_for)
        .or_else(|| GameAdapterId::from_key(&made_for.to_ascii_lowercase()));
    let made_for_package = if made_for_adapter.is_none()
    {
        package_game_display_name(made_for)
    }
    else
    {
        None
    };
    if made_for_adapter.is_none() && made_for_package.is_none() && !target_is_external
    {
        return Ok(());
    }
    let made_for_display = made_for_adapter
        .map(|adapter| adapter.display_name())
        .unwrap_or_else(|| made_for_package.as_deref().unwrap_or(made_for));
    return Err(AppError::Usage(format!(
        "this {what} is for {}, and {} is a {} folder; import it into a {} folder",
        made_for_display,
        game_root.display(),
        target_display,
        made_for_display
    )));
}

/// The display name of a loaded package whose open game id is `game_id`, when
/// package roots are available.
fn package_game_display_name(game_id: &str) -> Option<String>
{
    let roots = crate::capabilities::platform_package_roots().ok()?;
    let packages = crate::capabilities::load_packages(&roots).ok()?;
    for record in packages.records()
    {
        let crate::capabilities::PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if package.game.as_str().eq_ignore_ascii_case(game_id)
        {
            return Some(
                package
                    .metadata
                    .as_ref()
                    .and_then(|metadata| metadata.name.clone())
                    .unwrap_or_else(|| package.game.as_str().to_string()),
            );
        }
    }
    return None;
}
