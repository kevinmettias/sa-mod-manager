//! Putting other bytes into a file that is no text. An edit names the bytes that stand there before, so
//! one that was made for another version of the file finds its place there or is left out, and never
//! lands in the middle of something else.

use super::{LinePatch, PatchOperation};
use crate::prelude::Serialize;
use sa_mod_manager_byte_editing::comparison::by_place;
use sa_mod_manager_byte_editing::search::BytePattern;
use sa_mod_manager_byte_editing::values::hex;

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

/// An edit names at least so many bytes, to be told from others in another version of the file.
const NAMED: usize = 16;
/// Changes that are closer than this become one edit.
const APART: usize = 8;
/// More than this is not an edit of a file but another file.
const MOST_EDITS: usize = 2000;
const MOST_CHANGED: usize = 64 * 1024;

/// One place where bytes were changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ByteEdit
{
    pub at: usize,
    pub before: String,
    pub after: String,
}

#[derive(Clone, Debug, Default)]
pub struct BytePatchOutcome
{
    pub bytes: Vec<u8>,
    /// How many operations found their place, those that were done before among them.
    pub applied: usize,
    pub unmatched: Vec<String>,
    pub edits: Vec<ByteEdit>,
}

/// What an operation looks for, and what it puts there; `??` in that keeps the byte.
fn patterns(found: &str, with: &str) -> Result<(BytePattern, BytePattern), String>
{
    let sought = BytePattern::parse(found).map_err(|why| return format!("`match`: {why}"))?;
    let put = BytePattern::parse(with).map_err(|why| return format!("`with`: {why}"))?;
    if sought.length() == 0
    {
        return Err("replace-bytes needs a `match` with at least one byte".to_string());
    }
    if sought.length() != put.length()
    {
        return Err(format!("`with` has {} bytes and `match` {}; a file keeps its length", put.length(), sought.length()));
    }
    return Ok((sought, put));
}

pub(super) fn validate(found: Option<&str>, with: Option<&str>) -> Result<(), String>
{
    let found = found.ok_or("replace-bytes needs a `match`, as in `8B 45 ?? 89`")?;
    let with = with.ok_or("replace-bytes needs a `with` of the same length; `??` keeps a byte")?;
    return patterns(found, with).map(|_| return ());
}

/// Where the edit goes: to its place when the bytes stand there, or else to the only place that has them.
fn place_of(bytes: &[u8], sought: &BytePattern, put: &BytePattern, place: Option<usize>) -> Result<usize, &'static str>
{
    let there = place.and_then(|place| return Some((place, bytes.get(place..)?)));
    if let Some((place, there)) = there
        && (sought.matches(there) || put.exact_bytes().is_some_and(|done| return there.starts_with(&done)))
    {
        return Ok(place);
    }
    let first = sought.first_in(bytes, 0).ok_or("the file does not have these bytes")?;
    return match sought.first_in(bytes, first.saturating_add(1))
    {
        Some(_) => Err("the file has these bytes in several places"),
        None => Ok(first),
    };
}

/// Do every `replace-bytes` among the operations, in their order.
#[must_use]
pub fn apply_byte_patches(bytes: &[u8], patches: &[LinePatch]) -> BytePatchOutcome
{
    let mut outcome = BytePatchOutcome { bytes: bytes.to_vec(), ..BytePatchOutcome::default() };
    for patch in patches.iter().filter(|patch| return patch.operation == PatchOperation::ReplaceBytes)
    {
        let (found, with) = (patch.match_text.as_deref().unwrap_or_default(), patch.value.as_deref().unwrap_or_default());
        let placed = patterns(found, with).and_then(|(sought, put)| {
            let at = place_of(&outcome.bytes, &sought, &put, patch.place)?;
            return Ok((at, sought.length(), put));
        });
        let (at, length, put) = match placed
        {
            Ok(placed) => placed,
            Err(why) =>
            {
                outcome.unmatched.push(format!("replace-bytes `{found}`: {why}"));
                continue;
            }
        };
        outcome.applied = outcome.applied.saturating_add(1);
        let Some(there) = outcome.bytes.get_mut(at..at.saturating_add(length)) else
        {
            continue;
        };
        let after = put.laid_over(there);
        if after != there
        {
            outcome.edits.push(ByteEdit { at, before: hex(there), after: hex(&after) });
            there.copy_from_slice(&after);
        }
    }
    return outcome;
}

/// The operations of a profile that make `after` out of `before`.
///
/// # Errors
/// When the file changes its length, or too much of it is another.
pub fn byte_patches_between(before: &[u8], after: &[u8]) -> Result<Vec<serde_json::Value>, String>
{
    if before.len() != after.len()
    {
        return Err("the file gets another length, which edits of bytes cannot do; keep the whole file as a mod".to_string());
    }
    let mut changed: Vec<(usize, usize)> = Vec::new();
    for difference in by_place(&before, &after)
    {
        let place = |place: u64| return usize::try_from(place).unwrap_or(usize::MAX);
        let (start, end) = (place(difference.first.start), place(difference.first.end));
        match changed.last_mut().filter(|(_, last)| return start.saturating_sub(*last) < APART)
        {
            Some((_, last)) => *last = end,
            None => changed.push((start, end)),
        }
    }
    let total = changed.iter().fold(0_usize, |total, (start, end)| return total.saturating_add(end.saturating_sub(*start)));
    if changed.len() > MOST_EDITS || total > MOST_CHANGED
    {
        return Err(format!("{total} bytes in {} places are too much for a profile; keep the whole file as a mod", changed.len()));
    }
    return Ok(changed.into_iter().map(|(start, end)| return operation(before, after, start, end)).collect());
}

/// The edit of one place, with bytes around it that say which place it is.
fn operation(before: &[u8], after: &[u8], start: usize, end: usize) -> serde_json::Value
{
    let last = end.max(start.saturating_add(NAMED)).min(before.len());
    let first = start.min(last.saturating_sub(NAMED));
    let part = |bytes: &[u8]| return bytes.get(first..last).unwrap_or_default().to_vec();
    let (named, made) = (part(before), part(after));
    let with: Vec<String> = named.iter().zip(&made).map(|(old, new)| return if old == new { "??".to_string() } else { hex(&[*new]) }).collect();
    return serde_json::json!({ "op": "replace-bytes", "match": hex(&named), "with": with.join(" "), "at": format!("{first:X}") });
}
