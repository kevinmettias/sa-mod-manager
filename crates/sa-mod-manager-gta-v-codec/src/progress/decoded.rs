//! A decoded save together with its progress table, and what a caller changed
//! in that table before the save is written again.
//!
//! The offsets of the table are written out in [`Section::layout`]: they are
//! the contract with `packages/gta-v/save-layout.toml`, and the tests hold them
//! against the table that is built.

use super::items;
use super::table::{
    AMMUNITION_AT, CHARACTERS_AT, CHECKSUMS_AT, CLOCK_AT, COUNTERS_END, ENCRYPTED_AT, MEDALS, NUMBERS_AT,
    OTHER_ACTIVITIES_AT, PARACHUTE_JUMPS_AT, PLACES, RECORD_SIZE, SIZE_AT, STATUS_READ, TABLE_MARKER, WEAPONS_AT, WORD,
};
use super::weapons::{AMMUNITION_ITEMS, WEAPON_ITEMS};
use super::characters::VALUE_COUNT;
use crate::read_u32_be;

/// The done flag of a completion record, and the best result of a result
/// record, from the start of the record.
const DONE_AT: usize = 16;
const RESULT_AT: usize = 20;

/// A decrypted save with its table, as `append_progress_table` made it and a
/// caller may have changed it since.
pub(crate) struct DecodedSave<'a>
{
    /// The header and the body, without the table.
    pub(crate) save: &'a [u8],
    /// The table, from the end of its marker.
    table: &'a [u8],
}

/// The parts of the table whose items can be changed, in the order the changes
/// are carried out: a race has to be done before its best place can change, and
/// a weapon has to be there before its ammunition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Section
{
    LetterScraps,
    SpaceshipParts,
    EpsilonTracts,
    NuclearWaste,
    SubmarinePieces,
    StuntJumps,
    Bridges,
    KnifeFlights,
    WildlifePhotos,
    MonkeyMosaics,
    Peyotes,
    MurderMystery,
    SaleSigns,
    Hobbies,
    ParachuteJumps,
    RandomEvents,
    Miscellaneous,
    Friends,
    OptionalActivities,
    OtherActivities,
    MissionResults,
    StrangerResults,
    Medals,
    Places,
    Clock,
    Weapons,
    Ammunition,
}

/// Where the items of a section are, counted from the end of the marker.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layout
{
    pub(crate) at: usize,
    pub(crate) items: usize,
    stride: usize,
    /// The changeable value, from the start of the item.
    value_at: usize,
    /// One byte or one 32-bit word.
    pub(super) width: usize,
}

/// One item a caller changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Change
{
    pub(crate) section: Section,
    pub(crate) item: usize,
    pub(crate) from: i32,
    pub(crate) to: i32,
}

impl Section
{
    pub(crate) const ALL: [Self; 27] = [
        Self::LetterScraps,
        Self::SpaceshipParts,
        Self::EpsilonTracts,
        Self::NuclearWaste,
        Self::SubmarinePieces,
        Self::StuntJumps,
        Self::Bridges,
        Self::KnifeFlights,
        Self::WildlifePhotos,
        Self::MonkeyMosaics,
        Self::Peyotes,
        Self::MurderMystery,
        Self::SaleSigns,
        Self::Hobbies,
        Self::ParachuteJumps,
        Self::RandomEvents,
        Self::Miscellaneous,
        Self::Friends,
        Self::OptionalActivities,
        Self::OtherActivities,
        Self::MissionResults,
        Self::StrangerResults,
        Self::Medals,
        Self::Places,
        Self::Clock,
        Self::Weapons,
        Self::Ammunition,
    ];

