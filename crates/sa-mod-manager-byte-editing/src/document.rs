//! Bytes that are being edited. What they were is never touched: a document is a list of
//! pieces, each a stretch of the original or of what was typed since, so a change in a
//! file of any size costs as little as one in a small file, and can be taken back.

mod pieces;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use self::pieces::{Origin, Piece, Pieces};
use crate::comparison::by_place;
use crate::source::ByteSource;
use std::io::{self, Write};
use std::ops::Range;

/// Copied at once when the document is written down.
const COPY_BYTES: usize = 1 << 20;

/// One change that was made, with what it takes to go back.
#[derive(Clone, Debug)]
struct Step
{
    label: String,
    before: Pieces,
    after: Pieces,
    /// Where the change is, to go there when it is taken back or made again.
    at: u64,
}

/// A stretch of the document that is not what the original has there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangedStretch
{
    pub at: u64,
    pub length: u64,
}

pub struct Document<Source: ByteSource>
{
    original: Source,
    typed: Vec<u8>,
    pieces: Pieces,
    done: Vec<Step>,
    undone: Vec<Step>,
    /// How many steps were done when the document was last written down.
    /// `None` when that state cannot be reached any more.
    written_at: Option<usize>,
}

impl<Source: ByteSource> Document<Source>
{
    #[must_use]
    pub fn new(original: Source) -> Self
    {
        let pieces = Pieces::whole(original.end());
        return Self { original, typed: Vec::new(), pieces, done: Vec::new(), undone: Vec::new(), written_at: Some(0) };
    }

    #[must_use]
    pub fn length(&self) -> u64
    {
        return self.pieces.length();
    }

    #[must_use]
    pub fn original(&self) -> &Source
    {
        return &self.original;
    }

    /// Whether something here is not in the file yet.
    #[must_use]
    pub fn is_changed(&self) -> bool
    {
        return self.written_at != Some(self.done.len());
    }

    /// Say that the document as it is now has been written down.
    pub fn mark_written(&mut self)
    {
        self.written_at = Some(self.done.len());
    }

    /// Put `bytes` over what stands from `at` on. What reaches past the end makes the document longer.
    ///
    /// # Errors
    /// When `at` lies past the end.
    pub fn overwrite(&mut self, at: u64, bytes: &[u8]) -> Result<(), String>
    {
        let covered = self.length().saturating_sub(at).min(wide(bytes.len()));
        return self.replace("Overwrite", at..at.saturating_add(covered), bytes);
    }

    /// Put `bytes` before what stands at `at`.
    ///
    /// # Errors
    /// When `at` lies past the end.
    pub fn insert(&mut self, at: u64, bytes: &[u8]) -> Result<(), String>
    {
        return self.replace("Insert", at..at, bytes);
    }

    /// # Errors
    /// When the range is not inside of the document.
    pub fn remove(&mut self, range: Range<u64>) -> Result<(), String>
    {
        return self.replace("Delete", range, &[]);
    }

    /// Put `bytes` where `range` was, as one change with this name.
    ///
    /// # Errors
    /// When the range is not inside of the document.
    pub fn replace(&mut self, label: &str, range: Range<u64>, bytes: &[u8]) -> Result<(), String>
    {
        return self.replace_all(label, &[(range, bytes.to_vec())]);
    }

    /// Make this the whole content, as one change. When its length is the same, only what differs is written.
    ///
    /// # Errors
    /// When the document cannot be read.
    pub fn replace_content(&mut self, label: &str, content: &[u8]) -> Result<(), String>
    {
        if wide(content.len()) != self.length()
        {
            return self.replace(label, 0..self.length(), content);
        }
        let differing = by_place(self, &content).into_iter().map(|difference| {
            let range = difference.second;
            let bounds = usize::try_from(range.start).ok().zip(usize::try_from(range.end).ok());
            let bytes = bounds.and_then(|(from, to)| return content.get(from..to)).unwrap_or_default();
            return (range, bytes.to_vec());
        });
        let differing: Vec<_> = differing.collect();
        return self.replace_all(label, &differing);
    }

