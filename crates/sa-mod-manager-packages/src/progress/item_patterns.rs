//! The patterns by which a package names several items of its checklist at once.

/// Whether `text` is what `pattern` says, where `*` stands for any characters.
pub(crate) fn matches_pattern(pattern: &str, text: &str) -> bool
{
    let Some((start, rest)) = pattern.split_once('*') else
    {
        return pattern == text;
    };
    let Some(text) = text.strip_prefix(start) else
    {
        return false;
    };
    let tails = text.char_indices().map(|(at, _)| return at).chain(std::iter::once(text.len()));
    return tails.into_iter().any(|at| return text.get(at..).is_some_and(|tail| return matches_pattern(rest, tail)));
}

#[cfg(test)]
mod tests
{
    use super::matches_pattern;

    #[test]
    fn a_star_stands_for_any_characters()
    {
        for (pattern, text) in [("a/b", "a/b"), ("a/*", "a/b"), ("*/b", "a/b"), ("a/x*z", "a/xyz"), ("a/x*", "a/x"), ("*", "")]
        {
            assert!(matches_pattern(pattern, text), "`{pattern}` `{text}`");
        }
        for (pattern, text) in [("a/b", "a/bc"), ("a/*", "ab/c"), ("a/x*z", "a/xy"), ("*b", "a/c")]
        {
            assert!(!matches_pattern(pattern, text), "`{pattern}` `{text}`");
        }
    }
}
