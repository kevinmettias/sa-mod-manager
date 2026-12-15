//! Line-level YAML syntax: `key: value` splitting, `- item` detection and comment stripping.

/// One `key: value` line, already split.
pub(super) struct KeyLine<'a>
{
    pub(super) key: &'a str,
    pub(super) value: Option<&'a str>,
}

/// Split `key: value` at the first colon outside quotes. The value is `None`
/// when nothing (or only whitespace) follows the colon.
pub(super) fn split_key(content: &str) -> Option<(&str, Option<&str>)>
{
    let mut quote: Option<char> = None;
    for (index, character) in content.char_indices()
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
            None if character == ':' => return split_at_key(content, index),
            None =>
            {}
        }
    }
    return None;
}

pub(super) fn split_at_key(content: &str, colon: usize) -> Option<(&str, Option<&str>)>
{
    let (key, from_colon) = content.split_at_checked(colon)?;
    let key = key.trim();
    if key.is_empty()
    {
        return None;
    }
    let value = from_colon.strip_prefix(':')?.trim();
    if value.is_empty()
    {
        return Some((key, None));
    }
    return Some((key, Some(value)));
}

/// A `- item` line, returning the text after the dash. Only a dash followed by
/// whitespace (or alone) is a list item.
pub(super) fn list_item(content: &str) -> Option<&str>
{
    let rest = content.strip_prefix('-')?;
    if rest.is_empty()
    {
        return Some("");
    }
    if rest.starts_with([' ', '\t'])
    {
        return Some(rest.trim_start());
    }
    return None;
}

/// Drop a YAML comment: `#` at the start of a value or after whitespace,
/// outside quotes. A `#` inside a quoted or unspaced name is kept.
pub(super) fn strip_comment(raw: &str) -> &str
{
    let mut quote: Option<char> = None;
    let mut previous_whitespace = true;
    for (index, character) in raw.char_indices()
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
            None if character == '#' && previous_whitespace =>
            {
                return raw[..index].trim_end();
            }
            None =>
            {}
        }
        previous_whitespace = character.is_whitespace();
    }
    return raw;
}
