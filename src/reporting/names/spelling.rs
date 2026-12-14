//! Spelling-insensitive forms of a name for comparison: compacted, word-spaced, and the parenthesized check.


pub(crate) fn is_parenthesized_name(name: &str) -> bool
{
    let trimmed = name.trim();
    return trimmed.starts_with('(') && trimmed.ends_with(')');
}

/// The alphanumeric-only lowercase form of a name, so "Wheel Detach" and
/// "WheelDetach" compare equal.
pub(crate) fn compact_name(name: &str) -> String
{
    return name
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .map(|character| character.to_ascii_lowercase())
        .collect();
}

/// A name reduced to lowercase alphanumeric words, for comparing a readme's
/// prose to a package folder or file name ("Wheel Detach" == "wheeldetach"
/// only when compacted separately; this keeps the words spaced).
pub(crate) fn name_words(name: &str) -> String
{
    return name
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
}
