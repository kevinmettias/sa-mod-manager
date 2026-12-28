//! The folders of the game's mod loader in the order of their numbers: who wins, who
//! gives way, and what a folder's number has to be to stand at another place.

use crate::prelude::{ContentCategory, ContentIndex, FolderLoaderConflict, FolderLoaderPriorities, RuntimeCapability, loader_conflicts};
use std::collections::{BTreeMap, BTreeSet};

/// The number of a folder that stays installed and is not loaded.
pub(crate) const NOT_LOADED: i32 = 0;

/// One folder of the loader.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LadderRow
{
    pub(crate) folder: String,
    /// The mod that brought it.
    pub(crate) mod_id: String,
    pub(crate) name: String,
    pub(crate) priority: i32,
    /// The user gave this number, not the order of the mods.
    pub(crate) is_pinned: bool,
    pub(crate) files: usize,
    /// What kinds of files are in it, the largest number first. Those whose names
    /// tell nothing are not among them.
    pub(crate) kinds: Vec<(ContentCategory, usize)>,
    /// How many of its files another folder brings too, and how many of those it wins.
    pub(crate) shared: usize,
    pub(crate) won: usize,
}

impl LadderRow
{
    pub(crate) fn is_loaded(&self) -> bool
    {
        return self.priority > NOT_LOADED;
    }
}

/// The files that the same folders have, the one with the highest number first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Meeting
{
    pub(crate) folders: Vec<String>,
    /// The first two have the same number, so nobody can say which of them wins.
    pub(crate) is_tied: bool,
    pub(crate) files: Vec<String>,
}

impl Meeting
{
    pub(crate) fn has(&self, folder: &str) -> bool
    {
        return self.folders.iter().any(|other| return other.eq_ignore_ascii_case(folder));
    }
}

pub(crate) struct LoaderLadder
{
    /// The numbers that the user gave, for which this was made.
    given: BTreeMap<String, i32>,
    /// Those that are loaded, the highest number first, and then the others by name.
    pub(crate) rows: Vec<LadderRow>,
    /// The files that more than one loaded folder has, and that only one of them can win.
    pub(crate) clashes: Vec<Meeting>,
    /// Those that the loader puts together from all that have them.
    pub(crate) merged: Vec<Meeting>,
    /// The names of the mods that are on and go into the game without the loader.
    pub(crate) beside: Vec<String>,
}

impl LoaderLadder
{
    /// `by_order` has the numbers that the order of the mods gives, and `names` the
    /// mods by their ids.
    pub(crate) fn of(index: &ContentIndex, names: &BTreeMap<String, String>, by_order: &FolderLoaderPriorities, given: &BTreeMap<String, i32>) -> Self
    {
        let loader = index.categories.loader_folders();
        let numbers = by_order.with_changes(given);
        let folders = loader.mod_folders_of_files(index.entries.iter().map(|entry| return entry.target.as_str()));
        let mut rows: BTreeMap<String, LadderRow> = BTreeMap::new();
        let mut loaded_mods: BTreeSet<&str> = BTreeSet::new();
        for entry in &index.entries
        {
            let Some(folder) = loader.folder_of_file(&entry.target).filter(|folder| return folders.contains(*folder)) else
            {
                continue;
            };
            loaded_mods.extend(entry.providers.iter().map(String::as_str));
            let row = rows.entry(folder.to_string()).or_insert_with(|| {
                let id = entry.winner();
                return LadderRow {
                    folder: folder.to_string(),
                    mod_id: id.to_string(),
                    name: names.get(id).map_or(folder, String::as_str).to_string(),
                    priority: numbers.for_folder(folder),
                    is_pinned: given.keys().any(|other| return other.eq_ignore_ascii_case(folder)),
                    files: 0,
                    kinds: Vec::new(),
                    shared: 0,
                    won: 0,
                };
            });
            row.files = row.files.saturating_add(1);
            let kind = index.categories.kind_of(entry);
            match row.kinds.iter_mut().find(|(other, _)| return *other == kind)
            {
                Some((_, count)) => *count = count.saturating_add(1),
                None if kind.capabilities().contains(&RuntimeCapability::FolderPriorities) => {}
                None => row.kinds.push((kind, 1)),
            }
        }
        let (merged, clashes) = loaded_conflicts(index, &numbers);
        for clash in &clashes
        {
            for (place, folder) in clash.folders.iter().enumerate()
            {
                if let Some(row) = rows.get_mut(folder)
                {
                    row.shared = row.shared.saturating_add(clash.files.len());
                    row.won = row.won.saturating_add(if place == 0 && !clash.is_tied { clash.files.len() } else { 0 });
                }
            }
        }
        let mut rows: Vec<LadderRow> = rows.into_values().collect();
        for row in &mut rows
        {
            row.kinds.sort_by_key(|(_, count)| return std::cmp::Reverse(*count));
        }
        rows.sort_by_cached_key(|row| return (std::cmp::Reverse(row.priority), row.name.to_lowercase(), row.folder.clone()));
        let on: BTreeSet<&str> = index.entries.iter().flat_map(|entry| return entry.providers.iter().map(String::as_str)).collect();
        let mut beside: Vec<String> = on.difference(&loaded_mods).map(|id| return names.get(*id).map_or(*id, String::as_str).to_string()).collect();
        beside.sort_by_cached_key(|name| return name.to_lowercase());
        return Self { given: given.clone(), rows, clashes, merged, beside };
    }

