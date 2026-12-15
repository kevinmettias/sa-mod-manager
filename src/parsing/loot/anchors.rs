//! Resolving the YAML anchors and aliases a LOOT masterlist uses for shared ordering values.

use std::collections::BTreeMap;

/// Replace the YAML anchors/aliases a LOOT masterlist uses for shared ordering
/// values. An anchor on a scalar (`group: &g UI`) or a flow list
/// (`after: &base [a, b]`) is recorded; a later `*name` is expanded, splicing a
/// flow list into another flow list. Mapping anchors (`- &message`) carry the
/// message objects this reader ignores and are left untouched.
pub(super) fn resolve_loot_anchors(text: &str) -> String
{
    let mut anchors: BTreeMap<String, String> = BTreeMap::new();
    let mut resolved = String::with_capacity(text.len());
    for raw in text.lines()
    {
        let mut line = raw.to_string();
        if let Some((name, value, cleaned)) = take_anchor(&line)
        {
            line = cleaned;
            let value = value.trim();
            if !value.is_empty()
            {
                anchors.insert(name, value.to_string());
            }
        }
        let expand_aliases_value = expand_aliases(&line, &anchors);
        resolved.push_str(&expand_aliases_value);
        resolved.push('\n');
    }
    return resolved;
}

/// Find the first unquoted anchor on a line and return its name, its value text
/// (the remainder of the line after the anchor) and the line with the anchor
/// token removed.
pub(super) fn take_anchor(line: &str) -> Option<(String, String, String)>
{
    let index = find_unquoted(line, '&')?;
    let (before, anchored) = line.split_at_checked(index)?;
    let rest = anchored.strip_prefix('&')?;
    let name_len = rest
        .chars()
        .take_while(|character| {
            character.is_ascii_alphanumeric() || *character == '_' || *character == '-'
        })
        .count();
    if name_len == 0
    {
        return None;
    }
    let (name, after_name) = rest.split_at_checked(name_len)?;
    let value = after_name.trim_start().to_string();
    let mut cleaned = String::with_capacity(line.len());
    cleaned.push_str(before);
    cleaned.push_str(after_name.trim_start());
    return Some((name.to_string(), value, cleaned));
}

pub(super) fn find_unquoted(text: &str, target: char) -> Option<usize>
{
    let mut quote: Option<char> = None;
    for (index, character) in text.char_indices()
    {
        if let Some(active) = quote
        {
            if character == active
            {
                quote = None;
            }
            continue;
        }
        if character == '\'' || character == '"'
        {
            quote = Some(character);
            continue;
        }
        if character == target
        {
            return Some(index);
        }
    }
    return None;
}

/// Expand `*name` aliases outside quoted scalars. Inside a flow list, an alias
/// of a flow list contributes that list's items rather than a nested list.
pub(super) fn expand_aliases(line: &str, anchors: &BTreeMap<String, String>) -> String
{
    if !line.contains('*') || anchors.is_empty()
    {
        return line.to_string();
    }
    let characters: Vec<char> = line.chars().collect();
    let mut result = String::with_capacity(line.len());
    let mut quote: Option<char> = None;
    let mut index = 0usize;
    while let Some(&character) = characters.get(index)
    {
        if let Some(active) = quote
        {
            result.push(character);
            if character == active
            {
                quote = None;
            }
            index = index.saturating_add(1);
            continue;
        }
        if character == '\'' || character == '"'
        {
            quote = Some(character);
            result.push(character);
            index = index.saturating_add(1);
            continue;
        }
        if character != '*'
        {
            result.push(character);
            index = index.saturating_add(1);
            continue;
        }
        let following = characters.get(index.saturating_add(1)..).unwrap_or_default();
        let name_len = following
            .iter()
            .take_while(|candidate| {
                candidate.is_ascii_alphanumeric() || **candidate == '_' || **candidate == '-'
            })
            .count();
        if name_len == 0
        {
            result.push(character);
            index = index.saturating_add(1);
            continue;
        }
        let name: String = following.iter().take(name_len).collect();
        let Some(value) = anchors.get(&name) else {
            result.push(character);
            index = index.saturating_add(1);
            continue;
        };
        let before: String = characters.iter().take(index).collect();
        let inside_flow = before.rfind('[').is_some_and(|open| {
            before.rfind(']').is_none_or(|close| open > close)
        });
        let flow_value = value.starts_with('[') && value.ends_with(']');
        if inside_flow && flow_value
        {
            let inner = value.trim_start_matches('[').trim_end_matches(']').trim();
            result.push_str(inner);
        }
        else
        {
            result.push_str(value);
        }
        index = index.saturating_add(1).saturating_add(name_len);
    }
    return result;
}
