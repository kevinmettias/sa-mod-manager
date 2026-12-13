use crate::prelude::*;

/// One line of a text file and its 1-based line number. `section` names the
/// `[Section]` the line sits in, when the file uses INI-style headers, so two
/// equal keys in different sections never pair as one override.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct LineAt
{
    pub(crate) line: usize,
    pub(crate) text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) section: Option<String>,
    /// This line's pairing key repeats in its source document (timecyc rows
    /// share their first token, for example), so pairing it with the other
    /// side would be a guess.
    #[serde(skip_serializing_if = "is_false_flag")]
    pub(crate) ambiguous_key: bool,
}

fn is_false_flag(value: &bool) -> bool
{
    return !*value;
}

/// Whether comment-only lines take part in a text comparison.
#[derive(Clone, Copy)]
enum CommentPolicy
{
    Skip,
    Keep,
}

impl CommentPolicy
{
    fn is_skipping(self) -> bool
    {
        return matches!(self, CommentPolicy::Skip);
    }
}

/// Lines that exist in `left` but nowhere in `right` (first occurrence only),
/// with their line numbers. This is the cheap "what does this file say that
/// the other does not" view: it ignores ordering and repeated lines, which is
/// what a settings-style config comparison needs and keeps the scan linear for
/// large files.
pub(crate) fn lines_unique_to(left: &str, right: &str) -> Vec<LineAt>
{
    return unique_lines(left, right, CommentPolicy::Keep);
}

/// Like [`lines_unique_to`] but ignores comment-only lines. Config formats
/// (`alsoft.ini`, `*.cfg`, `.ini`) use `#`, `;` and `//` for prose that does
/// not change behaviour; comparing it would bury the settings that matter.
pub(crate) fn config_lines_unique_to(left: &str, right: &str) -> Vec<LineAt>
{
    return unique_lines(left, right, CommentPolicy::Skip);
}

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

fn strip_inline_comment(value: &str) -> &str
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
fn is_inline_comment(rest: &str) -> bool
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
fn canonical_decimal(value: &str) -> Option<String>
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

fn has_one_decimal_point(body: &str) -> bool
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

/// The `[Section]` name a trimmed line introduces, if it is a header. Text
/// after the closing bracket is ignored: real ENB configs spell headers as
/// `[LIGHT1] // sirens`, and treating the whole line as the name would put
/// every following setting in the previous section.
pub(crate) fn section_header_name(line: &str) -> Option<&str>
{
    let inner = line.trim().strip_prefix('[')?;
    let close = inner.find(']')?;
    let name = inner[..close].trim();
    return if name.is_empty() { None } else { Some(name) };
}

/// Pair changed lines by their key: the text before `=`/`:` when present,
/// otherwise the first whitespace-separated token. A line inside an INI section
/// pairs only with the same key in the same section. Config records (`APC
/// 13000.0 ...`) and settings (`format=float32`) then read as "winner overrides
/// this record" instead of two unrelated line numbers a reader must match by
/// eye.
pub(crate) fn pair_lines_by_key(winner: &[LineAt], loser: &[LineAt]) -> Vec<LinePair>
{
    // Only an unambiguous key pairs. Token tables such as timecyc.dat repeat
    // their first token ten times, and pairing the first winner line with the
    // first loser line of that token invents an override between unrelated
    // records; repeated keys are reported one-sided instead.
    let mut winner_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut loser_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut loser_by_key: BTreeMap<String, &LineAt> = BTreeMap::new();
    for line in winner
    {
        *winner_counts.entry(pair_identity(line)).or_insert(0) += 1;
    }
    for line in loser
    {
        let identity = pair_identity(line);
        *loser_counts.entry(identity.clone()).or_insert(0) += 1;
        loser_by_key.entry(identity).or_insert(line);
    }
    let unambiguous = |identity: &str| {
        winner_counts.get(identity) == Some(&1) && loser_counts.get(identity) == Some(&1)
    };
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut pairs = Vec::new();
    for line in winner
    {
        let key = pair_identity(line);
        let paired = if unambiguous(&key) && !line.ambiguous_key
        {
            loser_by_key
                .get(&key)
                .filter(|other| !other.ambiguous_key)
                .map(|other| (*other).clone())
        }
        else
        {
            None
        };
        if paired.is_some()
        {
            used.insert(key);
        }
        pairs.push(LinePair {
            key: pair_display(line),
            winner: Some(line.clone()),
            loser: paired,
        });
    }
    for line in loser
    {
        if used.contains(&pair_identity(line))
        {
            continue;
        }
        pairs.push(LinePair {
            key: pair_display(line),
            winner: None,
            loser: Some(line.clone()),
        });
    }
    return pairs;
}

