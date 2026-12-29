//! A list of equal records in the running game, as the page shows it: followed while the game goes on, and changed.

use std::sync::Arc;
use std::time::{Duration, Instant};
use eframe::egui;
use crate::byte_editing::records::{Column, Records};
use crate::byte_editing::source::{ByteSource, Copied};
use crate::byte_editing::values::ValueKind;
use crate::live_memory::listed::{Asked, Listed, list_at};
use crate::live_memory::place::Place;
use crate::prelude::AppError;
use crate::workspace::game_memory::{GameMemory, Purpose, Run};
use super::super::own_thread::Job;
use super::{EntryDraft, KeeperAsk, MemoryPanelState, PlaceAnswer, PlaceSide};

/// What has changed in this time stands out.
const SHOWN_AS_CHANGED: Duration = Duration::from_secs(2);

/// The list that is shown.
pub(crate) struct ListedMemory
{
    pub(crate) list: Records,
    /// The lengths that a record can have, the most likely first.
    pub(crate) lengths: Vec<usize>,
    /// Where it begins, as it is best written down.
    begins: Place,
    /// The places are those of this run of the game, and of no other.
    run: Run,
    /// The place that was asked about.
    asked_at: u64,
    pub(crate) now: Arc<Copied>,
    /// The copy beside which changes are seen, and since when.
    pub(crate) before: Arc<Copied>,
    since: Instant,
    /// The row, and how far the column is from the beginning of a record.
    pub(crate) chosen: Option<(u64, usize)>,
    /// Columns that are the same in all records are shown as well.
    pub(crate) shows_same: bool,
    /// What the last change came to.
    pub(crate) said: String,
}

impl ListedMemory
{
    fn stretch(&self) -> (u64, u64)
    {
        return (self.list.from, self.list.count.saturating_mul(u64::try_from(self.list.length).unwrap_or(0)));
    }

    pub(crate) fn columns(&self) -> Vec<Column>
    {
        return self.list.columns.iter().filter(|column| return self.shows_same || !column.is_same).copied().collect();
    }

    pub(crate) fn chosen_cell(&self) -> Option<(u64, Column)>
    {
        let (row, offset) = self.chosen?;
        return self.list.columns.iter().find(|column| return column.offset == offset).filter(|_| return row < self.list.count).map(|column| return (row, *column));
    }

    /// Take in a newer copy.
    fn renew(&mut self, new: Arc<Copied>)
    {
        if Arc::ptr_eq(&new, &self.now) || new.at != self.list.from || new.end() < self.stretch().0.saturating_add(self.stretch().1)
        {
            return;
        }
        if self.since.elapsed() >= SHOWN_AS_CHANGED
        {
            self.before = std::mem::replace(&mut self.now, new);
            self.since = Instant::now();
            return;
        }
        self.now = new;
    }
}

/// What a thread found, on its way to the page.
pub(crate) struct FoundList
{
    found: Listed,
    begins: Place,
    run: Run,
    asked_at: u64,
}

pub(super) fn look_for_list(memory: &GameMemory, at: u64, asked: Asked) -> Result<PlaceAnswer, AppError>
{
    let found = list_at(&memory.program, at, asked).map_err(AppError::Usage)?;
    let begins = Place::of(&memory.program, found.list.from);
    return Ok(PlaceAnswer::Listed(Box::new(FoundList { found, begins, run: memory.run, asked_at: at })));
}

impl MemoryPanelState
{
    /// Look for the list again in another way.
    fn ask_for_list(&mut self, context: &egui::Context, at: u64, asked: Asked)
    {
        let root = self.game_root();
        self.asking = Some(Job::begin(context, move |_| return look_for_list(&GameMemory::open(&root, None, Purpose::Look)?, at, asked)));
    }

    /// Read the list with records of another length.
    pub(crate) fn list_with_length(&mut self, context: &egui::Context, length: usize)
    {
        if let Some(at) = self.listed.as_ref().map(|listed| return listed.asked_at)
        {
            self.ask_for_list(context, at, Asked::Around(Some(length)));
        }
    }

