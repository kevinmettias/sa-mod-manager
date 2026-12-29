//! Two files that one template was run over: which of their values are different, by their names.
//!
//! What stands behind a list that has become longer is at other places in the second file. By name it is still found.

use super::Outcome;
use crate::field::{Field, FieldValue};
use sa_mod_manager_byte_editing::source::ByteSource;
use std::collections::HashMap;

/// When more values of an array than this are different, they are one line.
const MOST_OF_ARRAY: usize = 24;

/// A value of one of the files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedValue
{
    pub at: u64,
    pub length: u64,
    pub shown: String,
}

/// Something that is not the same in both. A structure that only one of them has is one difference, with no value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedDifference
{
    pub name: String,
    pub first: Option<NamedValue>,
    pub second: Option<NamedValue>,
}

/// The first of the differences, and how many there are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ValueDifferences
{
    pub listed: Vec<NamedDifference>,
    pub count: usize,
}

impl ValueDifferences
{
    fn push(&mut self, most: usize, difference: impl FnOnce() -> NamedDifference)
    {
        self.count = self.count.saturating_add(1);
        if self.listed.len() < most
        {
            self.listed.push(difference());
        }
    }
}

/// Compare what a template found in two files. At most `most` differences are listed.
#[must_use]
pub fn compared((first, first_bytes): (&Outcome, &dyn ByteSource), (second, second_bytes): (&Outcome, &dyn ByteSource), most: usize) -> ValueDifferences
{
    let mut found = ValueDifferences::default();
    // Several can have the same name. The first is then compared with the first, and so on.
    let mut there: HashMap<String, Vec<&Field>> = HashMap::new();
    second.walk_named(&mut |name, field| {
        if !field.is_hidden
        {
            there.entry(name.to_string()).or_default().push(field);
        }
        return !field.is_hidden;
    });
    let mut met: HashMap<String, usize> = HashMap::new();
    first.walk_named(&mut |name, field| {
        if field.is_hidden
        {
            return false;
        }
        let number = met.entry(name.to_string()).or_default();
        let other = there.get(name).and_then(|same| return same.get(*number)).copied();
        *number = number.saturating_add(1);
        let Some(other) = other else
        {
            found.push(most, || return NamedDifference { name: name.to_string(), first: Some(value_of(field, first_bytes)), second: None });
            return false;
        };
        compare_values(name, (field, first_bytes), (other, second_bytes), most, &mut found);
        return true;
    });
    let mut seen: HashMap<String, usize> = HashMap::new();
    second.walk_named(&mut |name, field| {
        if field.is_hidden
        {
            return false;
        }
        let number = seen.entry(name.to_string()).or_default();
        let is_met = met.get(name).is_some_and(|count| return *number < *count);
        *number = number.saturating_add(1);
        if !is_met
        {
            found.push(most, || return NamedDifference { name: name.to_string(), first: None, second: Some(value_of(field, second_bytes)) });
        }
        return is_met;
    });
    return found;
}

fn value_of(field: &Field, source: &dyn ByteSource) -> NamedValue
{
    return NamedValue { at: field.at, length: field.length, shown: field.shown_value(source) };
}

fn compare_values(name: &str, (field, bytes): (&Field, &dyn ByteSource), (other, other_bytes): (&Field, &dyn ByteSource), most: usize, found: &mut ValueDifferences)
{
    let is_same = match (&field.value, &other.value)
    {
        // What is in a structure is compared by itself.
        (FieldValue::Group, FieldValue::Group) => true,
        // The bytes hold other bits as well.
        (FieldValue::Bits { value, .. }, FieldValue::Bits { value: other, .. }) => value == other,
        _ => field.length == other.length && all_bytes(field, bytes) == all_bytes(other, other_bytes),
    };
    if is_same
    {
        return;
    }
    if let (FieldValue::Row { count, .. }, FieldValue::Row { count: other_count, .. }) = (&field.value, &other.value)
    {
        let entries = |index: u64| return field.entry(index).zip(other.entry(index)).filter(|(own, other)| return all_bytes(own, bytes) != all_bytes(other, other_bytes));
        let differing: Vec<(u64, (Field, Field))> = (0..*count.min(other_count)).filter_map(|index| return entries(index).map(|both| return (index, both))).take(MOST_OF_ARRAY.saturating_add(1)).collect();
        if count == other_count && differing.len() <= MOST_OF_ARRAY
        {
            for (index, (own, other)) in &differing
            {
                found.push(most, || return NamedDifference { name: format!("{name}[{index}]"), first: Some(value_of(own, bytes)), second: Some(value_of(other, other_bytes)) });
            }
            return;
        }
    }
    found.push(most, || return NamedDifference { name: name.to_string(), first: Some(value_of(field, bytes)), second: Some(value_of(other, other_bytes)) });
}

