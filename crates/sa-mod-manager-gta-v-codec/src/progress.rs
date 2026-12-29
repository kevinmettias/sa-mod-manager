//! Reading the player's progress out of a decrypted save body.
//!
//! Every value is found by name through the container's schema, in three places:
//!
//! - the script save block, which holds the game's own 100% list with one done
//!   flag per entry, the bridge, wildlife and mosaic flag words, and the best
//!   result of everything that has a medal, and what each character carries;
//! - the 64-bit stats, which hold the stunt jump masks and the packed
//!   collectible flags;
//! - the integer stats, which hold the game's own counters and the values of
//!   each character that can be changed.
//!
//! [`writes_for`] goes the other way, for the items a caller marked.
//!
//! A record the save does not hold is `None`, never "not done".

mod activity_edits;
mod body_edit;
mod characters;
mod collection_edits;
mod decoded;
mod director;
mod edits;
mod explored;
mod feats;
mod homes;
mod items;
mod list_edit;
mod objectives;
mod pastimes;
mod player_place;
mod result_edits;
mod results;
mod table;
mod weapons;

pub use self::table::TABLE_MARKER;
pub(crate) use self::body_edit::Write;
pub(crate) use self::characters::Characters;
pub(crate) use self::decoded::DecodedSave;
pub(crate) use self::edits::writes_for;
pub(crate) use self::table::append_progress_table;

use self::explored::UncoveredSquares;
use self::director::Director;
use self::feats::Feats;
use self::homes::Homes;
use self::objectives::Objective;
use self::pastimes::Pastimes;
use self::player_place::Whereabouts;
use self::results::Results;
use self::weapons::Carried;
use crate::jooat::{member_hash, stat_hash};
use crate::pso::{
    Block, Container, KIND_FLOAT, KIND_INT, KIND_STRING, KIND_STRUCTURE, Member,
};
use crate::read_u32_be;

/// Structure hash of one integer stat: a name hash and a 32-bit value.
const INT_STAT: u32 = 0x8312_5968;
/// Structure hash of one 64-bit stat: a name hash, a high and a low word.
const WIDE_STAT: u32 = 0xb8db_3f29;
/// Structure hash of one float stat: a name hash and a float.
const FLOAT_STAT: u32 = 0x21d2_5675;
const INT_STAT_SIZE: usize = 8;
const FLOAT_STAT_SIZE: usize = 8;
const WIDE_STAT_SIZE: usize = 12;
const WORD_BITS: u32 = 32;
const WIDE_BITS: u32 = 64;

/// The script flag index the first packed stat word starts at.
const PACKED_BASE: u32 = 705;
/// The bytes one completion list entry takes in every known game version.
pub(crate) const ENTRY_SIZE: usize = 96;
pub(crate) const LABEL_SIZE: usize = 16;

/// One entry of the game's completion list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Completion
{
    pub(crate) label: String,
    pub(crate) done: bool,
    /// Offset of the entry's done flag in the decrypted body.
    pub(crate) done_at: usize,
}

/// The game's completion list as the save stores it.
pub(crate) struct CompletionList
{
    pub(crate) entries: Vec<Completion>,
    /// Offset of the first entry in the decrypted body, when every entry has
    /// the record layout the package data describes.
    pub(crate) regular_at: Option<usize>,
}

/// Everything the progress table is built from.
pub(crate) struct Progress
{
    pub(crate) percentage: Option<f32>,
    pub(crate) full_completion: Option<i32>,
    pub(crate) completion: Option<CompletionList>,
    pub(crate) bridges: Option<[u32; 3]>,
    pub(crate) wildlife: Option<u32>,
    pub(crate) mosaics: Option<[u32; 2]>,
    pub(crate) stunt_jumps_found: Option<u64>,
    pub(crate) stunt_jumps_completed: Option<u64>,
    /// `SP_PSTAT_BOOL0` to `SP_PSTAT_BOOL2`.
    pub(crate) packed: [Option<u64>; 3],
    pub(crate) counters: Vec<Option<i32>>,
    /// How long the story was played, in seconds.
    pub(crate) played: Option<i32>,
    pub(crate) results: Results,
    /// The values of [`Characters::values`].
    pub(crate) characters: Vec<Option<i32>>,
    pub(crate) whereabouts: Whereabouts,
    /// `None` for a save without the record of the weapons.
    pub(crate) carried: Option<Carried>,
    pub(crate) homes: Homes,
    pub(crate) uncovered: Option<UncoveredSquares>,
    pub(crate) feats: Feats,
    pub(crate) director: Director,
    /// How long it was played in first person, in seconds.
    pub(crate) first_person: Option<i32>,
    pub(crate) pastimes: Pastimes,
    /// Empty for a save without the statistics.
    pub(crate) objectives: Vec<Objective>,
}

