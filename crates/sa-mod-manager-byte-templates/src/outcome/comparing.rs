//! Two files that one template was run over: which of their values are different, by their names.
//!
//! What stands behind a list that has become longer is at other places in the second file. By name it is still found.

mod lined_up;

use self::lined_up::lined_up;
use super::Outcome;
use crate::field::{Field, FieldValue};
use sa_mod_manager_byte_editing::source::ByteSource;
use std::collections::{HashMap, VecDeque};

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
    /// Its name in the first file, or in the second when only that has it.
    pub name: String,
    /// What it is called in the second file, when that is something else: an entry of a list that has moved.
    pub name_there: Option<String>,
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
///
/// A list of which one file has more is lined up first, by what its entries hold: when a car was put in between, the
/// ones behind it are still compared with themselves. A list that is as long in both is compared place by place.
#[must_use]
pub fn compared((first, first_bytes): (&Outcome, &dyn ByteSource), (second, second_bytes): (&Outcome, &dyn ByteSource), most: usize) -> ValueDifferences
{
    let mut comparison = Comparison { first: first_bytes, second: second_bytes, most, found: ValueDifferences::default() };
    comparison.levels("", &first.fields, "", &second.fields);
    return comparison.found;
}

/// Fields beside each other that belong together: one by itself, or the entries of a list.
struct Part<'f>
{
    /// The name without the number of an entry.
    name: &'f str,
    is_list: bool,
    fields: Vec<&'f Field>,
}

/// The name of an entry without its number: nothing for `[3]`, and `part` for `part[3]`.
fn list_of(name: &str) -> Option<&str>
{
    let (list, number) = name.strip_suffix(']')?.rsplit_once('[')?;
    return (!number.is_empty() && number.bytes().all(|digit| return digit.is_ascii_digit())).then_some(list);
}

fn parts(fields: &[Field]) -> Vec<Part<'_>>
{
    let mut parts: Vec<Part<'_>> = Vec::new();
    for field in fields.iter().filter(|field| return !field.is_hidden)
    {
        let list = list_of(&field.name);
        let name = list.unwrap_or(&field.name);
        match parts.last_mut().filter(|last| return list.is_some() && last.is_list && last.name == name)
        {
            Some(last) => last.fields.push(field),
            None => parts.push(Part { name, is_list: list.is_some(), fields: vec![field] }),
        }
    }
    return parts;
}

fn joined(before: &str, name: &str) -> String
{
    let between = if before.is_empty() || name.starts_with('[') { "" } else { "." };
    return format!("{before}{between}{name}");
}

struct Comparison<'s>
{
    first: &'s dyn ByteSource,
    second: &'s dyn ByteSource,
    most: usize,
    found: ValueDifferences,
}

impl Comparison<'_>
{
    /// Compare the fields in one structure with those in the one that it is compared with.
    fn levels(&mut self, here: &str, first: &[Field], there: &str, second: &[Field])
    {
        // Several can have the same name. The first is then compared with the first, and so on. One thing by itself has
        // no number, and is a list as soon as there are two.
        let mut others: HashMap<&str, VecDeque<Part<'_>>> = HashMap::new();
        let mut order = Vec::new();
        for part in parts(second)
        {
            order.push(part.name);
            others.entry(part.name).or_default().push_back(part);
        }
        for part in parts(first)
        {
            match others.get_mut(part.name).and_then(VecDeque::pop_front)
            {
                Some(other) => self.entries(here, &part, there, &other),
                None => part.fields.iter().for_each(|field| self.only_one(here, field, true)),
            }
        }
        for name in order
        {
            for field in others.get_mut(name).and_then(VecDeque::pop_front).iter().flat_map(|part| return &part.fields)
            {
                self.only_one(there, field, false);
            }
        }
    }

    fn entries(&mut self, here: &str, part: &Part<'_>, there: &str, other: &Part<'_>)
    {
        let pairs = if part.fields.len() == other.fields.len()
        {
            (0..part.fields.len()).map(|index| return (Some(index), Some(index))).collect()
        }
        else
        {
            let hold = |fields: &[&Field], source: &dyn ByteSource| return fields.iter().map(|field| return all_bytes(field, source)).collect::<Vec<_>>();
            lined_up(&hold(&part.fields, self.first), &hold(&other.fields, self.second))
        };
        for (own, others) in pairs
        {
            let own = own.and_then(|index| return part.fields.get(index));
            let others = others.and_then(|index| return other.fields.get(index));
            match (own, others)
            {
                (Some(own), Some(other)) => self.both(here, own, there, other),
                (Some(own), None) => self.only_one(here, own, true),
                (None, Some(other)) => self.only_one(there, other, false),
                (None, None) => {}
            }
        }
    }

