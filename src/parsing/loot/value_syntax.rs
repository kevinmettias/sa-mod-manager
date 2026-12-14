//! Value-level YAML syntax: inline flow lists and quoted scalars.

/// A quoted LOOT value is wrapped in a matching pair of quotes.
pub(super) const QUOTE_PAIR_BYTES: usize = 2;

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
                parts.push(&inner[start..index]);
                start = index + 1;
            }
            None =>
            {}
        }
    }
    parts.push(&inner[start..]);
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
    if is_quoted(value, b'\'')
    {
        return Some(value[1..value.len() - 1].replace("''", "'"));
    }
    if is_quoted(value, b'"')
    {
        return Some(
            value[1..value.len() - 1]
                .replace("\\\"", "\"")
                .replace("\\\\", "\\"),
        );
    }
    return Some(value.to_string());
}

/// Whether `value` starts and ends with the same quote byte.
pub(super) fn is_quoted(value: &str, quote: u8) -> bool
{
    let bytes = value.as_bytes();
    return bytes.len() >= QUOTE_PAIR_BYTES && bytes[0] == quote && bytes[bytes.len() - 1] == quote;
}
