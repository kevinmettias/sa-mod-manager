//! The fields in which two saves differ, and which of the other save's values
//! mean the same in the opened one.

use super::super::{SaveEditorLoaded, SaveEditorRow};
use super::{ComparedSave, ComparedValue};
use crate::capabilities::save_layout::Transfer;
use crate::capabilities::save_sheet::named_differences;
use std::collections::{BTreeMap, BTreeSet};

/// One field that is not the same in both saves; `None` where a save has no
/// such field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FieldDifference
{
    pub(crate) address: String,
    /// The opened save's row.
    pub(crate) row: Option<usize>,
    pub(crate) theirs: Option<String>,
    /// Why the opened save cannot take the other one's value, in words.
    pub(crate) refusal: Option<&'static str>,
    /// How it reads to a player, in the list by name.
    pub(crate) named: Option<NamedChange>,
}

/// A difference by the name of the value, with what both saves hold in words;
/// `None` where a save has no such value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NamedChange
{
    pub(crate) group: String,
    pub(crate) name: String,
    pub(crate) ours: Option<String>,
    pub(crate) theirs: Option<String>,
}

const NOT_IN_THE_OPENED: &str = "Only the other save has this field";
const NONE_THERE: &str = "The other save has none of it. That comes along with what it belongs to, such as the weapons for it";

/// What a player looks for and finds different in the other save. A weapon that
/// both carry is the same one wherever it is kept, so its value is taken from
/// where the other save has it to where the opened one has it.
pub(super) fn named_changes(loaded: &SaveEditorLoaded, other: &ComparedSave) -> Vec<FieldDifference>
{
    let ours = loaded.sheet.told(|address| return loaded.row(address).map(|row| return row.value.as_str()));
    let theirs = other.sheet.told(|address| return other.values.get(address).map(|value| return value.value.as_str()));
    let changes = named_differences(ours, theirs).into_iter().filter_map(|change| {
        let either = change.either()?.clone();
        let row = change.ours.as_ref().and_then(|value| return loaded.positions.get(&value.address)).copied();
        let held = change.theirs.as_ref().and_then(|value| return other.values.get(&value.address));
        let is_none_here = change.ours.as_ref().is_some_and(|value| return loaded.sheet.is_none_at(&value.address, &value.value));
        let is_none_there = change.theirs.as_ref().is_some_and(|value| return other.sheet.is_none_at(&value.address, &value.value));
        return Some(FieldDifference {
            address: either.address,
            row,
            refusal: refusal_by_name(row.and_then(|row| return loaded.rows.get(row)), held, [is_none_here, is_none_there]),
            named: Some(NamedChange {
                group: either.group,
                name: either.name,
                ours: change.ours.map(|value| return value.told),
                theirs: change.theirs.as_ref().map(|value| return value.told.clone()),
            }),
            theirs: change.theirs.map(|value| return value.value),
        });
    });
    return changes.collect();
}

/// The fields that differ, by name and in the order of the opened save; the ones
/// only the other save has come last. Records can lie elsewhere in another
/// save, so the name decides and not the place in the file.
pub(super) fn differences(rows: &[SaveEditorRow], theirs: &BTreeMap<String, ComparedValue>) -> Vec<FieldDifference>
{
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, row) in rows.iter().enumerate()
    {
        seen.insert(row.address.as_str());
        let other = theirs.get(&row.address);
        // An address the user typed in is not listed for the other save.
        if other.is_some_and(|other| return other.value == row.value) || (other.is_none() && row.is_added)
        {
            continue;
        }
        found.push(FieldDifference {
            address: row.address.clone(),
            row: Some(index),
            theirs: other.map(|other| return other.value.clone()),
            refusal: refusal(row, other, false),
            named: None,
        });
    }
    for (address, other) in theirs.iter().filter(|(address, _)| return !seen.contains(address.as_str()))
    {
        found.push(FieldDifference {
            address: address.clone(),
            row: None,
            theirs: Some(other.value.clone()),
            refusal: Some(NOT_IN_THE_OPENED),
            named: None,
        });
    }
    return found;
}

/// Why a value that has a name does not fit. What the opened save has none of can be had
/// along with what it belongs to, and the question before saving tells when that is missing.
fn refusal_by_name(row: Option<&SaveEditorRow>, other: Option<&ComparedValue>, [is_none_here, is_none_there]: [bool; 2]) -> Option<&'static str>
{
    let Some(row) = row else
    {
        return Some(NOT_IN_THE_OPENED);
    };
    return refusal(row, other, is_none_here).or(is_none_there.then_some(NONE_THERE));
}

