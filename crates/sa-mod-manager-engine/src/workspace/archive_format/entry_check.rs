//! The host's own proof that a rewritten archive differs from the original in
//! the edited entries only.
//!
//! The plugin that planned the write also reads the result, so its word alone
//! would hide a mistake it makes twice. The entries' bytes are compared here.

use super::write_plan::PlannedEntry;
use super::{ArchiveEdit, ListedEntry};
use crate::prelude::*;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};

const COMPARE_BUFFER_BYTES: usize = 1024 * 1024;

/// Refuse a listing whose entries cannot be looked up by name or read.
pub(super) fn check_listing(archive: &Path, entries: &[ListedEntry]) -> Result<(), AppError>
{
    let size = fs::metadata(archive)
        .with_context(|| format!("read {}", archive.display()))?
        .len();
    let refuse = |reason: String| {
        return Err(AppError::Usage(format!("the listing of {} is invalid: {reason}", archive.display())));
    };
    let mut names: BTreeSet<String> = BTreeSet::new();
    for entry in entries
    {
        if entry.name.is_empty()
        {
            return refuse("an entry has no name".to_string());
        }
        if entry.offset.checked_add(entry.length).is_none_or(|end| return end > size)
        {
            return refuse(format!("`{}` lies outside the file", entry.name));
        }
        if !names.insert(entry.name.to_ascii_lowercase())
        {
            return refuse(format!("two entries are named `{}`", entry.name));
        }
    }
    return Ok(());
}

/// An archive and the file written from it, each with what it holds.
pub(super) struct Rewrite<'a>
{
    pub(super) archive: &'a Path,
    pub(super) before: &'a [ListedEntry],
    pub(super) staged: &'a Path,
    pub(super) after: &'a [ListedEntry],
}

impl Rewrite<'_>
{
    fn refuse(&self, reason: &str) -> Result<(), AppError>
    {
        return Err(AppError::Tool(format!(
            "the rewritten {} was refused and the original kept: {reason}",
            self.archive.display()
        )));
    }
}