    #[cfg(test)]
    pub(crate) fn made_up(rows: Vec<LadderRow>, clashes: Vec<Meeting>) -> Self
    {
        return Self { given: BTreeMap::new(), rows, clashes, merged: Vec::new(), beside: Vec::new() };
    }

    /// Whether it was made for these numbers of the user.
    pub(crate) fn is_for(&self, given: &BTreeMap<String, i32>) -> bool
    {
        return self.given == *given;
    }

    pub(crate) fn loaded(&self) -> usize
    {
        return self.rows.iter().filter(|row| return row.is_loaded()).count();
    }

    /// How many files only one of several folders can win.
    pub(crate) fn shared_files(&self) -> usize
    {
        return self.clashes.iter().map(|meeting| return meeting.files.len()).fold(0, usize::saturating_add);
    }

    pub(crate) fn row(&self, folder: &str) -> Option<&LadderRow>
    {
        return self.rows.iter().find(|row| return row.folder.eq_ignore_ascii_case(folder));
    }

    /// What each folder's number has to be so that the one at `from` stands at `to`,
    /// both counted among the loaded ones from the highest on.
    pub(crate) fn moved(&self, from: usize, to: usize, limit: i32) -> Vec<(String, i32)>
    {
        let loaded: Vec<(&str, i32)> = self.rows.iter().filter(|row| return row.is_loaded()).map(|row| return (row.folder.as_str(), row.priority)).collect();
        return numbers_after_move(&loaded, from, to, limit);
    }

    /// What it takes for `folder` to win over all others that meet it there.
    pub(crate) fn won_by(&self, clash: &Meeting, folder: &str, limit: i32) -> Vec<(String, i32)>
    {
        let place = |folder: &str| return self.rows.iter().position(|row| return row.folder == folder);
        let highest = clash.folders.iter().filter(|other| return *other != folder).filter_map(|other| return place(other)).min();
        return match (place(folder), highest)
        {
            (Some(from), Some(to)) if to < from => self.moved(from, to, limit),
            // It stands above them already, with the same number.
            (Some(from), Some(_)) if clash.is_tied => self.moved(from, from, limit),
            _ => Vec::new(),
        };
    }
}

/// The files that several loaded folders have: first those that are put together, then
/// those that one of them wins. A folder that is not loaded takes no part.
fn loaded_conflicts(index: &ContentIndex, numbers: &FolderLoaderPriorities) -> (Vec<Meeting>, Vec<Meeting>)
{
    let entries: Vec<_> = index.entries.iter().collect();
    let mut found = loader_conflicts(&entries, numbers, index.categories.loader_folders());
    for conflict in &mut found
    {
        conflict.contenders.retain(|contender| return contender.priority > NOT_LOADED);
    }
    found.retain(|conflict| return conflict.contenders.len() > 1);
    let (merged, clashes): (Vec<_>, Vec<_>) = found.into_iter().partition(|conflict| return conflict.mergeable);
    return (meetings_of(merged), meetings_of(clashes));
}

/// The files by the folders that have them, those with the most files first.
fn meetings_of(conflicts: Vec<FolderLoaderConflict>) -> Vec<Meeting>
{
    let mut by_folders: BTreeMap<Vec<String>, Meeting> = BTreeMap::new();
    for conflict in conflicts
    {
        let is_tied = matches!(conflict.contenders.as_slice(), [first, second, ..] if first.priority == second.priority);
        let folders: Vec<String> = conflict.contenders.into_iter().map(|contender| return contender.folder).collect();
        let meeting = by_folders.entry(folders.clone()).or_insert(Meeting { folders, is_tied, files: Vec::new() });
        meeting.files.push(conflict.asset);
    }
    let mut meetings: Vec<Meeting> = by_folders.into_values().collect();
    meetings.sort_by_key(|meeting| return std::cmp::Reverse(meeting.files.len()));
    return meetings;
}

