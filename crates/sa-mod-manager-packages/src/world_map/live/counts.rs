//! What the running game counts itself: the lists of a save, read where the game keeps them
//! while it runs. What was picked up after the last save is known that way before it is
//! written. The package says where each list stands and which field of a save each value of
//! an entry fills.

use crate::prelude::*;
use crate::save_layout::annotated::AnnotatedField;
use crate::save_layout::{AnnotatedLayout, put_number};
use super::{Path, ProgramMemory, follow, read};

/// A list that is longer than this was not found where it should be.
const LONGEST: u32 = 100_000;

/// So many things that the save has done and the game knows nothing of: it has not loaded
/// one yet.
const TELLING: usize = 3;

/// `[[live.list]]` of `world-map.toml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct ListSchema
{
    /// The array of the save layout that this list fills.
    fills: String,
    /// The way to the first entry.
    at: Vec<u64>,
    /// How many there are. A list that goes round needs no number.
    count: Option<CountSchema>,
    /// From one entry to the next.
    stride: Option<u64>,
    /// Where an entry keeps the pointer to the next one, in a list that goes round.
    next: Option<u64>,
    /// The field that says which entry of the save it is. Else they stand in the same order.
    key: Option<String>,
    /// The save has one bit for each entry, one after the other from the first byte of the
    /// array on, whatever its fields are called.
    #[serde(default)]
    packed: bool,
    value: Vec<EntryValueSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum CountSchema
{
    Fixed(u32),
    Kept(PlaceSchema),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceSchema
{
    at: Vec<u64>,
    #[serde(default, rename = "type")]
    kind: NumberKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum NumberKind
{
    U8,
    U16,
    #[default]
    U32,
}

/// One value of an entry.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryValueSchema
{
    /// The field of the entry in the save. Without one the entry is that number itself.
    field: Option<String>,
    /// The way to it: so many bytes into the entry, and for each further number the pointer
    /// that stands there, that many bytes on.
    at: Vec<u64>,
    #[serde(default, rename = "type")]
    kind: NumberKind,
    /// The lowest bit of it, and how many bits: one unless given.
    bit: Option<u32>,
    bits: Option<u32>,
    /// The field is 1 where this number stands there, and else 0.
    is: Option<u32>,
    /// Many such values, one after the other, are the bits of the field.
    each: Option<EachSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EachSchema
{
    stride: u64,
    count: CountSchema,
}

/// `[[live.number]]`: a field of the save that stands alone.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct NumberSchema
{
    fills: String,
    at: Vec<u64>,
    #[serde(default, rename = "type")]
    kind: NumberKind,
}

/// The way to a value of an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Way
{
    first: u64,
    then: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Count<Place>
{
    Fixed(u32),
    Kept(Place, NumberKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order
{
    Stride(u64),
    Next(u64),
}

/// What of a number is the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part
{
    All,
    Bits { from: u32, mask: u32 },
    Is(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct EntryValue
{
    field: Option<String>,
    at: Way,
    kind: NumberKind,
    part: Part,
    each: Option<(u64, Count<Way>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct List
{
    fills: String,
    at: Path,
    count: Option<Count<Path>>,
    order: Order,
    /// Which of the values it is.
    key: Option<usize>,
    values: Vec<EntryValue>,
    /// The entries that somebody wants to know, where these are not all.
    rows: Option<BTreeSet<u32>>,
    is_packed: bool,
}

/// Where one version of a program keeps what a save has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Counted
{
    lists: Vec<List>,
    numbers: Vec<(String, Path, NumberKind)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ReadList
{
    fills: String,
    key: Option<usize>,
    fields: Vec<Option<String>>,
    /// Each with its number in the list.
    entries: Vec<(u32, Vec<u32>)>,
    /// All of the list is there. Else the save keeps what it has of the others.
    is_whole: bool,
    is_packed: bool,
}

/// What the running game had of a save at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveCounts
{
    lists: Vec<ReadList>,
    numbers: Vec<(String, u32)>,
}

impl NumberKind
{
    fn read(self, memory: &dyn ProgramMemory, at: u64) -> Option<u32>
    {
        return match self
        {
            Self::U8 => read(memory, at).map(|[byte]| return u32::from(byte)),
            Self::U16 => read(memory, at).map(|bytes| return u32::from(u16::from_le_bytes(bytes))),
            Self::U32 => read(memory, at).map(u32::from_le_bytes),
        };
    }
}

impl Way
{
    fn parse(places: &[u64]) -> Result<Self, String>
    {
        let (first, then) = places.split_first().ok_or("an address is empty")?;
        return Ok(Self { first: *first, then: then.to_vec() });
    }

    fn find(&self, memory: &dyn ProgramMemory, entry: u64) -> Option<u64>
    {
        return follow(memory, entry.checked_add(self.first)?, &self.then);
    }
}

impl<Place> Count<Place>
{
    fn parse(schema: &CountSchema, place: impl Fn(&[u64]) -> Result<Place, String>) -> Result<Self, String>
    {
        return match schema
        {
            CountSchema::Fixed(count) => Ok(Self::Fixed(*count)),
            CountSchema::Kept(kept) => place(&kept.at).map(|place| return Self::Kept(place, kept.kind)),
        };
    }

    fn read(&self, memory: &dyn ProgramMemory, find: impl Fn(&Place) -> Option<u64>) -> Option<u32>
    {
        let count = match self
        {
            Self::Fixed(count) => *count,
            Self::Kept(place, kind) => kind.read(memory, find(place)?)?,
        };
        return (count <= LONGEST).then_some(count);
    }
}

impl Part
{
    fn parse(value: &EntryValueSchema) -> Result<Self, String>
    {
        return match (value.bit, value.bits, value.is)
        {
            (None, None, None) => Ok(Self::All),
            (None, None, Some(number)) => Ok(Self::Is(number)),
            (Some(from), bits, None) =>
            {
                let count = bits.unwrap_or(1);
                let is_inside = count > 0 && from.checked_add(count).is_some_and(|end| return end <= u32::BITS);
                let unused = u32::BITS.saturating_sub(count);
                let mask = u32::MAX.checked_shr(unused).filter(|_| return is_inside);
                return mask.map(|mask| return Self::Bits { from, mask }).ok_or_else(|| return "a number has 32 bits".to_string());
            }
            _ => Err("a value has either `bit` or `is`, and `bits` only beside `bit`".to_string()),
        };
    }

    fn of(self, number: u32) -> u32
    {
        return match self
        {
            Self::All => number,
            Self::Bits { from, mask } => number.checked_shr(from).unwrap_or_default() & mask,
            Self::Is(wanted) => u32::from(number == wanted),
        };
    }
}

impl EntryValue
{
    fn parse(schema: &EntryValueSchema) -> Result<Self, String>
    {
        let each = schema.each.as_ref().map(|each| {
            return Count::parse(&each.count, Way::parse).map(|count| return (each.stride, count));
        });
        return Ok(Self {
            field: schema.field.clone(),
            at: Way::parse(&schema.at)?,
            kind: schema.kind,
            part: Part::parse(schema)?,
            each: each.transpose()?,
        });
    }

    fn read(&self, memory: &dyn ProgramMemory, entry: u64) -> Option<u32>
    {
        let at = self.at.find(memory, entry)?;
        let Some((stride, count)) = &self.each else
        {
            return Some(self.part.of(self.kind.read(memory, at)?));
        };
        let count = count.read(memory, |way| return way.find(memory, entry))?;
        let mut bits = 0;
        for index in 0..count.min(u32::BITS)
        {
            let at = at.checked_add(stride.checked_mul(u64::from(index))?)?;
            if self.part.of(self.kind.read(memory, at)?) != 0
            {
                bits |= 1_u32.checked_shl(index)?;
            }
        }
        return Some(bits);
    }
}

impl List
{
    fn parse(schema: &ListSchema, base: u64) -> Result<Self, String>
    {
        let refused = |why: String| return format!("the list `{}`: {why}", schema.fills);
        let order = match (schema.stride, schema.next)
        {
            (Some(stride), None) => Order::Stride(stride),
            (None, Some(next)) => Order::Next(next),
            _ => return Err(refused("it has either a `stride` or a `next`".to_string())),
        };
        let count = schema.count.as_ref().map(|count| return Count::parse(count, |at| return Path::parse(at, base))).transpose().map_err(refused)?;
        if count.is_none() && matches!(order, Order::Stride(_))
        {
            return Err(refused("nothing says how long it is".to_string()));
        }
        if schema.packed && (schema.key.is_some() || !matches!(schema.value.as_slice(), [value] if value.field.is_none()))
        {
            return Err(refused("one that is packed has one value for each entry, and no field and no key".to_string()));
        }
        let place = |key: &String| {
            let place = schema.value.iter().position(|value| return value.field.as_ref() == Some(key));
            return place.ok_or_else(|| return refused(format!("its key `{key}` is none of its values")));
        };
        return Ok(Self {
            fills: schema.fills.clone(),
            at: Path::parse(&schema.at, base).map_err(refused)?,
            count,
            order,
            key: schema.key.as_ref().map(place).transpose()?,
            values: schema.value.iter().map(EntryValue::parse).collect::<Result<_, _>>().map_err(refused)?,
            rows: None,
            is_packed: schema.packed,
        });
    }

    /// Read of a list that stands in the order of the save only what has one of these names,
    /// such as `script.global[448]` or a field of `pickup[12]`. The name of the list itself
    /// stands for all of it. Says whether that is any.
    fn read_only(&mut self, names: &BTreeSet<&str>) -> bool
    {
        if self.key.is_some() || names.contains(self.fills.as_str())
        {
            return true;
        }
        let start = format!("{}[", self.fills);
        let mut named = names.range(start.as_str()..).take_while(|name| return name.starts_with(&start));
        if self.is_packed
        {
            return named.next().is_some();
        }
        let rows: BTreeSet<u32> = named.filter_map(|name| return name.get(start.len()..)?.split_once(']')?.0.parse().ok()).collect();
        let is_any = !rows.is_empty();
        self.rows = Some(rows);
        return is_any;
    }

    /// Where each entry stands, with its number.
    fn entries(&self, memory: &dyn ProgramMemory) -> Option<Vec<(u32, u64)>>
    {
        let first = self.at.find(memory)?;
        let count = match &self.count
        {
            Some(count) => count.read(memory, |path| return path.find(memory))?,
            None => LONGEST,
        };
        return match self.order
        {
            Order::Stride(stride) =>
            {
                let place = |index: u32| return Some((index, first.checked_add(stride.checked_mul(u64::from(index))?)?));
                let is_wanted = |index: &u32| return self.rows.as_ref().is_none_or(|rows| return rows.contains(index));
                (0..count).filter(is_wanted).map(place).collect()
            }
            Order::Next(next) =>
            {
                let (mut entries, mut last) = (vec![(0, first)], first);
                for index in 1..count
                {
                    let following = u64::from(NumberKind::U32.read(memory, last.checked_add(next)?)?);
                    if following == first || following == 0
                    {
                        break;
                    }
                    entries.push((index, following));
                    last = following;
                }
                Some(entries)
            }
        };
    }

    fn read(&self, memory: &dyn ProgramMemory) -> Option<ReadList>
    {
        let of_entry = |(row, entry): (u32, u64)| -> Option<(u32, Vec<u32>)> {
            let numbers: Option<Vec<u32>> = self.values.iter().map(|value| return value.read(memory, entry)).collect();
            return Some((row, numbers?));
        };
        return Some(ReadList {
            fills: self.fills.clone(),
            key: self.key,
            fields: self.values.iter().map(|value| return value.field.clone()).collect(),
            entries: self.entries(memory)?.into_iter().map(of_entry).collect::<Option<_>>()?,
            is_whole: self.rows.is_none(),
            is_packed: self.is_packed,
        });
    }
}

impl Counted
{
    pub(super) fn parse(lists: &[ListSchema], numbers: &[NumberSchema], base: u64) -> Result<Self, String>
    {
        let number = |number: &NumberSchema| {
            return Path::parse(&number.at, base).map(|at| return (number.fills.clone(), at, number.kind));
        };
        return Ok(Self {
            lists: lists.iter().map(|list| return List::parse(list, base)).collect::<Result<_, _>>()?,
            numbers: numbers.iter().map(number).collect::<Result<_, _>>()?,
        });
    }

    /// Read only what has one of these names, and all of a list whose entries have names of
    /// their own.
    pub(super) fn read_only(&mut self, names: &BTreeSet<&str>)
    {
        self.lists.retain_mut(|list| return list.read_only(names));
        self.numbers.retain(|(fills, ..)| return names.contains(fills.as_str()));
    }

    /// All of it, or nothing where a part cannot be read.
    pub(super) fn read(&self, memory: &dyn ProgramMemory) -> Option<LiveCounts>
    {
        if self.lists.is_empty() && self.numbers.is_empty()
        {
            return None;
        }
        let of_number = |(fills, at, kind): &(String, Path, NumberKind)| {
            return Some((fills.clone(), kind.read(memory, at.find(memory)?)?));
        };
        return Some(LiveCounts {
            lists: self.lists.iter().map(|list| return list.read(memory)).collect::<Option<_>>()?,
            numbers: self.numbers.iter().map(of_number).collect::<Option<_>>()?,
        });
    }
}

/// A field of the save by its place among them, and what the running game has there.
type Change = (usize, u32);

impl ReadList
{
    /// The fields that are one bit of the array, by the number of that bit.
    fn packed_bits(&self, save: &AnnotatedLayout) -> BTreeMap<u32, usize>
    {
        let start = format!("{}[", self.fills);
        let first = save.arrays.iter().find(|array| return array.path == self.fills).map(|array| return array.offset);
        let own = save.fields.iter().enumerate().filter(|(_, field)| return field.path.starts_with(&start));
        let number = |field: &AnnotatedField| {
            let bit = field.bits.filter(|bits| return bits.count == 1)?;
            let byte = u32::try_from(field.offset.checked_sub(first?)?).ok()?;
            return byte.checked_mul(u8::BITS)?.checked_add(bit.from);
        };
        return own.filter_map(|(place, field)| return Some((number(field)?, place))).collect();
    }

    /// What the list says of each field that it fills. Nothing where the save has things
    /// done and the game none at all.
    fn changes(&self, save: &AnnotatedLayout, places: &BTreeMap<&str, usize>) -> Option<Vec<Change>>
    {
        let size = save.arrays.iter().find(|array| return array.path == self.fills).map_or(0, |array| return array.count);
        let place = |row: usize, field: &Option<String>| {
            let path = field.as_ref().map_or_else(|| return format!("{}[{row}]", self.fills), |field| return format!("{}[{row}].{field}", self.fills));
            return places.get(path.as_str()).copied();
        };
        let saved = |place: usize| {
            let value = &save.fields.get(place)?.value;
            return value.as_u64().or_else(|| return value.as_bool().map(u64::from));
        };
        let mut changes = Vec::new();
        let mut rows: BTreeMap<usize, &[u32]> = BTreeMap::new();
        if self.is_packed
        {
            let bits = self.packed_bits(save);
            changes.extend(self.entries.iter().filter_map(|(row, entry)| return Some((*bits.get(row)?, *entry.first()?))));
        }
        else if let Some((key, field)) = self.key.and_then(|key| return Some((key, self.fields.get(key)?)))
        {
            let known: BTreeMap<u64, usize> = (0..size).filter_map(|row| return Some((saved(place(row, field)?)?, row))).collect();
            let row_of = |entry: &'_ Vec<u32>| return known.get(&u64::from(*entry.get(key)?)).copied();
            rows.extend(self.entries.iter().filter_map(|(_, entry)| return Some((row_of(entry)?, entry.as_slice()))));
        }
        else
        {
            // What the save has beyond the end of the list is gone.
            rows.extend((0..size).filter(|_| return self.is_whole).map(|row| return (row, &[][..])));
            let numbered = self.entries.iter().filter_map(|(row, entry)| return Some((usize::try_from(*row).ok()?, entry.as_slice())));
            rows.extend(numbered.filter(|(row, _)| return *row < size));
        }
        for (row, entry) in rows
        {
            for (index, field) in self.fields.iter().enumerate().filter(|(index, _)| return Some(*index) != self.key)
            {
                changes.extend(place(row, field).map(|place| return (place, entry.get(index).copied().unwrap_or_default())));
            }
        }
        let is_nothing_done = changes.iter().all(|(_, number)| return *number == 0);
        let done_in_save = changes.iter().filter(|(place, _)| return saved(*place).is_some_and(|number| return number != 0)).count();
        return (!is_nothing_done || done_in_save < TELLING).then_some(changes);
    }
}

impl LiveCounts
{
    /// Put it into a save that was read, which is as the game stands now after that. Says
    /// whether that is another state. A game that has not loaded anything yet changes nothing.
    pub(crate) fn put_into(&self, save: &mut AnnotatedLayout) -> bool
    {
        let places: BTreeMap<&str, usize> = save.fields.iter().enumerate().map(|(place, field)| return (field.path.as_str(), place)).collect();
        let Some(lists) = self.lists.iter().map(|list| return list.changes(save, &places)).collect::<Option<Vec<_>>>() else
        {
            return false;
        };
        let numbers = self.numbers.iter().filter_map(|(fills, number)| return Some((*places.get(fills.as_str())?, *number)));
        let changes: Vec<Change> = lists.into_iter().flatten().chain(numbers).collect();
        let (mut is_another, endian) = (false, save.endian);
        for (place, number) in changes
        {
            if let Some(field) = save.fields.get_mut(place)
            {
                is_another |= put_number(field, number, endian);
            }
        }
        return is_another;
    }
}

#[cfg(test)]
mod tests;