    /// Several changes as one, which one undo takes back. The ranges are those of the
    /// document as it is now, in ascending order, and none reaches into another.
    ///
    /// # Errors
    /// When a range is not inside of the document, or they overlap. Nothing is changed then.
    pub fn replace_all(&mut self, label: &str, changes: &[(Range<u64>, Vec<u8>)]) -> Result<(), String>
    {
        let mut reached = 0;
        for (range, _) in changes
        {
            if range.start > range.end || range.end > self.length()
            {
                return Err(format!("{:#x} to {:#x} is not inside of the {:#x} bytes there are", range.start, range.end, self.length()));
            }
            if range.start < reached
            {
                return Err(format!("the change at {:#x} reaches into the one before it", range.start));
            }
            reached = range.end;
        }
        let Some((first, _)) = changes.first() else
        {
            return Ok(());
        };
        let at = first.start;
        let before = self.pieces.clone();
        // From the last to the first, so that no change moves the place of another.
        for (range, bytes) in changes.iter().rev()
        {
            let start = wide(self.typed.len());
            self.typed.extend_from_slice(bytes);
            let piece = Piece { origin: Origin::Typed, start, length: wide(bytes.len()) };
            self.pieces.replace(range.clone(), piece);
        }
        if self.written_at.is_some_and(|written| return written > self.done.len())
        {
            self.written_at = None;
        }
        self.undone.clear();
        self.done.push(Step { label: label.to_string(), before, after: self.pieces.clone(), at });
        return Ok(());
    }

    /// Take the last change back. Gives the place where it was.
    pub fn undo(&mut self) -> Option<u64>
    {
        let step = self.done.pop()?;
        self.pieces = step.before.clone();
        let at = step.at;
        self.undone.push(step);
        return Some(at.min(self.length()));
    }

    /// Make the change again that was taken back last.
    pub fn redo(&mut self) -> Option<u64>
    {
        let step = self.undone.pop()?;
        self.pieces = step.after.clone();
        let at = step.at;
        self.done.push(step);
        return Some(at.min(self.length()));
    }

    /// The names of the changes that can be taken back, the last one first.
    pub fn undo_labels(&self) -> impl Iterator<Item = &str>
    {
        return self.done.iter().rev().map(|step| return step.label.as_str());
    }

    /// The names of the changes that can be made again, the next one first.
    pub fn redo_labels(&self) -> impl Iterator<Item = &str>
    {
        return self.undone.iter().rev().map(|step| return step.label.as_str());
    }

    /// The stretches that were typed or put in since the document was opened.
    #[must_use]
    pub fn changed_stretches(&self) -> Vec<ChangedStretch>
    {
        let mut stretches: Vec<ChangedStretch> = Vec::new();
        for (at, piece) in self.pieces.placed().filter(|(_, piece)| return piece.origin == Origin::Typed)
        {
            match stretches.last_mut().filter(|last| return last.at.saturating_add(last.length) == at)
            {
                Some(last) => last.length = last.length.saturating_add(piece.length),
                None => stretches.push(ChangedStretch { at, length: piece.length }),
            }
        }
        return stretches;
    }

    /// Whether every byte is where the original has it, so that only what changed has to be written.
    #[must_use]
    pub fn keeps_places(&self) -> bool
    {
        let is_in_place = |(at, piece): (u64, Piece)| return piece.origin == Origin::Typed || piece.start == at;
        return self.length() == self.original.end() && self.pieces.placed().all(is_in_place);
    }

    /// Write the whole document.
    ///
    /// # Errors
    /// When the original cannot be read or `into` not be written.
    pub fn write_to(&self, into: &mut dyn Write) -> io::Result<()>
    {
        let mut at = 0;
        while at < self.length()
        {
            let bytes = self.bytes_up_to(at, COPY_BYTES);
            if bytes.is_empty()
            {
                return Err(io::Error::other(format!("nothing can be read at {at:#x}")));
            }
            into.write_all(&bytes)?;
            at = at.saturating_add(wide(bytes.len()));
        }
        return Ok(());
    }

    fn read_piece(&self, piece: Piece, into: &mut [u8]) -> bool
    {
        return match piece.origin
        {
            Origin::Original => self.original.read(piece.start, into),
            Origin::Typed => self.typed.read(piece.start, into),
        };
    }
}

impl<Source: ByteSource> ByteSource for Document<Source>
{
    fn end(&self) -> u64
    {
        return self.length();
    }

    fn read(&self, at: u64, into: &mut [u8]) -> bool
    {
        let mut rest = into;
        for piece in self.pieces.within(at..at.saturating_add(wide(rest.len())))
        {
            let length = usize::try_from(piece.length).unwrap_or(usize::MAX);
            let Some((head, tail)) = rest.split_at_mut_checked(length) else
            {
                return false;
            };
            if !self.read_piece(piece, head)
            {
                return false;
            }
            rest = tail;
        }
        return rest.is_empty();
    }
}

fn wide(length: usize) -> u64
{
    return u64::try_from(length).unwrap_or(u64::MAX);
}
