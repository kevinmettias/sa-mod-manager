//! What is done with the marked bytes as a whole: calculating with them, copying them as source text, and putting
//! files and patches in and out. Every change is one step that undo takes back.

use std::path::Path;
use crate::byte_editing::listing::CopyStyle;
use crate::byte_editing::patch_files::{PatchKind, apply, create};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::transforms::{Transform, transformed};
use crate::byte_editing::values::parse_place;
use crate::prelude::{AppError, write_bytes_atomic};
use super::{BytesPanelState, parse_hex_place};

/// More than this is not held in memory at once.
const MOST_HELD: u64 = 256 * 1024 * 1024;

/// What is typed on this side.
#[derive(Clone, Debug)]
pub(crate) struct MarkedPart
{
    /// The name of the change, as the commands call it.
    pub(crate) name: String,
    pub(crate) with: String,
    pub(crate) kind: String,
    /// The part that is to be marked: where it begins, in hex, and how long it is.
    pub(crate) from: String,
    pub(crate) length: String,
}

impl Default for MarkedPart
{
    fn default() -> Self
    {
        return Self { name: "fill".to_string(), with: "00".to_string(), kind: "u8".to_string(), from: String::new(), length: String::new() };
    }
}

impl BytesPanelState
{
    fn whole(source: &dyn ByteSource) -> Result<Vec<u8>, AppError>
    {
        let end = source.end();
        let length = usize::try_from(end).ok().filter(|_| return end <= MOST_HELD);
        return length.and_then(|length| return source.bytes(0, length)).ok_or_else(|| return AppError::Usage("this file is too large to be held in memory for that".to_string()));
    }

    pub(crate) fn marked_bytes(&self) -> Result<Vec<u8>, AppError>
    {
        let marked = self.marked();
        let length = marked.end.saturating_sub(marked.start);
        let bytes = self.open.as_ref().filter(|_| return length <= MOST_HELD).and_then(|open| return open.file.document.bytes(marked.start, usize::try_from(length).ok()?));
        return bytes.ok_or_else(|| return AppError::Usage("so much cannot be held in memory at once; mark less".to_string()));
    }

    /// Mark the part that was typed.
    pub(crate) fn mark_part(&mut self) -> Result<(), AppError>
    {
        let end = self.open.as_ref().map_or(0, |open| return open.file.document.end());
        let from = if self.part.from.trim().is_empty() { self.marked().start } else { parse_hex_place(&self.part.from).map_err(AppError::Usage)? };
        let length = parse_place(self.part.length.trim()).map_err(AppError::Usage)?;
        if length == 0 || from.checked_add(length).is_none_or(|to| return to > end)
        {
            return Err(AppError::Usage(format!("{length} bytes from {from:X} on are not in the file, which ends at {end:X}")));
        }
        self.go_to(from, length);
        return Ok(());
    }

    /// Do the chosen change to every marked byte.
    pub(crate) fn change_marked(&mut self) -> Result<(), AppError>
    {
        let transform = Transform::parse(&self.part.name, Some(&self.part.with), &self.part.kind).map_err(AppError::Usage)?;
        let bytes = transformed(&self.marked_bytes()?, &transform).map_err(AppError::Usage)?;
        let marked = self.marked();
        let label = self.part.name.clone();
        if let Some(open) = &mut self.open
        {
            open.file.document.replace(&label, marked, &bytes).map_err(AppError::Usage)?;
        }
        return Ok(());
    }

    pub(crate) fn marked_as(&self, style: CopyStyle) -> Result<String, AppError>
    {
        return self.marked_bytes().map(|bytes| return style.write(&bytes));
    }

    pub(crate) fn save_marked(&self, path: &Path) -> Result<usize, AppError>
    {
        let bytes = self.marked_bytes()?;
        write_bytes_atomic(path, &bytes)?;
        return Ok(bytes.len());
    }

    /// Put another file over the bytes from the cursor on, or in between when that is switched on.
    pub(crate) fn put_file(&mut self, path: &Path) -> Result<usize, AppError>
    {
        let cannot = |why: &dyn std::fmt::Display| return AppError::Usage(format!("cannot read {}: {why}", path.display()));
        if std::fs::metadata(path).map_err(|why| return cannot(&why))?.len() > MOST_HELD
        {
            return Err(cannot(&"it is too large to be held in memory"));
        }
        let bytes = std::fs::read(path).map_err(|why| return cannot(&why))?;
        self.put(&bytes)?;
        return Ok(bytes.len());
    }

