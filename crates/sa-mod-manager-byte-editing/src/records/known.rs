//! The lists whose places have names, such as `garage[3].model`: nothing has to be guessed about them.

use super::{Column, Records};
use crate::source::ByteSource;
use crate::values::ValueKind;
use std::collections::BTreeMap;

/// Two things in a row are a list when somebody has numbered them.
const FEWEST: usize = 2;

/// A place that somebody gave a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedPlace
{
    pub name: String,
    pub at: u64,
    pub length: usize,
    pub kind: ValueKind,
}

/// A list that is made of named places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownList
{
    pub name: String,
    pub from: u64,
    /// How many bytes a record has.
    pub length: usize,
    pub count: u64,
    /// The columns with their names, in the order in which they stand. Of one without a name only the kind is known.
    columns: Vec<(Column, String)>,
}

impl KnownList
{
    /// A list that somebody has described.
    #[must_use]
    pub fn new(name: &str, from: u64, length: usize, count: u64, columns: Vec<(Column, String)>) -> Self
    {
        return Self { name: name.to_string(), from, length, count, columns };
    }

    #[must_use]
    pub fn contains(&self, at: u64) -> bool
    {
        let wide = u64::try_from(self.length).unwrap_or(u64::MAX);
        return at >= self.from && at < self.from.saturating_add(wide.saturating_mul(self.count));
    }

    /// The list as a table. What has no name between the columns is shown as bytes.
    #[must_use]
    pub fn records(&self, source: &dyn ByteSource) -> Records
    {
        let mut list = Records { from: self.from, length: self.length, count: self.count, has_count: false, columns: Vec::new(), names: Vec::new() };
        let mut columns = Vec::new();
        let mut reached = 0_usize;
        let gap = |from: usize, to: usize| return Some(Column { offset: from, length: to.saturating_sub(from), kind: ValueKind::Bytes, is_same: false }).filter(|gap| return gap.length > 0);
        for (column, name) in &self.columns
        {
            columns.extend(gap(reached, column.offset));
            columns.push(*column);
            if !name.is_empty()
            {
                list.names.push((column.offset, name.clone()));
            }
            reached = column.offset.saturating_add(column.length);
        }
        columns.extend(gap(reached, self.length));
        for column in &mut columns
        {
            column.is_same = list.is_same(source, column.offset, column.length);
        }
        list.columns = columns;
        return list;
    }
}

/// One value of every record: those of the same name but for the number, at the same distance from each other.
struct Row<'n>
{
    before: &'n str,
    after: &'n str,
    first: u64,
    from: u64,
    step: u64,
    count: u64,
    length: usize,
    kind: ValueKind,
}

impl Row<'_>
{
    /// What the names of one list have in common at least.
    fn family(&self) -> &str
    {
        return self.before.split('.').next().unwrap_or_default();
    }
}

/// `cars[3].model` as `cars`, 3 and `.model`. Of several numbers the last is meant.
fn numbered(name: &str) -> Option<(&str, u64, &str)>
{
    let (before, rest) = name.rsplit_once('[')?;
    let (number, after) = rest.split_once(']')?;
    return Some((before, number.parse().ok()?, after));
}

/// The lists that the names speak of, in the order in which they stand in the file.
#[must_use]
pub fn known_lists(places: &[NamedPlace]) -> Vec<KnownList>
{
    let mut same: BTreeMap<(&str, &str), Vec<(u64, &NamedPlace)>> = BTreeMap::new();
    for place in places
    {
        if let Some((before, number, after)) = numbered(&place.name)
        {
            same.entry((before, after)).or_default().push((number, place));
        }
    }
    let mut rows: Vec<Row<'_>> = Vec::new();
    for ((before, after), mut numbered) in same
    {
        numbered.sort_by_key(|(number, _)| return *number);
        rows.extend(rows_of(before, after, &numbered));
    }
    rows.sort_by(|one, other| return (one.family(), one.step, one.first, one.count, one.from, one.length).cmp(&(other.family(), other.step, other.first, other.count, other.from, other.length)));
    let mut lists: Vec<KnownList> = Vec::new();
    let mut rest = rows.as_slice();
    while let Some(first) = rest.first()
    {
        let is_beside = |row: &&Row<'_>| {
            let is_alike = (row.family(), row.step, row.first, row.count) == (first.family(), first.step, first.first, first.count);
            return is_alike && row.from.saturating_add(u64::try_from(row.length).unwrap_or(u64::MAX)) <= first.from.saturating_add(first.step);
        };
        let (own, others) = rest.split_at(rest.iter().take_while(is_beside).count().max(1));
        lists.extend(list_of(own));
        rest = others;
    }
    lists.sort_by_key(|list| return list.from);
    return lists;
}

