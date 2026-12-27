//! Which of the differences the Compare tab lists, worked out once for each
//! change of what it lists by.

use super::super::{SaveEditorRow, StagedEdits};
use super::{FieldDifference, NamedChange};

/// What the list was worked out from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ListedBy
{
    pub(super) search: String,
    pub(super) group: Option<usize>,
    pub(super) only_editable: bool,
    /// Whether the differences are those by name.
    pub(super) is_by_name: bool,
    /// Which differences they are, and which edits are staged.
    pub(super) compared: u64,
    pub(super) edits: u64,
}

/// Places in the list of differences.
#[derive(Debug, Default)]
pub(super) struct Listing
{
    by: Option<ListedBy>,
    /// The differences that the search, the group and the tick box leave.
    pub(super) shown: Vec<usize>,
    /// Those of them whose value can be taken and is not staged yet.
    pub(super) open: Vec<usize>,
}

impl Listing
{
    pub(super) fn follow(&mut self, by: ListedBy, differences: &[FieldDifference], rows: &[SaveEditorRow], edits: &StagedEdits)
    {
        if self.by.as_ref() == Some(&by)
        {
            return;
        }
        let needle = by.search.trim().to_lowercase();
        self.shown.clear();
        self.open.clear();
        for (place, difference) in differences.iter().enumerate()
        {
            let row = difference.row.and_then(|index| return rows.get(index));
            let is_in_group = by.group.is_none_or(|group| return row.is_some_and(|row| return row.block == group));
            if !is_in_group || (by.only_editable && difference.refusal.is_some())
            {
                continue;
            }
            let is_wanted = needle.is_empty()
                || difference.address.to_lowercase().contains(&needle)
                || difference.named.as_ref().is_some_and(|named| return named.has(&needle))
                || row.is_some_and(|row| return row.note.to_lowercase().contains(&needle));
            if !is_wanted
            {
                continue;
            }
            self.shown.push(place);
            if difference.refusal.is_none() && !difference.is_staged(edits)
            {
                self.open.push(place);
            }
        }
        self.by = Some(by);
    }
}

impl NamedChange
{
    /// Whether `needle`, in small letters, is in what is shown of it.
    fn has(&self, needle: &str) -> bool
    {
        let shown = [Some(&self.group), Some(&self.name), self.ours.as_ref(), self.theirs.as_ref()];
        return shown.into_iter().flatten().any(|text| return text.to_lowercase().contains(needle));
    }
}

impl FieldDifference
{
    /// Whether the other save's value is staged already.
    pub(crate) fn is_staged(&self, edits: &StagedEdits) -> bool
    {
        return self.theirs.is_some() && edits.get(&self.address) == self.theirs.as_deref();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FieldKind;

    #[test]
    fn the_list_follows_the_search_the_group_and_the_edits()
    {
        let row = |address: &str, note: &str, block: usize| {
            let row = SaveEditorRow::plain(address.to_string(), "1".to_string(), block, FieldKind::Text);
            return SaveEditorRow { note: note.to_string(), ..row };
        };
        let rows = [row("cash", "Money of the player", 0), row("ammo", "", 1), row("count", "", 1)];
        let difference = |index: usize, address: &str, refusal: Option<&'static str>| {
            return FieldDifference { address: address.to_string(), row: Some(index), theirs: Some("2".to_string()), refusal, named: None };
        };
        let differences = [difference(0, "cash", None), difference(1, "ammo", None), difference(2, "count", Some("a count"))];
        let mut edits = StagedEdits::default();
        let mut listing = Listing::default();
        let by = |search: &str, group: Option<usize>, only_editable: bool, edits: &StagedEdits| {
            return ListedBy { search: search.to_string(), group, only_editable, is_by_name: false, compared: 0, edits: edits.revision() };
        };
        listing.follow(by("", None, false, &edits), &differences, &rows, &edits);
        assert_eq!((listing.shown.as_slice(), listing.open.as_slice()), (&[0, 1, 2][..], &[0, 1][..]));
        listing.follow(by("", Some(1), true, &edits), &differences, &rows, &edits);
        assert_eq!(listing.shown, [1]);
        listing.follow(by("MONEY", None, false, &edits), &differences, &rows, &edits);
        assert_eq!(listing.shown, [0], "the meaning is searched too");

        edits.change("cash", Some("2".to_string()));
        listing.follow(by("", None, false, &edits), &differences, &rows, &edits);
        assert_eq!((listing.shown.as_slice(), listing.open.as_slice()), (&[0, 1, 2][..], &[1][..]));
    }
}
