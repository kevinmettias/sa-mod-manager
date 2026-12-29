//! Another file beside the open one: where the two differ, and taking over what it has.

use std::ops::Range;
use std::path::{Path, PathBuf};
use crate::byte_editing::comparison::{Difference, by_place, taken_over, with_moves, without};
use crate::byte_editing::source::ByteSource;
use crate::byte_editing::values::hex;
use crate::prelude::AppError;
use crate::workspace::byte_files::ByteFile;
use super::{AnnotatedField, BytesPanelState, BytesSide, named_places, place_of, places_and_lists};

/// More differences than this are not listed.
const MOST_DIFFERENCES: usize = 20_000;
/// So many bytes of each side are shown in a line.
const SHOWN_BYTES: u64 = 6;

/// Another file, and where the open one differs from it.
pub(crate) struct ComparedFile
{
    pub(crate) path: PathBuf,
    other: ByteFile,
    /// The names of its places, when it is a save as well.
    other_fields: Vec<AnnotatedField>,
    pub(crate) differences: Vec<Difference>,
    pub(crate) is_cut: bool,
    /// How many changes the open file had when the two were compared.
    changes: usize,
}

impl ComparedFile
{
    /// Its bytes, for what needs all of them at once.
    pub(super) fn bytes(&self) -> Result<Vec<u8>, AppError>
    {
        return self.other.held_bytes().map(<[u8]>::to_vec);
    }
}

fn length_of(range: &Range<u64>) -> u64
{
    return range.end.saturating_sub(range.start);
}

fn shown_bytes(source: &dyn ByteSource, range: &Range<u64>) -> String
{
    if range.is_empty()
    {
        return "nothing".to_string();
    }
    let count = length_of(range);
    let bytes = hex(&source.bytes_up_to(range.start, usize::try_from(count.min(SHOWN_BYTES)).unwrap_or(0)));
    return if count > SHOWN_BYTES { format!("{bytes} \u{2026}") } else { bytes };
}

fn shown_value(field: &AnnotatedField) -> String
{
    return field.value.as_str().map_or_else(|| return field.value.to_string(), str::to_string);
}

impl BytesPanelState
{
    /// Put another file beside this one.
    pub(crate) fn compare_with(&mut self, path: &Path) -> Result<(), AppError>
    {
        let other = ByteFile::open(path)?;
        let other_fields = named_places(&other);
        if let Some(open) = &mut self.open
        {
            open.compared = Some(ComparedFile { path: path.to_path_buf(), other, other_fields, differences: Vec::new(), is_cut: false, changes: 0 });
            self.side = BytesSide::Compared;
        }
        self.named.renew();
        return self.compare_again();
    }

    pub(super) fn changes(&self) -> usize
    {
        return self.open.as_ref().map_or(0, |open| return open.file.document.undo_labels().count());
    }

    /// Compare anew when the open file was changed since the last time.
    pub(crate) fn follow_comparison(&mut self) -> Result<(), AppError>
    {
        let is_old = self.open.as_ref().and_then(|open| return open.compared.as_ref()).is_some_and(|compared| return compared.changes != self.changes());
        return if is_old { self.compare_again() } else { Ok(()) };
    }

    /// Look where the open file differs from the other one now.
    pub(crate) fn compare_again(&mut self) -> Result<(), AppError>
    {
        let mut differences = self.differences()?;
        let changes = self.changes();
        if let Some(compared) = self.open.as_mut().and_then(|open| return open.compared.as_mut())
        {
            compared.changes = changes;
            compared.is_cut = differences.len() > MOST_DIFFERENCES;
            differences.truncate(MOST_DIFFERENCES);
            compared.differences = differences;
        }
        return Ok(());
    }

    /// All of them, however many.
    fn differences(&self) -> Result<Vec<Difference>, AppError>
    {
        let Some((open, compared)) = self.open.as_ref().and_then(|open| return Some((open, open.compared.as_ref()?))) else
        {
            return Ok(Vec::new());
        };
        let document = &open.file.document;
        let ignored = self.saves.as_ref().map(|saves| return saves.ignored.as_slice()).unwrap_or_default();
        if !self.finds_moves
        {
            return Ok(without(&by_place(document, &compared.other.document), ignored));
        }
        let other = compared.other.held_bytes()?;
        open.file.held_bytes()?;
        let own = document.bytes_up_to(0, usize::try_from(document.end()).unwrap_or(usize::MAX));
        return Ok(without(&with_moves(&own, other), ignored));
    }

    /// What stands here and there at a difference: the values, where the place has a name in both files.
    pub(crate) fn both_sides(&self, difference: &Difference) -> Option<(String, String)>
    {
        let open = self.open.as_ref()?;
        let compared = open.compared.as_ref()?;
        let named = self.field_at(difference.first.start).and_then(|own| {
            let other = compared.other_fields.iter().find(|other| return other.path == own.path)?;
            return (difference.first.end <= place_of(own).end).then(|| return (shown_value(own), shown_value(other)));
        });
        // The value of a field can be rounded or a name, and then both sides look the same.
        return named.filter(|(own, other)| return own != other).or_else(|| {
            return Some((shown_bytes(&open.file.document, &difference.first), shown_bytes(&compared.other.document, &difference.second)));
        });
    }

    /// Take over what the other file has, in the marked part or everywhere. Returns at how many places.
    pub(crate) fn take_over(&mut self, is_only_marked: bool) -> Result<usize, AppError>
    {
        let only = is_only_marked.then(|| return self.marked());
        let differences = self.differences()?;
        let Some(open) = &mut self.open else
        {
            return Ok(0);
        };
        let Some(compared) = &open.compared else
        {
            return Ok(0);
        };
        let changes = taken_over(&compared.other.document, &differences, only.as_ref()).map_err(AppError::Usage)?;
        open.file.document.replace_all("Taken over", &changes).map_err(AppError::Usage)?;
        (open.fields, open.lists) = places_and_lists(&open.file);
        self.compare_again()?;
        return Ok(changes.len());
    }
}