    pub(crate) fn layout(self) -> Layout
    {
        return match self
        {
            Self::Hobbies => completions(0x778, items::HOBBIES.len()),
            Self::ParachuteJumps => flags(PARACHUTE_JUMPS_AT, 13),
            Self::RandomEvents => completions(0xd48, items::RANDOM_EVENTS.len()),
            Self::Miscellaneous => completions(0x12e8, items::MISCELLANEOUS.len()),
            Self::Friends => completions(0x1408, items::FRIENDS.len()),
            Self::OptionalActivities => completions(0x1780, items::OPTIONAL_ACTIVITIES.len()),
            Self::OtherActivities => completions(OTHER_ACTIVITIES_AT, items::OTHER_ACTIVITIES.len()),
            Self::LetterScraps => flags(0x18b8, 50),
            Self::SpaceshipParts => flags(0x18ea, 50),
            Self::EpsilonTracts => flags(0x191c, 10),
            Self::NuclearWaste => flags(0x1926, 30),
            Self::SubmarinePieces => flags(0x1944, 30),
            Self::StuntJumps => flags(0x1994, 50),
            Self::Bridges => flags(0x19c6, items::BRIDGE_BITS.len()),
            Self::KnifeFlights => flags(0x19fb, items::KNIFE_FLIGHT_BITS.len()),
            Self::WildlifePhotos => flags(0x1a0a, items::WILDLIFE_BITS.len()),
            Self::MonkeyMosaics => flags(0x1a1e, 50),
            Self::Peyotes => flags(0x2c48, 27),
            Self::MurderMystery => flags(0x2c63, 7),
            Self::SaleSigns => flags(0x2c6a, 15),
            Self::MissionResults => results(0x1a50, items::MISSION_RESULTS.len()),
            Self::StrangerResults => results(0x21d0, items::STRANGER_RESULTS.len()),
            Self::Medals => results(0x27b8, MEDALS),
            Self::Places => results(0x2b60, PLACES),
            Self::Clock => numbers(CLOCK_AT, 2),
            Self::Weapons => numbers(WEAPONS_AT, WEAPON_ITEMS),
            Self::Ammunition => numbers(AMMUNITION_AT, AMMUNITION_ITEMS),
        };
    }

    /// Whether the game keeps values of this section in step with another one,
    /// so that they move although the caller did not touch them: entries that
    /// follow a collection, the result of a rampage, the place in a race, the
    /// ammunition that comes or goes with a weapon, and the parachute jumps, which
    /// can be changed one by one or as an entry of the hobbies.
    fn follows_others(self) -> bool
    {
        return matches!(
            self,
            Self::Hobbies
                | Self::ParachuteJumps
                | Self::Miscellaneous
                | Self::StrangerResults
                | Self::Places
                | Self::Ammunition
        );
    }
}

fn completions(at: usize, items: usize) -> Layout
{
    return Layout { at, items, stride: RECORD_SIZE, value_at: DONE_AT, width: WORD };
}

fn results(at: usize, items: usize) -> Layout
{
    return Layout { at, items, stride: RECORD_SIZE, value_at: RESULT_AT, width: WORD };
}

fn numbers(at: usize, items: usize) -> Layout
{
    return Layout { at, items, stride: WORD, value_at: 0, width: WORD };
}

fn flags(at: usize, items: usize) -> Layout
{
    return Layout { at, items, stride: 1, value_at: 0, width: 1 };
}

impl Layout
{
    /// Where the value of an item is.
    pub(super) fn value_of(&self, item: usize) -> Option<usize>
    {
        return self.at.checked_add(item.checked_mul(self.stride)?)?.checked_add(self.value_at);
    }

    fn end(&self) -> usize
    {
        return self.at.saturating_add(self.items.saturating_mul(self.stride));
    }

    fn holds(&self, at: usize) -> bool
    {
        return (self.at..self.end()).contains(&at);
    }
}

/// The stunt jumps that were found: a jump that is completed is found as well.
const JUMPS_FOUND: Layout = Layout { at: 0x1962, items: 50, stride: 1, value_at: 0, width: 1 };

