//! The key/value line grammar shared by key operations and conflict diffs.

/// The pieces of a `key <separator> value` line. The original separator text is
/// kept so a replacement preserves the file's spacing style.
pub(super) struct KeyLineParts<'a>
{
    pub(super) prefix: &'a str,
    pub(super) key: &'a str,
    pub(super) separator: &'a str,
    pub(super) value: &'a str,
}

/// The key and value of one key/value line, using the same grammar patches
/// apply. Lets a conflict diff become a ready-to-apply `set-key` operation.
pub(crate) fn key_value_of_line(line: &str) -> Option<(String, String)>
{
    let parts = parse_key_line(line)?;
    return Some((parts.key.to_string(), parts.value.to_string()));
}

/// Split a key/value line into its parts, accepting `key=value`,
/// `key: value` (colon only before the first whitespace) and
/// whitespace-separated token tables. Comments and section headers are skipped.
pub(super) fn parse_key_line(line: &str) -> Option<KeyLineParts<'_>>
{
    let trimmed = line.trim_start();
    let is_special = trimmed.is_empty()
        || trimmed.starts_with('[')
        || trimmed.starts_with('#')
        || trimmed.starts_with(';')
        || trimmed.starts_with("//");
    if is_special
    {
        return None;
    }
    let prefix = &line[..line.len().saturating_sub(trimmed.len())];
    if let Some(index) = trimmed.find('=')
    {
        return split_key_parts(prefix, trimmed, index, 1);
    }
    // A ':' is only a key separator before the first whitespace; a later one is
    // part of the value (a URL or a Windows path).
    let colon = trimmed
        .find(':')
        .filter(|index| !trimmed[..*index].contains(char::is_whitespace));
    if let Some(index) = colon
    {
        return split_key_parts(prefix, trimmed, index, 1);
    }
    let token_end = trimmed.find(char::is_whitespace)?;
    let key = &trimmed[..token_end];
    let rest = &trimmed[token_end..];
    let value = rest.trim_start();
    let separator_len = rest.len().saturating_sub(value.len());
    return Some(KeyLineParts {
        prefix,
        key,
        separator: &rest[..separator_len],
        value,
    });
}

pub(super) fn split_key_parts<'a>(
    prefix: &'a str,
    trimmed: &'a str,
    index: usize,
    separator_len: usize,
) -> Option<KeyLineParts<'a>>
{
    let key = trimmed[..index].trim_end();
    if key.is_empty()
    {
        return None;
    }
    let value_start = index.checked_add(separator_len)?;
    let value = trimmed.get(value_start..)?.trim_start();
    // The value is a suffix of `trimmed`; the separator runs from the key to it.
    let separator_end = trimmed.len().saturating_sub(value.len());
    return Some(KeyLineParts {
        prefix,
        key,
        separator: trimmed.get(key.len()..separator_end)?,
        value,
    });
}