fn all_bytes(field: &Field, source: &dyn ByteSource) -> Vec<u8>
{
    return source.bytes_up_to(field.at, usize::try_from(field.length).unwrap_or(usize::MAX));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::trials::found_pattern;

    const TEXT: &str = "
        enum Gang : u8 { Grove = 1, Ballas = 5 };
        bitfield Bits { low : 4; high : 4; };
        struct Man { u16 health; Gang gang; };
        struct All { u8 count; Man men[count]; u16 scores[4]; Bits bits; u32 money; };
        All all @ 0;";

    fn save(men: &[(u16, u8)], scores: [u16; 4], bits: u8, money: u32) -> Vec<u8>
    {
        let mut bytes = vec![u8::try_from(men.len()).expect("few")];
        for (health, gang) in men
        {
            bytes.extend(health.to_le_bytes());
            bytes.push(*gang);
        }
        bytes.extend(scores.iter().flat_map(|score| return score.to_le_bytes()));
        bytes.push(bits);
        bytes.extend(money.to_le_bytes());
        return bytes;
    }

    fn told(first: &[u8], second: &[u8], most: usize) -> (Vec<String>, usize)
    {
        let found = compared((&found_pattern(TEXT, first), &first), (&found_pattern(TEXT, second), &second), most);
        let side = |value: &Option<NamedValue>| return value.as_ref().map_or("-".to_string(), |value| return value.shown.clone());
        return (found.listed.iter().map(|one| return format!("{}: {} > {}", one.name, side(&one.first), side(&one.second))).collect(), found.count);
    }

    #[test]
    fn what_changed_is_told_by_its_name_also_behind_a_list_that_grew()
    {
        let before = save(&[(100, 1), (60, 5)], [1, 2, 3, 4], 0x21, 500);
        let after = save(&[(100, 1), (55, 1), (80, 5)], [1, 2, 9, 4], 0x31, 450);
        let (lines, count) = told(&before, &after, 100);
        assert_eq!(lines, [
            "all.count: 2 > 3",
            "all.men[1].health: 60 > 55",
            "all.men[1].gang: Ballas (5) > Grove (1)",
            "all.scores[2]: 3 > 9",
            "all.bits.high: 2 > 3",
            "all.money: 500 > 450",
            // A man who is new is one line, and not one for each thing he has.
            "all.men[2]: - > ",
        ]);
        assert_eq!(count, 7);
        assert_eq!(told(&after, &before, 2).1, 7, "all are counted, and two are listed");
        assert_eq!(told(&after, &after, 100), (Vec::new(), 0));
    }

    #[test]
    fn where_it_stands_is_told_for_both_files()
    {
        let before = save(&[], [0; 4], 0, 7);
        let after = save(&[(1, 1)], [0; 4], 0, 8);
        let found = compared((&found_pattern(TEXT, &before), &before), (&found_pattern(TEXT, &after), &after), 100);
        let money = found.listed.iter().find(|one| return one.name == "all.money").expect("it changed");
        assert_eq!((money.first.as_ref().map(|value| return value.at), money.second.as_ref().map(|value| return value.at)), (Some(10), Some(13)));
    }

    #[test]
    fn many_values_of_an_array_are_one_line()
    {
        let text = "u8 map[200] @ 0;";
        let (before, after) = (vec![1_u8; 200], vec![2_u8; 200]);
        let found = compared((&found_pattern(text, &before), &before), (&found_pattern(text, &after), &after), 100);
        assert_eq!((found.count, found.listed[0].name.as_str()), (1, "map"));
    }

    #[test]
    fn things_of_one_name_are_compared_in_their_order()
    {
        let text = "u8 a @ 0; u8 b @ 1; u8 a @ 2;";
        let found = compared((&found_pattern(text, &[1, 2, 3]), &[1_u8, 2, 3].as_slice()), (&found_pattern(text, &[1, 2, 4]), &[1_u8, 2, 4].as_slice()), 100);
        assert_eq!((found.count, found.listed[0].first.as_ref().map(|value| return value.at)), (1, Some(2)));
    }
}