impl<'a> DecodedSave<'a>
{
    /// Split the bytes at the table: the last marker whose table ends where
    /// the bytes end.
    pub(crate) fn split(decoded: &'a [u8]) -> Option<Self>
    {
        let marker_at = decoded
            .windows(TABLE_MARKER.len())
            .rposition(|window| return window == TABLE_MARKER.as_slice())?;
        let (save, marked) = decoded.split_at_checked(marker_at)?;
        let table = marked.get(TABLE_MARKER.len()..)?;
        let size = usize::try_from(read_u32_be(table, SIZE_AT)?).ok()?;
        return (size == marked.len()).then_some(Self { save, table });
    }

    pub(crate) fn is_readable(&self) -> bool
    {
        return read_u32_be(self.table, 0) == Some(STATUS_READ);
    }

    /// Whether the checksum was right when the save was decoded.
    pub(crate) fn was_undamaged(&self) -> bool
    {
        let computed_at = CHECKSUMS_AT.saturating_add(WORD);
        return read_u32_be(self.table, CHECKSUMS_AT) == read_u32_be(self.table, computed_at);
    }

    pub(crate) fn was_encrypted(&self) -> bool
    {
        return read_u32_be(self.table, ENCRYPTED_AT) == Some(1);
    }

    /// The game's own completion percentage.
    pub(crate) fn percentage(&self) -> Option<f32>
    {
        return read_u32_be(self.table, NUMBERS_AT).map(f32::from_bits);
    }

    /// The values of the three characters, as the table holds them now.
    pub(crate) fn characters(&self) -> Vec<i32>
    {
        return (0..VALUE_COUNT)
            .map_while(|index| {
                let at = CHARACTERS_AT.checked_add(index.checked_mul(WORD)?)?;
                return read_u32_be(self.table, at).map(u32::cast_signed);
            })
            .collect();
    }

    fn value(&self, section: Section, item: usize) -> Option<i32>
    {
        let layout = section.layout();
        let at = layout.value_of(item)?;
        if layout.width == 1
        {
            return self.table.get(at).map(|value| return i32::from(*value));
        }
        return read_u32_be(self.table, at).map(u32::cast_signed);
    }

    /// The items that differ from the ones in `before`.
    pub(crate) fn changes_from(&self, before: &Self) -> Vec<Change>
    {
        let mut changes = Vec::new();
        for section in Section::ALL
        {
            for item in 0..section.layout().items
            {
                let (Some(from), Some(to)) = (before.value(section, item), self.value(section, item))
                else
                {
                    continue;
                };
                if from != to
                {
                    changes.push(Change { section, item, from, to });
                }
            }
        }
        return changes;
    }

    /// Whether this save, written from `wanted`, holds what was asked for: each
    /// changed value came back, and nothing else moved but the figures the game
    /// works out from the changed ones.
    pub(crate) fn has_changes_of(&self, wanted: &Self, before: &Self) -> bool
    {
        if self.table.len() != wanted.table.len() || self.table.len() != before.table.len()
        {
            return false;
        }
        return (0..self.table.len()).step_by(WORD).all(|at| {
            let end = at.saturating_add(WORD).min(self.table.len());
            let word = |save: &Self| return save.table.get(at..end).map(<[u8]>::to_vec);
            let (written, asked, held) = (word(self), word(wanted), word(before));
            if written == asked || (CHECKSUMS_AT..NUMBERS_AT).contains(&at)
            {
                return true;
            }
            if (NUMBERS_AT..COUNTERS_END).contains(&at)
            {
                // A figure moves with what it counts, and not on its own.
                return written != held;
            }
            let follows = Section::ALL
                .iter()
                .any(|section| return section.follows_others() && section.layout().holds(at));
            if follows
            {
                return asked == held;
            }
            return (at..end).all(|at| {
                let byte = |save: &Self| return save.table.get(at).copied();
                return byte(self) == byte(wanted)
                    || (JUMPS_FOUND.holds(at) && byte(wanted) == byte(before));
            });
        });
    }
}
