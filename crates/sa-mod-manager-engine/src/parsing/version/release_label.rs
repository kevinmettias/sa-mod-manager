//! Reading a release label before it is parsed: surrounding whitespace, a leading v and enclosing range brackets are dropped.

/// Normalize a release label: trim, drop a leading `v`, and strip range
/// brackets so `[1.2.3]` compares like `1.2.3`.
pub(super) fn normalize_release(text: &str) -> &str
{
    let trimmed = text.trim();
    let trimmed = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    return trimmed
        .trim_matches(|character| matches!(character, '[' | ']' | '(' | ')'))
        .trim();
}