/// The numbers to change so that the folder at `from` stands at `to`, in a list from
/// the highest number to the lowest. Where there is no number between its new
/// neighbours, as few of the others as possible make room.
pub(crate) fn numbers_after_move(folders: &[(&str, i32)], from: usize, to: usize, limit: i32) -> Vec<(String, i32)>
{
    let mut order = folders.to_vec();
    if from >= order.len()
    {
        return Vec::new();
    }
    let carried = order.remove(from);
    let to = to.min(order.len());
    order.insert(to, carried);
    let count = order.len();
    for others in 0..count
    {
        for above in 0..=others.min(to)
        {
            let start = to.saturating_sub(above);
            let end = to.saturating_add(others.saturating_sub(above));
            let Some(within) = order.get(start..=end) else
            {
                continue;
            };
            let upper = start.checked_sub(1).and_then(|before| return order.get(before)).map_or(limit.saturating_add(1), |(_, number)| return *number);
            let lower = order.get(end.saturating_add(1)).map_or(NOT_LOADED, |(_, number)| return *number);
            if let Some(numbers) = numbers_between(upper, lower, within.len())
            {
                return changed(within, &numbers);
            }
        }
    }
    // More folders than there are numbers: the last ones share the lowest.
    let numbers: Vec<i32> = (0..count).map(|place| return limit.saturating_sub(i32::try_from(place).unwrap_or(i32::MAX)).max(1)).collect();
    return changed(&order, &numbers);
}

fn changed(folders: &[(&str, i32)], numbers: &[i32]) -> Vec<(String, i32)>
{
    let pairs = folders.iter().zip(numbers).filter(|((_, now), number)| return now != *number);
    return pairs.map(|((folder, _), number)| return ((*folder).to_string(), *number)).collect();
}

/// So many different numbers below `upper` and above `lower`, evenly apart, the
/// highest first; nothing when there are not as many.
fn numbers_between(upper: i32, lower: i32, count: usize) -> Option<Vec<i32>>
{
    let room = i64::from(upper).saturating_sub(i64::from(lower));
    let parts = i64::try_from(count).ok()?.saturating_add(1);
    if room < parts
    {
        return None;
    }
    return (1..parts)
        .map(|part| {
            let down = part.saturating_mul(room).checked_div(parts)?;
            return i32::try_from(i64::from(upper).saturating_sub(down)).ok();
        })
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// The names from the highest number on, after the changes were made.
    fn order_after(folders: &[(&str, i32)], changes: &[(String, i32)]) -> Vec<(String, i32)>
    {
        let mut after: Vec<(String, i32)> = folders
            .iter()
            .map(|(name, number)| {
                let new = changes.iter().find(|(other, _)| return other == name).map_or(*number, |(_, number)| return *number);
                return ((*name).to_string(), new);
            })
            .collect();
        after.sort_by_key(|(_, number)| return std::cmp::Reverse(*number));
        return after;
    }

    #[test]
    fn a_folder_takes_a_number_between_its_new_neighbours()
    {
        let folders = [("a", 90), ("b", 60), ("c", 30), ("d", 10)];
        assert_eq!(numbers_after_move(&folders, 3, 1, 100), [("d".to_string(), 75)]);
        assert_eq!(numbers_after_move(&folders, 3, 0, 100), [("d".to_string(), 96)]);
        assert_eq!(numbers_after_move(&folders, 0, 99, 100), [("a".to_string(), 5)]);
        assert!(numbers_after_move(&folders, 7, 0, 100).is_empty());
    }

    #[test]
    fn where_there_is_no_room_as_few_as_possible_step_aside()
    {
        let folders = [("a", 100), ("b", 99), ("c", 98), ("d", 40)];
        let changes = numbers_after_move(&folders, 3, 1, 100);
        assert_eq!(changes.iter().map(|(name, _)| return name.as_str()).collect::<Vec<_>>(), ["d", "b", "c"]);
        let after = order_after(&folders, &changes);
        assert_eq!(after.iter().map(|(name, _)| return name.as_str()).collect::<Vec<_>>(), ["a", "d", "b", "c"]);

        // Two of the same number: which of them wins is not known, until one is moved.
        let changes = numbers_after_move(&[("a", 50), ("b", 50)], 1, 0, 100);
        assert_eq!(changes, [("b".to_string(), 76)]);
    }

    #[test]
    fn every_move_gives_an_order_without_equal_numbers()
    {
        let names: Vec<String> = (0..12).map(|place| return format!("f{place}")).collect();
        let folders: Vec<(&str, i32)> = names.iter().zip([12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]).map(|(name, number)| return (name.as_str(), number)).collect();
        for from in 0..folders.len()
        {
            for to in 0..folders.len()
            {
                let after = order_after(&folders, &numbers_after_move(&folders, from, to, 12));
                assert_eq!(after.get(to).map(|(name, _)| return name.as_str()), folders.get(from).map(|(name, _)| return *name));
                assert!(after.iter().zip(after.iter().skip(1)).all(|((_, one), (_, next))| return one > next), "{from} to {to}: {after:?}");
                assert!(after.iter().all(|(_, number)| return (1..=12).contains(number)));
            }
        }
    }
}