    /// Put a patch into the open file.
    pub(crate) fn apply_patch(&mut self, path: &Path) -> Result<(), AppError>
    {
        let patch = std::fs::read(path).map_err(|why| return AppError::Usage(format!("cannot read {}: {why}", path.display())))?;
        let Some(open) = &mut self.open else
        {
            return Ok(());
        };
        let patched = apply(&Self::whole(&open.file.document)?, &patch).map_err(|why| return AppError::Usage(format!("{}: {why}", path.display())))?;
        open.file.document.replace_content("Patch", &patched).map_err(AppError::Usage)?;
        if let Some(first) = open.file.document.changed_stretches().first().copied()
        {
            self.go_to(first.at, first.length);
        }
        return Ok(());
    }

    /// Write what was changed since the file was opened as a patch. The ending says which kind.
    pub(crate) fn write_patch(&self, path: &Path) -> Result<PatchKind, AppError>
    {
        let ending = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let kind = PatchKind::from_id(&ending).ok_or_else(|| return AppError::Usage(format!("`.{ending}` is no kind of patch; there are .bps, .vcdiff, .ips, .ips32 and .1337")))?;
        let Some(open) = &self.open else
        {
            return Ok(kind);
        };
        let document = &open.file.document;
        let name = open.file.path().file_name().unwrap_or_default().to_string_lossy();
        let patch = create(kind, &Self::whole(document.original())?, &Self::whole(document)?, &name).map_err(AppError::Usage)?;
        write_bytes_atomic(path, &patch)?;
        return Ok(kind);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;

    fn opened(name: &str, bytes: &[u8]) -> (BytesPanelState, std::path::PathBuf)
    {
        let path = test_fixture_root(name).join("some.bin");
        std::fs::write(&path, bytes).expect("the file");
        let mut panel = BytesPanelState::default();
        panel.open(&path).expect("opened");
        return (panel, path);
    }

    fn content(panel: &BytesPanelState) -> Vec<u8>
    {
        return panel.open.as_ref().expect("a file").file.document.bytes_up_to(0, 100);
    }

    #[test]
    fn a_part_is_marked_by_numbers_and_calculated_with()
    {
        let (mut panel, _) = opened("bytes-part", &[1, 2, 3, 4, 5]);
        (panel.part.from, panel.part.length) = ("1".to_string(), "3".to_string());
        panel.mark_part().expect("marked");
        (panel.part.name, panel.part.with) = ("xor".to_string(), "FF".to_string());
        panel.change_marked().expect("changed");
        assert_eq!((content(&panel), panel.marked()), (vec![1, 0xFD, 0xFC, 0xFB, 5], 1..4));
        assert_eq!(panel.marked_as(CopyStyle::Hex).expect("a text"), "FD FC FB");
        panel.undo();
        assert_eq!(content(&panel), [1, 2, 3, 4, 5]);
        panel.part.length = "9".to_string();
        assert!(panel.mark_part().expect_err("too long").to_string().contains("ends at 5"));
        panel.part.with = String::new();
        assert!(panel.change_marked().is_err());
    }

    #[test]
    fn files_and_patches_go_in_and_out()
    {
        let (mut panel, path) = opened("bytes-part-files", &[1, 2, 3, 4]);
        let beside = |name: &str| return path.with_file_name(name);
        panel.go_to(1, 2);
        assert_eq!(panel.save_marked(&beside("part.bin")).expect("saved"), 2);
        panel.go_to(2, 1);
        panel.put_file(&beside("part.bin")).expect("put over");
        assert_eq!(content(&panel), [1, 2, 2, 3]);
        assert_eq!(panel.write_patch(&beside("change.bps")).expect("written"), PatchKind::Bps);
        assert!(panel.write_patch(&beside("change.txt")).expect_err("no such kind").to_string().contains(".bps"));
        panel.undo();
        panel.apply_patch(&beside("change.bps")).expect("applied");
        assert_eq!(content(&panel), [1, 2, 2, 3]);
        panel.is_inserting = true;
        panel.go_to(0, 1);
        panel.put_file(&beside("part.bin")).expect("put in between");
        assert_eq!(content(&panel), [2, 3, 1, 2, 2, 3]);
        assert!(panel.apply_patch(&beside("part.bin")).is_err(), "that is no patch");
    }
}
