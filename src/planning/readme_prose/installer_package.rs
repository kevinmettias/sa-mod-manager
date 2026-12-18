//! Names of installer packages the adapter's own tool applies (`Example.oiv`).

use crate::game::GameAdapterId;

/// Whether a name (quoted or bare) is an installer package the adapter's own
/// tool applies (`Example.oiv`).
pub(crate) fn is_installer_name(span: &str, adapter: Option<GameAdapterId>) -> bool
{
    let cleaned = span.trim_matches(|character: char| {
        !character.is_alphanumeric() && character != '.' && character != '_' && character != '-'
    });
    let Some((_, extension)) = cleaned.rsplit_once('.') else
    {
        return false;
    };
    let extension = extension.trim_matches(|character: char| !character.is_ascii_alphanumeric());
    return match adapter
    {
        Some(adapter) => adapter.is_installer_package_extension(extension),
        // Without a resolved adapter only the vendor-neutral OpenIV package
        // name is recognized as an installer package.
        None => extension.eq_ignore_ascii_case("oiv"),
    };
}