/// The stretches in which the places with one name follow each other at the same distance.
fn rows_of<'n>(before: &'n str, after: &'n str, numbered: &[(u64, &'n NamedPlace)]) -> Vec<Row<'n>>
{
    let mut rows = Vec::new();
    let mut rest = numbered;
    while let [(first, place), (second, next), ..] = rest
    {
        let step = next.at.checked_sub(place.at).filter(|step| return *second == first.saturating_add(1) && *step >= u64::try_from(place.length).unwrap_or(u64::MAX) && *step > 0);
        let Some(step) = step else
        {
            rest = rest.get(1..).unwrap_or_default();
            continue;
        };
        let is_next = |(index, (number, found)): &(usize, &(u64, &NamedPlace))| {
            let index = u64::try_from(*index).unwrap_or(u64::MAX);
            return *number == first.saturating_add(index) && found.at == place.at.saturating_add(step.saturating_mul(index)) && (found.length, found.kind) == (place.length, place.kind);
        };
        let count = rest.iter().enumerate().take_while(is_next).count();
        if count >= FEWEST
        {
            rows.push(Row { before, after, first: *first, from: place.at, step, count: u64::try_from(count).unwrap_or(0), length: place.length, kind: place.kind });
        }
        rest = rest.get(count.max(1)..).unwrap_or_default();
    }
    return rows;
}

fn list_of(rows: &[Row<'_>]) -> Option<KnownList>
{
    let first = rows.first()?;
    let name = rows.iter().map(|row| return row.before).min_by_key(|before| return before.len())?;
    let mut columns: Vec<(Column, String)> = Vec::new();
    for row in rows
    {
        let offset = usize::try_from(row.from.saturating_sub(first.from)).ok()?;
        // Two names can stand for the same bytes, such as a number and the bits in it. The first is taken.
        if columns.last().is_some_and(|(column, _)| return offset < column.offset.saturating_add(column.length))
        {
            continue;
        }
        let own = format!("{}{}", row.before.strip_prefix(name).unwrap_or(row.before), row.after);
        let own = own.trim_matches('.');
        let own = if own.is_empty() { name.rsplit('.').next().unwrap_or(name) } else { own };
        columns.push((Column { offset, length: row.length, kind: row.kind, is_same: false }, own.to_string()));
    }
    return Some(KnownList { name: name.to_string(), from: first.from, length: usize::try_from(first.step).ok()?, count: first.count, columns });
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn place(name: String, at: u64, kind: &str) -> NamedPlace
    {
        let kind = ValueKind::parse(kind).expect("known");
        return NamedPlace { name, at, length: kind.length().unwrap_or(8), kind };
    }

    /// Four cars of 16 bytes from 100 on, scores behind them, and what is in no list.
    fn places() -> Vec<NamedPlace>
    {
        let mut places = vec![place("money".to_string(), 0, "i32"), place("cars.count".to_string(), 96, "i32")];
        for index in 0..4
        {
            let at = 100 + index * 16;
            places.push(place(format!("cars[{index}].model"), at, "u16"));
            places.push(place(format!("cars.mod.0[{index}]"), at + 4, "u16"));
            places.push(place(format!("cars[{index}].name"), at + 6, "text"));
            places.push(place(format!("cars[{index}].flags"), at, "u8"));
        }
        places.extend((0..5).map(|index| return place(format!("stats.scores[{}]", index + 1), 200 + index * 4, "f32")));
        return places;
    }

    #[test]
    fn the_names_say_where_the_lists_are()
    {
        let lists = known_lists(&places());
        let told: Vec<_> = lists.iter().map(|list| return (list.name.as_str(), list.from, list.length, list.count)).collect();
        assert_eq!(told, [("cars", 100, 16, 4), ("stats.scores", 200, 4, 5)]);
        assert!(lists[0].contains(163) && !lists[0].contains(164) && !lists[0].contains(99));
    }

    #[test]
    fn a_known_list_is_a_table_with_names()
    {
        let mut bytes: Vec<u8> = (0..100).map(|_| return 0).collect();
        for index in 0..4_u8
        {
            bytes.extend([index, 1, 0, 0, 7, 0]);
            bytes.extend(b"infernus");
            bytes.extend([9, index]);
        }
        let lists = known_lists(&places());
        let list = lists[0].records(&bytes);
        let columns: Vec<_> = list.columns.iter().map(|column| return (column.offset, column.length, list.name(column), column.is_same)).collect();
        // The shorter one of two names for the same bytes, and what stands between the named ones.
        assert_eq!(columns, [(0, 1, Some("flags"), false), (1, 3, None, true), (4, 2, Some("mod.0"), true), (6, 8, Some("name"), true), (14, 2, None, false)]);
        let named = |text: &str| return list.column(text).map(|column| return list.cell(&bytes, 2, column));
        assert_eq!((named("Mod.0"), named("+6"), named("+0"), named("engine"), named("+5")), (Some("7".to_string()), Some("infernus".to_string()), Some("2".to_string()), None, None));
    }

    #[test]
    fn places_at_uneven_distances_are_no_list()
    {
        let uneven = [("a[0]", 0), ("a[1]", 10), ("a[2]", 25), ("b[0]", 40), ("b[2]", 48), ("c[0]", 60)].map(|(name, at)| return place(name.to_string(), at, "i32"));
        let told: Vec<_> = known_lists(&uneven).into_iter().map(|list| return (list.name, list.from, list.count)).collect();
        assert_eq!(told, [("a".to_string(), 0, 2)]);
    }
}
