//! The comparable value a setting line carries: inline comments stripped and decimal spelling made canonical.

/// The value a setting carries, without a trailing inline comment, in a
/// canonical form for comparison. Two lines whose values match here set the
/// same thing even if their comments or decimal spelling differ, so `10` and
/// `10.00` are one setting (GTA IV's visualSettings mixes both). A comment
/// marker must be preceded by whitespace: `//` (ENB/FusionFix), `;`
/// (SkyGfx/RagDoll), or `#` followed by a space (CLEO plugins). A colour value
/// such as `Color = #FF00FF` is data, not a comment.
pub(crate) fn comparable_setting_value(value: &str) -> String
{
    let stripped = strip_inline_comment(value);
    return canonical_decimal(stripped).unwrap_or_else(|| stripped.to_string());
}

pub(super) fn strip_inline_comment(value: &str) -> &str
{
    for (index, _) in value.char_indices()
    {
        let after_whitespace = index > 0
            && value[..index]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace);
        if !after_whitespace
        {
            continue;
        }
        let rest = &value[index..];
        if is_inline_comment(rest)
        {
            return value[..index].trim_end();
        }
    }
    return value;
}

/// Whether the remainder of a value starts an inline comment. A marker has
/// already been required to follow whitespace by the caller.
pub(super) fn is_inline_comment(rest: &str) -> bool
{
    let Some(first) = rest.chars().next() else
    {
        return false;
    };
    return match first
    {
        '/' => rest.starts_with("//"),
        ';' => true,
        '#' =>
        {
            let bare = rest.len() == 1;
            let followed_by_space = rest.chars().nth(1).is_some_and(char::is_whitespace);
            return bare || followed_by_space;
        }
        _ => false,
    };
}

/// A plain decimal such as `10.00` or `-0.10`, written without redundant
/// leading or trailing zeros (`10`, `-0.1`). Values that are not a single
/// decimal number keep their text.
pub(super) fn canonical_decimal(value: &str) -> Option<String>
{
    let (sign, body) = match value.strip_prefix('-')
    {
        Some(rest) => ("-", rest),
        None => ("", value.strip_prefix('+').unwrap_or(value)),
    };
    if !has_one_decimal_point(body)
    {
        return None;
    }
    if !body.chars().all(|character| character.is_ascii_digit() || character == '.')
    {
        return None;
    }
    let (whole, fraction) = body.split_once('.')?;
    let fraction = fraction.trim_end_matches('0');
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let canonical = if fraction.is_empty() {
        whole.to_string()
    } else {
        let mut text = whole.to_string();
        text.push('.');
        text.push_str(fraction);
        text
    };
    if canonical == "0"
    {
        return Some("0".to_string());
    }
    return Some(format!("{sign}{canonical}"));
}

pub(super) fn has_one_decimal_point(body: &str) -> bool
{
    let mut seen = false;
    for character in body.chars()
    {
        if character != '.'
        {
            continue;
        }
        if seen
        {
            return false;
        }
        seen = true;
    }
    return seen;
}