/// Why the value of the other save does not fit, unless the opened one says with a special
/// value that it has none.
fn refusal(row: &SaveEditorRow, other: Option<&ComparedValue>, is_none_here: bool) -> Option<&'static str>
{
    let Some(other) = other else
    {
        return Some("The other save does not have this field");
    };
    if !row.editable
    {
        return Some("This field cannot be edited");
    }
    if row.is_out_of_bounds && !is_none_here
    {
        return Some("The opened save holds a special value here, such as \"not recorded\", and has nothing to replace");
    }
    return match (&row.transfer, &other.transfer)
    {
        (Transfer::Never, _) | (_, Transfer::Never) =>
        {
            Some("This only fits the save it is in: a count, a handle or a running script")
        }
        (ours, theirs) if ours != theirs => Some("In the other save this record is about something else"),
        _ => None,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FieldKind;

    fn row(address: &str, value: &str) -> SaveEditorRow
    {
        return SaveEditorRow::plain(address.to_string(), value.to_string(), 0, FieldKind::Text);
    }

    fn values(pairs: &[(&str, &str, Transfer)]) -> BTreeMap<String, ComparedValue>
    {
        let value = |value: &str, transfer: &Transfer| return ComparedValue { value: value.to_string(), transfer: transfer.clone() };
        return pairs.iter().map(|(address, held, transfer)| return ((*address).to_string(), value(held, transfer))).collect();
    }

    #[test]
    fn fields_are_compared_by_name_and_the_other_saves_own_ones_come_last()
    {
        let typed_in = SaveEditorRow { is_added: true, ..row("block.1.u8.0x5", "7") };
        let rows = [row("money", "10"), row("health", "100"), row("car.0", "x"), typed_in];
        let free = Transfer::Free;
        let theirs = values(&[("health", "100", free.clone()), ("money", "25", free.clone()), ("bus.0", "y", free)]);
        let found = differences(&rows, &theirs);
        let expected = [("money", Some(0), Some("25"), true), ("car.0", Some(2), None, false), ("bus.0", None, Some("y"), false)];
        let found: Vec<_> = found
            .iter()
            .map(|one| return (one.address.as_str(), one.row, one.theirs.as_deref(), one.refusal.is_none()))
            .collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn a_value_is_taken_only_where_it_means_the_same()
    {
        let pistol = || return Transfer::Same("pistol".into());
        let rifle = || return Transfer::Same("rifle".into());
        let with = |address: &str, transfer: Transfer| return SaveEditorRow { transfer, ..row(address, "1") };
        let rows = [
            with("weapons[0].ammo", pistol()),
            with("weapons[1].ammo", pistol()),
            with("weapon_count", Transfer::Never),
            SaveEditorRow { is_out_of_bounds: true, ..row("best_result", "-1") },
            SaveEditorRow { editable: false, ..row("weapons[0].name", "1") },
            row("cash", "1"),
        ];
        let theirs = values(&[
            ("weapons[0].ammo", "2", pistol()),
            ("weapons[1].ammo", "2", rifle()),
            ("weapon_count", "2", Transfer::Never),
            ("best_result", "2", Transfer::Free),
            ("weapons[0].name", "2", Transfer::Free),
            ("cash", "2", Transfer::Free),
        ]);
        let found = differences(&rows, &theirs);
        let offered: Vec<&str> = found.iter().filter(|one| return one.refusal.is_none()).map(|one| return one.address.as_str()).collect();
        assert_eq!(offered, ["weapons[0].ammo", "cash"]);
        assert_eq!(found.len(), 6, "all of them are still shown");
    }

    /// The rounds of a weapon come and go with it.
    #[test]
    fn none_of_something_is_not_taken_and_can_be_filled()
    {
        let theirs = |value: &str| return ComparedValue { value: value.to_string(), transfer: Transfer::Free };
        let none_here = SaveEditorRow { is_out_of_bounds: true, ..row("rounds", "-1") };
        assert_eq!(refusal_by_name(Some(&none_here), Some(&theirs("60")), [true, false]), None);
        assert_eq!(refusal_by_name(Some(&row("rounds", "60")), Some(&theirs("-1")), [false, true]), Some(NONE_THERE));
        assert_eq!(refusal_by_name(None, Some(&theirs("60")), [false, false]), Some(NOT_IN_THE_OPENED));
        assert!(refusal_by_name(Some(&none_here), Some(&theirs("60")), [false, false]).is_some(), "nothing says what the number means");
    }
}
