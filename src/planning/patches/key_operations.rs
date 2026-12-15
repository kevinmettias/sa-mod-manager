//! Applying one set-key or remove-key patch, with section scoping and key insertion.

use super::{LinePatch, section_header_name, parse_key_line};

/// The separator a newly inserted key uses: `=` in files that already use it
/// (INI/CFG), whitespace otherwise (handling.dat and other token tables).
pub(super) fn inferred_separator(text: &str) -> &'static str
{
    for line in text.lines()
    {
        if line.contains('=')
        {
            return "=";
        }
    }
    return " ";
}

pub(super) fn patch_label(patch: &LinePatch) -> String
{
    let key = patch.key.as_deref().unwrap_or_default();
    return match patch.section.as_deref()
    {
        Some(section) => format!("[{section}] {key}"),
        None => key.to_string(),
    };
}

pub(super) fn is_section_match(wanted: Option<&str>, current: Option<&str>) -> bool
{
    return match wanted
    {
        None => true,
        Some(wanted) => current.is_some_and(|current| current.eq_ignore_ascii_case(wanted)),
    };
}

pub(super) fn try_apply_set_key(lines: &mut Vec<String>, patch: &LinePatch, default_separator: &str) -> bool
{
    let key = patch.key.as_deref().unwrap_or_default();
    let value = patch.value.as_deref().unwrap_or_default();
    let wanted_section = patch.section.as_deref();
    let mut current_section: Option<String> = None;
    let mut replaced = false;
    for line in lines.iter_mut()
    {
        if let Some(section) = section_header_name(line)
        {
            current_section = Some(section.to_string());
            continue;
        }
        if !is_section_match(wanted_section, current_section.as_deref())
        {
            continue;
        }
        let Some(parts) = parse_key_line(line) else {
            continue;
        };
        if !parts.key.eq_ignore_ascii_case(key)
        {
            continue;
        }
        let replacement = format!("{}{}{}{}", parts.prefix, parts.key, parts.separator, value);
        *line = replacement;
        replaced = true;
    }
    if !replaced
    {
        insert_key_line(
            lines,
            InsertedKey {
                key,
                value,
                section: wanted_section,
                separator: default_separator,
            },
        );
    }
    return true;
}

pub(super) fn remove_key_lines(lines: &mut Vec<String>, patch: &LinePatch) -> usize
{
    let key = patch.key.as_deref().unwrap_or_default();
    let wanted_section = patch.section.as_deref();
    let mut current_section: Option<String> = None;
    let before = lines.len();
    lines.retain(|line| {
        if let Some(section) = section_header_name(line)
        {
            current_section = Some(section.to_string());
            return true;
        }
        if !is_section_match(wanted_section, current_section.as_deref())
        {
            return true;
        }
        let Some(parts) = parse_key_line(line) else {
            return true;
        };
        return !parts.key.eq_ignore_ascii_case(key);
    });
    return before.saturating_sub(lines.len());
}

/// One key line to append when no existing line matched.
pub(super) struct InsertedKey<'a>
{
    pub(super) key: &'a str,
    pub(super) value: &'a str,
    pub(super) section: Option<&'a str>,
    pub(super) separator: &'a str,
}

pub(super) fn insert_key_line(lines: &mut Vec<String>, inserted: InsertedKey<'_>)
{
    let new_line = format!("{}{}{}", inserted.key, inserted.separator, inserted.value);
    let Some(section) = inserted.section else {
        lines.push(new_line);
        return;
    };
    let mut header_index: Option<usize> = None;
    let mut insert_at = lines.len();
    for (index, line) in lines.iter().enumerate()
    {
        let Some(name) = section_header_name(line) else {
            continue;
        };
        if header_index.is_some()
        {
            insert_at = index;
            break;
        }
        if name.eq_ignore_ascii_case(section)
        {
            header_index = Some(index);
        }
    }
    if header_index.is_some()
    {
        lines.insert(insert_at, new_line);
        return;
    }
    // The section does not exist yet: add it at the end so the key has a home.
    if !lines.is_empty()
    {
        lines.push(String::new());
    }
    lines.push(format!("[{section}]"));
    lines.push(new_line);
}