/// A changed line's identity for pairing: `Section/Key` when the line sits in
/// an INI section, the bare key otherwise. Sections and keys compare
/// case-insensitively (INI semantics); the display label keeps the file's own
/// spelling.
fn pair_identity(line: &LineAt) -> String
{
    return pair_key(line.section.as_deref(), &line.text);
}

fn pair_display(line: &LineAt) -> String
{
    let key = line_key(&line.text);
    return match &line.section
    {
        Some(section) => format!("{section}/{key}"),
        None => key,
    };
}

fn is_ignorable_line(line: &str, comments: CommentPolicy) -> bool
{
    let line = line.trim();
    if line.is_empty()
    {
        return true;
    }
    return comments.is_skipping()
        && (line.starts_with('#') || line.starts_with(';') || line.starts_with("//"));
}

fn unique_lines(left: &str, right: &str, comments: CommentPolicy) -> Vec<LineAt>
{
    let right_lines = sectioned_identities(right, comments);
    let left_key_counts = pair_key_counts(left);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut unique = Vec::new();
    let mut section: Option<String> = None;
    for (index, line) in left.lines().enumerate()
    {
        let trimmed = line.trim();
        if let Some(name) = section_header_name(trimmed)
        {
            section = Some(name.to_string());
        }
        if is_ignorable_line(trimmed, comments)
        {
            continue;
        }
        let identity = line_identity(section.as_deref(), trimmed, comments);
        if right_lines.contains(&identity) || !seen.insert(identity)
        {
            continue;
        }
        let pair = pair_key(section.as_deref(), trimmed);
        unique.push(LineAt {
            line: index + 1,
            text: trimmed.to_string(),
            section: section.clone(),
            ambiguous_key: left_key_counts.get(&pair).copied().unwrap_or(0) > 1,
        });
    }
    return unique;
}

/// The identities of every non-ignorable line, keyed with its section when the
/// comparison is a config one. A settings file may legally repeat a key under
/// different sections; those lines are different settings, not the same one.
fn sectioned_identities(text: &str, comments: CommentPolicy) -> BTreeSet<String>
{
    let mut identities = BTreeSet::new();
    let mut section: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(name) = section_header_name(trimmed)
        {
            section = Some(name.to_string());
        }
        if is_ignorable_line(trimmed, comments)
        {
            continue;
        }
        let line_identity_value = line_identity(section.as_deref(), trimmed, comments);
        identities.insert(line_identity_value);
    }
    return identities;
}

fn line_identity(section: Option<&str>, line: &str, comments: CommentPolicy) -> String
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

/// One changed line from each side, paired by key when both sides carry it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinePair
{
    pub(crate) key: String,
    pub(crate) winner: Option<LineAt>,
    pub(crate) loser: Option<LineAt>,
}

/// The key/value identity of a setting line: spacing around the separator and
/// a trailing inline `//` comment do not make two lines different settings.
/// Lines without a separator carry the same meaning whatever their field
/// spacing, so token tables (`handling.dat`, `.ide` records, timecyc rows)
/// compare after runs of whitespace are collapsed. A section header compares
/// by its bracketed name, not by trailing prose.
fn setting_identity(line: &str) -> String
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

fn split_setting_line(line: &str) -> Option<(&str, &str)>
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
fn normalized_tokens(line: &str) -> String
{
    return line.split_whitespace().collect::<Vec<_>>().join(" ");
}

fn pair_key(section: Option<&str>, text: &str) -> String
{
    let key = line_key(text).to_ascii_lowercase();
    return match section
    {
        Some(section) => format!("{}/{key}", section.to_ascii_lowercase()),
        None => key,
    };
}

/// How often each pairing key occurs in a whole document, so a key repeated in
/// the source (timecyc rows share their first token) is never paired by guess.
fn pair_key_counts(text: &str) -> BTreeMap<String, usize>
{
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut section: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(name) = section_header_name(trimmed)
        {
            section = Some(name.to_string());
            continue;
        }
        if trimmed.is_empty()
        {
            continue;
        }
        let key = pair_key(section.as_deref(), trimmed);
        *counts.entry(key).or_insert(0) += 1;
    }
    return counts;
}

fn line_key(text: &str) -> String
{
    let trimmed = text.trim();
    for separator in ['=', ':']
    {
        if let Some((key, _)) = trimmed.split_once(separator)
        {
            let key = key.trim();
            if !key.is_empty()
            {
                return key.to_string();
            }
        }
    }
    return trimmed
        .split_whitespace()
        .next()
        .unwrap_or(trimmed)
        .to_string();
}
