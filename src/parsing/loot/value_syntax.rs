//! Value-level YAML syntax: inline flow lists and quoted scalars.

pub(super) fn flow_items(value: &str) -> Vec<String>
{
    let value = value.trim();
    if value.starts_with('[')
    {
        let inner = value.trim_start_matches('[');
        let inner = inner.strip_suffix(']').unwrap_or(inner);
        return split_flow(inner)
            .into_iter()
            .filter_map(unquote_value)
            .collect();
    }
    return unquote_value(value).into_iter().collect();
}

pub(super) fn split_flow(inner: &str) -> Vec<&str>
{
    let mut parts = Vec::new();
    let mut quote: Option<char> = None;
    let mut start = 0usize;
    for (index, character) in inner.char_indices()
    {
        match quote
        {
            Some(active) =>
            {
                if character == active
                {
                    quote = None;
                }
            }
            None if character == '\'' || character == '"' => quote = Some(character),
            None if character == ',' =>
            {
                parts.push(inner.get(start..index).unwrap_or_default());
                start = index.saturating_add(1);
            }
            None =>
            {}
        }
    }
    parts.push(inner.get(start..).unwrap_or_default());
    return parts;
}

/// Strip one layer of matching single or double quotes; single-quoted YAML
/// escapes an inner quote by doubling it.
pub(super) fn unquote_value(value: &str) -> Option<String>
{
    let value = value.trim();
    if value.is_empty()
    {
        return None;
    }
    if let Some(inner) = quoted_inner(value, '\'')
    {
        return Some(inner.replace("''", "'"));
    }
    if let Some(inner) = quoted_inner(value, '"')
    {
        return Some(
            inner
                .replace("\\\"", "\"")
                .replace("\\\\", "\\"),
        );
    }
    return Some(value.to_string());
}

/// The text between a matching pair of `quote` characters that wraps `value`,
/// or `None` when `value` is not wrapped in that pair.
pub(super) fn quoted_inner(value: &str, quote: char) -> Option<&str>
{
    return value.strip_prefix(quote)?.strip_suffix(quote);
}