    /// Let the list begin so many bytes later, and have so many records more.
    pub(crate) fn fit_list(&mut self, context: &egui::Context, bytes: i64, records: i64)
    {
        if let Some((from, length, count)) = self.listed.as_ref().map(|listed| return (listed.list.from, listed.list.length, listed.list.count))
        {
            self.ask_for_list(context, from.saturating_add_signed(bytes), Asked::Here { length, count: Some(count.saturating_add_signed(records).max(1)) });
        }
    }

    pub(super) fn take_list(&mut self, new: FoundList)
    {
        let FoundList { found: Listed { list, copy, lengths }, begins, run, asked_at } = new;
        let earlier = self.listed.take();
        // Of a list that was only set right the other lengths are still known.
        let (lengths, asked_at) = match &earlier
        {
            Some(earlier) if lengths.is_empty() && earlier.list.length == list.length => (earlier.lengths.clone(), earlier.asked_at),
            _ => (lengths, asked_at),
        };
        // The value that was asked about is the one that is meant, when it is in the list.
        let inside = asked_at.checked_sub(list.from).zip(u64::try_from(list.length).ok());
        let cell = inside.and_then(|(inside, wide)| return Some((inside.checked_div(wide)?, usize::try_from(inside.checked_rem(wide)?).ok()?)));
        let chosen = cell.filter(|(row, _)| return *row < list.count).and_then(|(row, inside)| {
            let column = list.columns.iter().find(|column| return (column.offset..column.offset.saturating_add(column.length)).contains(&inside));
            return column.map(|column| return (row, column.offset));
        });
        let now = Arc::new(copy);
        self.listed = Some(ListedMemory {
            list,
            lengths,
            begins,
            run,
            asked_at,
            before: Arc::clone(&now),
            now,
            since: Instant::now(),
            chosen,
            shows_same: earlier.is_some_and(|earlier| return earlier.shows_same),
            said: String::new(),
        });
    }

    /// Let the thread copy the list that is shown, and take in what it copied.
    pub(super) fn follow_list(&mut self)
    {
        let wanted = self.listed.as_ref().filter(|_| return self.place_side == PlaceSide::Listed).map(ListedMemory::stretch);
        if wanted != self.copying
        {
            self.ask(KeeperAsk::Copy(wanted));
            self.copying = wanted;
        }
        let copied = self.keeper.as_ref().and_then(|keeper| return keeper.copied());
        if let Some((listed, copied)) = self.listed.as_mut().zip(copied)
        {
            listed.renew(copied);
        }
    }

    /// Read the column of the chosen cell as another kind.
    pub(crate) fn read_listed_as(&mut self, kind: &str) -> Result<(), AppError>
    {
        if let Some(listed) = &mut self.listed
            && let Some((_, column)) = listed.chosen_cell()
        {
            let kind = ValueKind::parse(kind).map_err(AppError::Usage)?;
            listed.list.read_as(&*listed.now, &column, kind).map_err(AppError::Usage)?;
        }
        return Ok(());
    }

    /// Let the chosen cell say `text`, or let its column say so in every record that is not empty.
    pub(crate) fn write_listed(&mut self, text: &str, is_everywhere: bool) -> Result<(), AppError>
    {
        let Some(listed) = &mut self.listed else
        {
            return Ok(());
        };
        let Some((row, column)) = listed.chosen_cell() else
        {
            return Ok(());
        };
        let rows: Vec<u64> = if is_everywhere { listed.list.used_rows(&*listed.now).collect() } else { vec![row] };
        let changes = listed.list.written(&*listed.now, &column, rows.iter().copied(), text).map_err(AppError::Usage)?;
        let empty = if is_everywhere { listed.list.count.saturating_sub(u64::try_from(rows.len()).unwrap_or(0)) } else { 0 };
        let left = match empty { 0 => String::new(), 1 => "; 1 is empty and was left alone".to_string(), _ => format!("; {empty} are empty and were left alone") };
        listed.said = format!("{} changed{left}", if changes.len() == 1 { "1 record".to_string() } else { format!("{} records", changes.len()) });
        let which = if is_everywhere { "all records".to_string() } else { format!("record {}", row.saturating_add(1)) };
        let ask = KeeperAsk::WriteBytes { run: listed.run, what: format!("+{:X} = {text} in {which}", column.offset), changes };
        self.ask(ask);
        return Ok(());
    }

