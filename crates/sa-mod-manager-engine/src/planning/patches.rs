use crate::prelude::*;

mod profile_parsing;
mod byte_operations;
mod dispatch;
mod line_operations;
mod key_line;
mod key_operations;
mod set_key_batch;

pub use self::profile_parsing::parse_profile_patches;
pub use self::byte_operations::{ByteEdit, BytePatchOutcome, apply_byte_patches, byte_patches_between};
pub use self::key_line::key_value_of_line;
use self::dispatch::apply_line_patches_to_unmarked_text;
use self::line_operations::{replace_matching_lines, remove_matching_lines, insert_after_matching_lines};
use self::key_line::parse_key_line;
use self::key_operations::{inferred_separator, patch_label, is_section_match, try_apply_set_key, remove_key_lines, InsertedKey, insert_key_line};
use self::set_key_batch::{has_all_set_key_patches, apply_set_key_patches};

/// One edit a profile applies after materialization. Line operations match a
/// line by substring; key operations understand the common key/value line
/// shape (`key=value`, `key: value`, `key value...`) and optional `[Section]`
/// scopes. Game-specific understanding of the value lives in the rule the user
/// writes, not in the manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchOperation
{
    ReplaceLine,
    RemoveLine,
    InsertAfter,
    AppendLine,
    /// Replace a key's existing line, or append the key when it is absent.
    SetKey,
    /// Remove every line carrying a key (within its section when given).
    RemoveKey,
    /// Put other bytes where known ones stand, in a file that is no text.
    ReplaceBytes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinePatch
{
    pub operation: PatchOperation,
    pub match_text: Option<String>,
    pub line: Option<String>,
    /// Key operations: the key to match (exact, case-sensitive).
    pub key: Option<String>,
    /// `set-key`: the replacement key line (INI value, or the whole remainder).
    /// `replace-bytes`: what is put there, in hex.
    pub value: Option<String>,
    /// Key operations: restrict the match to one `[Section]`.
    pub section: Option<String>,
    /// `replace-bytes`: where the bytes stand in the file it was made for.
    pub place: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct PatchOutcome
{
    pub text: String,
    /// Number of line edits that matched and were applied.
    pub applied: usize,
    /// Match strings that found nothing; reported, never silently ignored.
    pub unmatched: Vec<String>,
}

pub fn apply_line_patches(text: &str, patches: &[LinePatch]) -> PatchOutcome
{
    // Decoding keeps a UTF-8 byte-order mark so the file round-trips, but it is
    // not whitespace: left in place it hides the first line from header, key
    // and exact-line matching (`\u{feff}[PROXY]` is no header, so set-key would
    // append a duplicate section). Patch the text without it, then restore it.
    if let Some(body) = text.strip_prefix('\u{feff}')
    {
        let mut outcome = apply_line_patches_to_unmarked_text(body, patches);
        outcome.text.insert(0, '\u{feff}');
        return outcome;
    }
    return apply_line_patches_to_unmarked_text(text, patches);
}

#[cfg(test)]
mod tests;