    fn only_one(&mut self, before: &str, field: &Field, is_first: bool)
    {
        let value = value_of(field, if is_first { self.first } else { self.second });
        let (first, second) = if is_first { (Some(value), None) } else { (None, Some(value)) };
        self.found.push(self.most, || return NamedDifference { name: joined(before, &field.name), name_there: None, first, second });
    }

    fn both(&mut self, here: &str, field: &Field, there: &str, other: &Field)
    {
        let (here, there) = (joined(here, &field.name), joined(there, &other.name));
        compare_values([&here, &there], (field, self.first), (other, self.second), self.most, &mut self.found);
        self.levels(&here, &field.children, &there, &other.children);
    }
}

fn value_of(field: &Field, source: &dyn ByteSource) -> NamedValue
{
    return NamedValue { at: field.at, length: field.length, shown: field.shown_value(source) };
}

fn compare_values([name, there]: [&str; 2], (field, bytes): (&Field, &dyn ByteSource), (other, other_bytes): (&Field, &dyn ByteSource), most: usize, found: &mut ValueDifferences)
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
    let name_there = |number: &str| return (name != there).then(|| return format!("{there}{number}"));
    if let (FieldValue::Row { count, .. }, FieldValue::Row { count: other_count, .. }) = (&field.value, &other.value)
    {
        let entries = |index: u64| return field.entry(index).zip(other.entry(index)).filter(|(own, other)| return all_bytes(own, bytes) != all_bytes(other, other_bytes));
        let differing: Vec<(u64, (Field, Field))> = (0..*count.min(other_count)).filter_map(|index| return entries(index).map(|both| return (index, both))).take(MOST_OF_ARRAY.saturating_add(1)).collect();
        if count == other_count && differing.len() <= MOST_OF_ARRAY
        {
            for (index, (own, other)) in &differing
            {
                found.push(most, || return NamedDifference { name: format!("{name}[{index}]"), name_there: name_there(&format!("[{index}]")), first: Some(value_of(own, bytes)), second: Some(value_of(other, other_bytes)) });
            }
            return;
        }
    }
    found.push(most, || return NamedDifference { name: name.to_string(), name_there: name_there(""), first: Some(value_of(field, bytes)), second: Some(value_of(other, other_bytes)) });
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
            // A man who is new is one line, and not one for each thing he has. The one of the Ballas is still himself.
            "all.men[1]: - > ",
            "all.men[1].health: 60 > 80",
            "all.scores[2]: 3 > 9",
            "all.bits.high: 2 > 3",
            "all.money: 500 > 450",
        ]);
        assert_eq!(count, 6);
        let (listed, count) = told(&after, &before, 2);
        assert_eq!((listed.len(), count), (2, 6), "all are counted, and two are listed");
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

    #[test]
    fn an_entry_that_has_moved_is_called_by_both_its_names()
    {
        let before = save(&[(100, 1), (60, 5), (70, 5)], [0; 4], 0, 7);
        let after = save(&[(60, 5), (75, 5)], [0; 4], 0, 7);
        let found = compared((&found_pattern(TEXT, &before), &before), (&found_pattern(TEXT, &after), &after), 100);
        let names: Vec<_> = found.listed.iter().map(|one| return (one.name.as_str(), one.name_there.as_deref())).collect();
        assert_eq!(names, [("all.count", None), ("all.men[0]", None), ("all.men[2].health", Some("all.men[1].health"))]);
    }

    #[test]
    fn a_list_that_is_as_long_as_before_is_compared_place_by_place()
    {
        let (before, after) = (save(&[(100, 1), (60, 5)], [0; 4], 0, 7), save(&[(60, 5), (100, 1)], [0; 4], 0, 7));
        assert_eq!(told(&before, &after, 100).1, 4, "each place of a list can mean something, as a garage does");
    }

    #[test]
    fn one_thing_becomes_a_list_when_a_second_comes()
    {
        use crate::trials::found_template;
        let text = "while (!FEof()) { struct { uchar a; uchar b; } part; }";
        let (before, after) = ([1_u8, 2], [9_u8, 9, 1, 3]);
        let found = compared((&found_template(text, &before), &before.as_slice()), (&found_template(text, &after), &after.as_slice()), 100);
        let names: Vec<_> = found.listed.iter().map(|one| return (one.name.as_str(), one.name_there.as_deref())).collect();
        assert_eq!(names, [("part[0]", None), ("part.b", Some("part[1].b"))]);
    }
}
