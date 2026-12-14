//! Folder names that mark documentation, translations, superseded versions or reference copies rather than install content.


/// Folder names whose contents are documentation or examples rather than
/// installable payload. Whole tokens are matched, so a real mod folder such as
/// `ExampleMod` is not caught but `advanced_plugin_management_example` is.
pub(crate) fn is_documentation_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| {
            matches!(
                token,
                "example"
                    | "examples"
                    | "sample"
                    | "samples"
                    | "template"
                    | "templates"
                    | "docs"
                    | "documentation"
            )
        });
}

/// A folder that offers translations (`Translation`, `(translation)`,
/// `Localization`, Portuguese `Tradução`). The language folders inside are the
/// choices; the container itself must not install by default.
pub(crate) fn is_translation_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let trimmed = lower.trim_matches(|character: char| !character.is_alphanumeric());
    return matches!(
        trimmed,
        "translation"
            | "translations"
            | "localization"
            | "localisation"
            | "tradução"
            | "traduções"
            | "traducao"
            | "traducoes"
            | "languages"
            | "lang"
    );
}

/// A folder that is exactly a superseded-version word (`Old`, `(old)`,
/// `Older`, `Previous`, `Outdated`, `Legacy`). Unlike a versioned reference
/// tree (`Old Versions`) or a backup, this offers the previous build as a
/// choice, so callers treat it as an option rather than documentation.
pub(crate) fn is_superseded_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    return tokens.len() == 1
        && matches!(tokens[0], "old" | "older" | "previous" | "outdated" | "legacy");
}

/// Folder names holding superseded or copied material rather than install
/// content: an `Old Versions` tree offers a downgrade as if it were a choice,
/// and a `Backup` folder is a stale copy. A caller that knows the folder is
/// explicitly optional (an `Optionals/…/Older versions` entry) keeps it.
pub(crate) fn is_reference_folder_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    // `Old Versions`, `Previous Versions`, and the abbreviated `Old ver. 1.9.3`
    // all name a superseded tree.
    if has_superseded_version_prefix(&tokens)
    {
        return true;
    }
    return tokens
        .iter()
        .any(|token| matches!(*token, "backup" | "backups"));
}

/// Whether a name's first two tokens are a superseded word and a version word.
pub(super) fn has_superseded_version_prefix(tokens: &[&str]) -> bool
{
    let is_superseded_word = |token: &str| {
        matches!(token, "old" | "older" | "previous" | "outdated")
    };
    let is_version_word = |token: &str| matches!(token, "version" | "versions" | "ver" | "vers");
    let superseded = tokens.first().is_some_and(|token| is_superseded_word(token));
    let versioned = tokens.get(1).is_some_and(|token| is_version_word(token));
    return superseded && versioned;
}
