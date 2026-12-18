//! Names of installer packages the adapter's own tool applies (`Example.oiv`).

use crate::game::{GameAdapterId, GameContext};

/// Whether a name (quoted or bare) is an installer package the game's tool
/// applies (`Example.oiv`), using the loaded package's compatibility rules
/// when present and the compiled adapter rule otherwise.
pub(crate) fn is_installer_name(
    span: &str,
    context: &GameContext,
    adapter: Option<GameAdapterId>,
) -> bool
{
    let cleaned = span.trim_matches(|character: char| {
        !character.is_alphanumeric() && character != '.' && character != '_' && character != '-'
    });
    let Some((_, extension)) = cleaned.rsplit_once('.') else
    {
        return false;
    };
    let extension = extension.trim_matches(|character: char| !character.is_ascii_alphanumeric());
    return context.is_installer_package_extension(adapter, extension);
}