impl Progress
{
    pub(crate) fn read(container: &Container<'_>) -> Self
    {
        let script = ScriptBlock::find(container);
        let list = script
            .as_ref()
            .and_then(|script| return script.structure("COMP_PERCENT_SAVED_ARRAY"));
        let wide = |name: &str| return wide_stat(container, name);
        let seconds = |name: &str| return i32::try_from(wide(name)?.checked_div(1000)?).ok();
        let word = |name: &str| return script.as_ref()?.int(name).map(i32::cast_unsigned);
        let results = script.as_ref().map(Results::read).unwrap_or_default();
        return Self {
            percentage: list
                .as_ref()
                .and_then(|list| return list.float("Game_Complete_Percentage")),
            full_completion: list
                .as_ref()
                .and_then(|list| return list.int("Has_100_Percent_Been_Reached")),
            completion: list.as_ref().and_then(read_completion_list),
            bridges: read_words([
                word("BRIDGES_FLOWN_UNDER_FLAGS"),
                word("BRIDGES_FLOWN_UNDER_FLAGS_2"),
                word("BRIDGES_FLOWN_UNDER_FLAGS_3"),
            ]),
            wildlife: word("WILDLIFE_PHOTOGRAPHY_FLAGS"),
            mosaics: script.as_ref().and_then(read_mosaics),
            stunt_jumps_found: wide("USJS_FOUND_MASK"),
            stunt_jumps_completed: wide("USJS_COMPLETED_MASK"),
            packed: [
                wide("SP_PSTAT_BOOL0"),
                wide("SP_PSTAT_BOOL1"),
                wide("SP_PSTAT_BOOL2"),
            ],
            counters: items::COUNTERS
                .iter()
                .map(|name| return int_stat(container, name))
                .collect(),
            played: seconds("PLAYING_TIME"),
            first_person: seconds("FIRST_PERSON_CAM_TIME"),
            director: script.as_ref().map(Director::read).unwrap_or_default(),
            objectives: objectives::read(container, &results),
            results,
            pastimes: script.as_ref().map(|script| return Pastimes::read(container, script)).unwrap_or_default(),
            characters: Characters::find(container).map_or_else(
                || return vec![None; characters::VALUE_COUNT],
                |characters| return characters.values(),
            ),
            whereabouts: Whereabouts::read(container, script.as_ref()),
            carried: script.as_ref().and_then(Carried::read),
            homes: homes::read(container, script.as_ref()),
            uncovered: UncoveredSquares::find(container),
            feats: script.as_ref().map(|script| return Feats::read(container, script)).unwrap_or_default(),
        };
    }

    /// The packed flag the game's scripts address by `index`.
    pub(crate) fn packed_flag(&self, index: u32) -> Option<bool>
    {
        let position = index.checked_sub(PACKED_BASE)?;
        let word = usize::try_from(position.checked_div(WIDE_BITS)?).ok()?;
        let value = (*self.packed.get(word)?)?;
        return wide_bit(value, position.checked_rem(WIDE_BITS)?);
    }

    /// One bit of the three bridge words.
    pub(crate) fn bridge_flag(&self, index: u32) -> Option<bool>
    {
        return word_bit(&self.bridges?, index);
    }

    /// One mosaic, stored 32 to a word.
    pub(crate) fn mosaic_flag(&self, index: u32) -> Option<bool>
    {
        return word_bit(&self.mosaics?, index);
    }
}

/// One structure instance inside the script save block.
struct Instance<'c, 'a>
{
    container: &'c Container<'a>,
    members: Vec<Member>,
    base: usize,
}

impl<'c, 'a> Instance<'c, 'a>
{
    fn new(container: &'c Container<'a>, type_hash: u32, base: usize) -> Option<Self>
    {
        return Some(Self {
            container,
            members: container.members(type_hash)?,
            base,
        });
    }

    fn member(&self, name: &str, kind: u8) -> Option<(Member, usize)>
    {
        let hash = member_hash(name);
        let member = self
            .members
            .iter()
            .copied()
            .find(|member| return member.name_hash == hash && member.kind == kind)?;
        return Some((member, self.base.checked_add(member.offset)?));
    }

    fn structure(&self, name: &str) -> Option<Self>
    {
        let (member, offset) = self.member(name, KIND_STRUCTURE)?;
        return Self::new(self.container, member.reference, offset);
    }

    fn int(&self, name: &str) -> Option<i32>
    {
        let (_, offset) = self.member(name, KIND_INT)?;
        return read_u32_be(self.container.body(), offset).map(u32::cast_signed);
    }

