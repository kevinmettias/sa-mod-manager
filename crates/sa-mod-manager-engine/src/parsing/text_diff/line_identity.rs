//! The identity a line compares by: setting key and canonical value for configs, whitespace-normalized tokens otherwise.

use super::{CommentPolicy, section_header_name, comparable_setting_value};

pub(super) fn line_identity(section: Option<&str>, line: &str, comments: CommentPolicy) -> String
{
    if !comments.is_skipping()
    {
        return normalized_tokens(line);
    }
    let Some(section) = section else
    {
        return setting_identity(line);
    };
    return format!("{section}\u{0}{}", setting_identity(line));
}

/// The key/value identity of a setting line: spacing around the separator and
/// a trailing inline `//` comment do not make two lines different settings.
/// Lines without a separator carry the same meaning whatever their field
/// spacing, so token tables (`handling.dat`, `.ide` records, timecyc rows)
/// compare after runs of whitespace are collapsed. A section header compares
/// by its bracketed name, not by trailing prose.
pub(super) fn setting_identity(line: &str) -> String
{
    if let Some(name) = section_header_name(line)
    {
        return format!("[{name}]");
    }
    let Some((key, value)) = split_setting_line(line) else
    {
        return normalized_tokens(line);
    };
    return format!(
        "{}\u{0}{}",
        key.to_ascii_lowercase(),
        comparable_setting_value(value)
    );
}

pub(super) fn split_setting_line(line: &str) -> Option<(&str, &str)>
{
    for separator in ['=', ':']
    {
        if let Some((key, value)) = line.split_once(separator)
        {
            let key = key.trim();
            if !key.is_empty()
            {
                return Some((key, value.trim()));
            }
        }
    }
    return None;
}

/// A token-table line compared by its fields, not by column alignment: mod
/// authors realign and re-space `handling.dat` rows freely, and only the
/// fields carry meaning.
pub(super) fn normalized_tokens(line: &str) -> String
{
    return line.split_whitespace().collect::<Vec<_>>().join(" ");
}