    /// Begin a new entry of the table for the chosen cell.
    pub(crate) fn keep_listed(&mut self)
    {
        let Some((listed, (row, column))) = self.listed.as_ref().and_then(|listed| return Some((listed, listed.chosen_cell()?))) else
        {
            return;
        };
        let mut at = listed.begins.clone();
        let inside = listed.list.place(row, &column).saturating_sub(listed.list.from);
        at.offset = at.offset.saturating_add_unsigned(inside);
        self.draft = Some(EntryDraft { at: at.to_string(), kind: column.kind.id(), ..EntryDraft::default() });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::live_memory::place::Start;

    /// Three records of four bytes at 0x1000: a number, and one that is always the same.
    fn panel() -> MemoryPanelState
    {
        let copy = Copied { at: 0x1000, bytes: vec![1, 0, 7, 0, 2, 0, 7, 0, 0, 0, 0, 0] };
        let mut list = Records::given(&copy, 0x1000, 4, Some(3));
        let column = list.columns.first().copied().expect("a column");
        list.read_as(&copy, &column, ValueKind::parse("u16").expect("known")).expect("it fits");
        let mut panel = MemoryPanelState::default();
        panel.take_list(FoundList { found: Listed { list, copy, lengths: vec![4, 8] }, begins: Place { start: Start::Module("main".to_string()), offset: 0x100, steps: Vec::new() }, run: Run { process_id: 1, started: 2 }, asked_at: 0x1005 });
        return panel;
    }

    #[test]
    fn a_value_is_changed_in_one_record_or_in_all_that_are_in_use()
    {
        let mut panel = panel();
        assert_eq!(panel.listed.as_ref().map(|listed| return listed.chosen), Some(Some((1, 0))), "the value that was asked about");
        panel.write_listed("5", false).expect("written");
        assert_eq!(panel.listed.as_ref().map(|listed| return listed.said.clone()), Some("1 record changed".to_string()));
        panel.write_listed("5", true).expect("written");
        assert_eq!(panel.listed.as_ref().map(|listed| return listed.said.clone()), Some("2 records changed; 1 is empty and was left alone".to_string()));
        assert!(panel.write_listed("70000", false).is_err());
    }

    #[test]
    fn a_cell_becomes_an_entry_that_is_counted_from_the_program()
    {
        let mut panel = panel();
        panel.listed.as_mut().expect("a list").chosen = Some((1, 2));
        panel.keep_listed();
        let draft = panel.draft.expect("a draft");
        assert_eq!((draft.at.to_lowercase(), draft.kind.as_str()), ("main+0x106".to_string(), "u16"));
    }

    #[test]
    fn a_newer_copy_is_taken_in_and_one_of_another_place_is_not()
    {
        let mut panel = panel();
        let listed = panel.listed.as_mut().expect("a list");
        let newer = Arc::new(Copied { at: 0x1000, bytes: vec![9; 12] });
        listed.renew(Arc::clone(&newer));
        assert_eq!((listed.now.bytes.first(), listed.before.bytes.first()), (Some(&9), Some(&1)), "what changed is still seen");
        listed.renew(Arc::new(Copied { at: 0x2000, bytes: vec![8; 12] }));
        listed.renew(Arc::new(Copied { at: 0x1000, bytes: vec![8; 4] }));
        assert!(Arc::ptr_eq(&listed.now, &newer));
    }
}
