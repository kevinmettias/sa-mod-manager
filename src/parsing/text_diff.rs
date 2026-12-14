use crate::prelude::*;

mod setting_value;
mod key_pairing;
mod unique_lines;
mod line_identity;

pub(crate) use self::setting_value::comparable_setting_value;
pub(crate) use self::key_pairing::{LinePair, pair_lines_by_key};
use self::key_pairing::{pair_key, pair_key_counts};
use self::unique_lines::unique_lines;
use self::line_identity::line_identity;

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

#[cfg(test)]
mod tests;