/// Refuse the rewritten archive unless it holds every new entry, every other
/// entry of the original with the same bytes, and nothing else.
pub(super) fn check_edits(
    rewrite: &Rewrite<'_>,
    edits: &[ArchiveEdit<'_>],
    planned: &[PlannedEntry],
) -> Result<(), AppError>
{
    let Rewrite { before, staged, after, .. } = *rewrite;
    let refuse = |reason: String| return rewrite.refuse(&reason);
    if planned.len() != edits.len()
    {
        return refuse(format!("{} entries were planned instead of {}", planned.len(), edits.len()));
    }
    let known: BTreeSet<String> = before.iter().map(|entry| return entry.name.to_ascii_lowercase()).collect();
    let mut edited: BTreeSet<String> = BTreeSet::new();
    let mut expected = before.len();
    for (edit, plan) in edits.iter().zip(planned)
    {
        if !plan.entry.eq_ignore_ascii_case(edit.entry)
        {
            return refuse(format!("`{}` was planned instead of `{}`", plan.entry, edit.entry));
        }
        let key = edit.entry.to_ascii_lowercase();
        let had_entry = known.contains(&key);
        if plan.replaced != had_entry
        {
            return refuse(format!("the plan does not say correctly whether `{}` is new", edit.entry));
        }
        expected = expected.saturating_add(usize::from(!had_entry));
        edited.insert(key);
    }
    check_kept(rewrite, &edited, expected)?;
    let written = by_name(after);
    let mut rewritten = open(staged)?;
    for edit in edits
    {
        let Some(target) = written.get(&edit.entry.to_ascii_lowercase()) else
        {
            return refuse(format!("`{}` is missing from it", edit.entry));
        };
        if !holds_payload(&mut rewritten, target, edit.payload)?
        {
            return refuse(format!("`{}` does not hold the new file", edit.entry));
        }
    }
    return Ok(());
}

/// Refuse the rewritten archive unless it holds every entry of the original but
/// `gone`, with the same bytes, and nothing else.
pub(super) fn check_removal(rewrite: &Rewrite<'_>, gone: &ListedEntry) -> Result<(), AppError>
{
    let key = gone.name.to_ascii_lowercase();
    if by_name(rewrite.after).contains_key(&key)
    {
        return rewrite.refuse(&format!("`{}` is still in it", gone.name));
    }
    return check_kept(rewrite, &BTreeSet::from([key]), rewrite.before.len().saturating_sub(1));
}

fn by_name(entries: &[ListedEntry]) -> BTreeMap<String, &ListedEntry>
{
    return entries.iter().map(|entry| return (entry.name.to_ascii_lowercase(), entry)).collect();
}

/// Refuse the rewritten archive unless it has `expected` entries and every
/// entry of the original that is not in `changed` has the bytes it had.
fn check_kept(rewrite: &Rewrite<'_>, changed: &BTreeSet<String>, expected: usize) -> Result<(), AppError>
{
    let Rewrite { archive, before, staged, after } = *rewrite;
    if after.len() != expected
    {
        return rewrite.refuse(&format!("it holds {} entries instead of {expected}", after.len()));
    }
    let written = by_name(after);
    let mut original = open(archive)?;
    let mut rewritten = open(staged)?;
    // In the order they are stored, so both files are read once, forwards.
    let mut stored: Vec<&ListedEntry> = before.iter().collect();
    stored.sort_by_key(|entry| return entry.offset);
    for entry in stored
    {
        let key = entry.name.to_ascii_lowercase();
        if changed.contains(&key)
        {
            continue;
        }
        let is_kept = match written.get(&key)
        {
            Some(kept) if kept.length == entry.length =>
            {
                is_same_range(&mut original, entry.offset, &mut rewritten, kept.offset, entry.length)
                    .with_context(|| format!("compare `{}` in {}", entry.name, archive.display()))?
            }
            _ => false,
        };
        if !is_kept
        {
            return rewrite.refuse(&format!("`{}` would change", entry.name));
        }
    }
    return Ok(());
}

/// Whether the entry is the payload, padded with zeroes where the format
/// stores whole blocks.
fn holds_payload(
    archive: &mut BufReader<fs::File>,
    entry: &ListedEntry,
    payload: &Path,
) -> Result<bool, AppError>
{
    let describe = || return format!("compare `{}` with {}", entry.name, payload.display());
    let mut wanted = open(payload)?;
    let length = wanted.get_ref().metadata().with_context(describe)?.len();
    let Some(padding) = entry.length.checked_sub(length) else
    {
        return Ok(false);
    };
    if !is_same_range(&mut wanted, 0, archive, entry.offset, length).with_context(describe)?
    {
        return Ok(false);
    }
    // The archive's reader stands right behind the payload now.
    return is_same_bytes(&mut BufReader::new(std::io::repeat(0)), archive, padding).with_context(describe);
}

fn open(path: &Path) -> Result<BufReader<fs::File>, AppError>
{
    let file = fs::File::open(path).with_context(|| format!("read {}", path.display()))?;
    return Ok(BufReader::with_capacity(COMPARE_BUFFER_BYTES, file));
}

fn is_same_range(
    left: &mut BufReader<fs::File>,
    left_offset: u64,
    right: &mut BufReader<fs::File>,
    right_offset: u64,
    length: u64,
) -> std::io::Result<bool>
{
    move_to(left, left_offset)?;
    move_to(right, right_offset)?;
    return is_same_bytes(left, right, length);
}

/// Move to `offset` and keep what is buffered when it lies there: an archive
/// can hold many thousand small entries side by side.
fn move_to(reader: &mut BufReader<fs::File>, offset: u64) -> std::io::Result<()>
{
    let position = reader.stream_position()?;
    return match offset.checked_signed_diff(position)
    {
        Some(distance) => reader.seek_relative(distance),
        None => reader.seek(SeekFrom::Start(offset)).map(drop),
    };
}

/// Whether the next `length` bytes of both readers are equal.
fn is_same_bytes(left: &mut dyn BufRead, right: &mut dyn BufRead, length: u64) -> std::io::Result<bool>
{
    let mut left = left.take(length);
    let mut right = right.take(length);
    let mut compared: u64 = 0;
    while compared < length
    {
        let ours = left.fill_buf()?;
        let theirs = right.fill_buf()?;
        let shared = ours.len().min(theirs.len());
        if shared == 0 || ours.get(..shared) != theirs.get(..shared)
        {
            return Ok(false);
        }
        left.consume(shared);
        right.consume(shared);
        compared = compared.saturating_add(shared as u64);
    }
    return Ok(true);
}