    fn float(&self, name: &str) -> Option<f32>
    {
        let (_, offset) = self.member(name, KIND_FLOAT)?;
        return read_u32_be(self.container.body(), offset).map(f32::from_bits);
    }
}

struct ScriptBlock;

impl ScriptBlock
{
    /// The script save block is the one whose structure holds the completion
    /// list; its own type hash is generated and carries no name.
    fn find<'c, 'a>(container: &'c Container<'a>) -> Option<Instance<'c, 'a>>
    {
        let wanted = member_hash("COMP_PERCENT_SAVED_ARRAY");
        for Block { type_hash, offset, .. } in container.blocks.iter().copied()
        {
            if container.member(type_hash, wanted).is_some()
            {
                return Instance::new(container, type_hash, offset);
            }
        }
        return None;
    }
}

fn read_completion_list(list: &Instance<'_, '_>) -> Option<CompletionList>
{
    let array = list.structure("struct_g_CompletionPercentage")?;
    let mut entries = Vec::with_capacity(array.members.len());
    let mut regular_at = array.members.first().and_then(|member| {
        return array.base.checked_add(member.offset);
    });
    let mut expected = regular_at;
    for member in &array.members
    {
        if member.kind != KIND_STRUCTURE
        {
            return None;
        }
        let base = array.base.checked_add(member.offset)?;
        let entry = Instance::new(array.container, member.reference, base)?;
        let (_, label_at) = entry.member("CompPercentage_Label", KIND_STRING)?;
        let (_, done_at) = entry.member("Marked_as_Completed", KIND_INT)?;
        if expected != Some(base) || !has_regular_layout(&entry)
        {
            regular_at = None;
        }
        expected = base.checked_add(ENTRY_SIZE);
        entries.push(Completion {
            label: read_label(array.container.body(), label_at)?,
            done: read_u32_be(array.container.body(), done_at)? == 1,
            done_at,
        });
    }
    return Some(CompletionList { entries, regular_at });
}

/// Whether an entry stores its members where the package data reads them.
fn has_regular_layout(entry: &Instance<'_, '_>) -> bool
{
    let layout = [
        ("CompPercentage_Label", KIND_STRING, 0usize),
        ("CompPercentage_Weighting", KIND_FLOAT, 32),
        ("Marked_as_Completed", KIND_INT, 40),
        ("CompPercentage_Grouping", KIND_INT, 48),
        ("Runtime_defined_location_X", KIND_FLOAT, 80),
        ("Runtime_defined_location_Y", KIND_FLOAT, 88),
    ];
    return layout.iter().all(|(name, kind, offset)| {
        return entry
            .member(name, *kind)
            .is_some_and(|(member, _)| return member.offset == *offset);
    });
}

fn read_label(body: &[u8], offset: usize) -> Option<String>
{
    let bytes = body.get(offset..offset.checked_add(LABEL_SIZE)?)?;
    let text = bytes.split(|byte| return *byte == 0).next()?;
    return Some(String::from_utf8_lossy(text).into_owned());
}

fn read_mosaics(script: &Instance<'_, '_>) -> Option<[u32; 2]>
{
    let flags = script.structure("PHOTOGRAPHY_MONKEY_FLAGS")?;
    return read_words([
        flags.int("PHOTOGRAPHY_MONKEY_FLAGS_1").map(i32::cast_unsigned),
        flags.int("PHOTOGRAPHY_MONKEY_FLAGS_2").map(i32::cast_unsigned),
    ]);
}

/// All words, or `None` when any is missing.
fn read_words<const COUNT: usize>(words: [Option<u32>; COUNT]) -> Option<[u32; COUNT]>
{
    let mut values = [0u32; COUNT];
    for (slot, word) in values.iter_mut().zip(words)
    {
        *slot = word?;
    }
    return Some(values);
}

fn stat_offset(container: &Container<'_>, type_hash: u32, size: usize, name: &str) -> Option<usize>
{
    let block = container.block(type_hash)?;
    let wanted = stat_hash(name);
    let end = block.offset.checked_add(block.length)?;
    let mut offset = block.offset;
    while offset.checked_add(size)? <= end
    {
        if read_u32_be(container.body(), offset)? == wanted
        {
            return offset.checked_add(4);
        }
        offset = offset.checked_add(size)?;
    }
    return None;
}

fn int_stat_offset(container: &Container<'_>, name: &str) -> Option<usize>
{
    return stat_offset(container, INT_STAT, INT_STAT_SIZE, name);
}

fn int_stat(container: &Container<'_>, name: &str) -> Option<i32>
{
    let offset = int_stat_offset(container, name)?;
    return read_u32_be(container.body(), offset).map(u32::cast_signed);
}

fn float_stat_offset(container: &Container<'_>, name: &str) -> Option<usize>
{
    return stat_offset(container, FLOAT_STAT, FLOAT_STAT_SIZE, name);
}

fn float_stat(container: &Container<'_>, name: &str) -> Option<f32>
{
    let offset = float_stat_offset(container, name)?;
    return read_u32_be(container.body(), offset).map(f32::from_bits);
}

fn wide_stat(container: &Container<'_>, name: &str) -> Option<u64>
{
    let offset = stat_offset(container, WIDE_STAT, WIDE_STAT_SIZE, name)?;
    let high = u64::from(read_u32_be(container.body(), offset)?);
    let low = u64::from(read_u32_be(container.body(), offset.checked_add(4)?)?);
    return Some(high.checked_shl(WORD_BITS)? | low);
}

pub(crate) fn wide_bit(value: u64, bit: u32) -> Option<bool>
{
    return Some(value.checked_shr(bit)? & 1 == 1);
}

pub(crate) fn word_bit(words: &[u32], index: u32) -> Option<bool>
{
    let word = usize::try_from(index.checked_div(WORD_BITS)?).ok()?;
    let value = words.get(word).copied()?;
    return Some(value.checked_shr(index.checked_rem(WORD_BITS)?)? & 1 == 1);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
