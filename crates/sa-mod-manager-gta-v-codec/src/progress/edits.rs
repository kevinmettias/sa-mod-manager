//! Carrying out what a caller changed in the table: each item in the body it
//! came from, with everything else the game's scripts keep about it.
//!
//! Which script keeps what is listed in `docs/formats/gta-v-save.md`. A change
//! that would leave the save saying two things, or that would take back a
//! reward the game already gave, is refused in words for the player.

use super::body_edit::{BodyEdit, Outcome, Write};
use super::decoded::{Change, Section};
use super::items;
use super::list_edit::ListEdit;
use super::player_place::{CLOCK, clock_offset};
use crate::pso::Container;

/// The body and the completion list of one save while they are being changed.
pub(super) struct SaveEdit<'c, 'a>
{
    pub(super) body: BodyEdit<'c, 'a>,
    pub(super) list: ListEdit,
}

/// The words that make the save hold `changes`.
pub(crate) fn writes_for(container: &Container<'_>, changes: &[Change]) -> Outcome<Vec<Write>>
{
    if changes.is_empty()
    {
        return Ok(Vec::new());
    }
    let missing = || return "this save does not hold what the game's scripts keep".to_owned();
    let mut edit = SaveEdit {
        body: BodyEdit::new(container).ok_or_else(missing)?,
        list: ListEdit::read(container).ok_or_else(missing)?,
    };
    for section in Section::ALL
    {
        let of_section: Vec<Change> =
            changes.iter().copied().filter(|change| return change.section == section).collect();
        if !of_section.is_empty()
        {
            edit.apply(section, &of_section)?;
        }
    }
    edit.list.settle(&mut edit.body)?;
    return Ok(edit.body.into_writes());
}

impl SaveEdit<'_, '_>
{
    fn apply(&mut self, section: Section, changes: &[Change]) -> Outcome
    {
        return match section
        {
            Section::LetterScraps => self.hidden_packages(items::LETTER_SCRAPS, changes),
            Section::SpaceshipParts => self.hidden_packages(items::SPACESHIP_PARTS, changes),
            Section::EpsilonTracts => self.hidden_packages(items::EPSILON_TRACTS, changes),
            Section::NuclearWaste => self.hidden_packages(items::NUCLEAR_WASTE, changes),
            Section::SubmarinePieces => self.hidden_packages(items::SUBMARINE_PIECES, changes),
            Section::StuntJumps => self.stunt_jumps(changes),
            Section::Bridges => self.bridges(changes),
            Section::KnifeFlights => self.knife_flights(changes),
            Section::WildlifePhotos => self.wildlife_photos(changes),
            Section::MonkeyMosaics => self.monkey_mosaics(changes),
            Section::Peyotes => self.peyotes(changes),
            Section::MurderMystery => self.murder_mystery(changes),
            Section::SaleSigns => self.sale_signs(changes),
            Section::Hobbies => self.activities(&items::HOBBIES, changes),
            Section::ParachuteJumps => self.single_parachute_jumps(changes),
            Section::RandomEvents => self.random_events(changes),
            Section::Miscellaneous => self.activities(&items::MISCELLANEOUS, changes),
            Section::Friends => self.activities(&items::FRIENDS, changes),
            Section::OptionalActivities => self.activities(&items::OPTIONAL_ACTIVITIES, changes),
            Section::OtherActivities => self.activities(&items::OTHER_ACTIVITIES, changes),
            Section::MissionResults => self.mission_results(changes),
            Section::StrangerResults => self.stranger_results(changes),
            Section::Medals => self.medals(changes),
            Section::Places => self.places(changes),
            Section::Clock => self.clock(changes),
            Section::Weapons => self.weapons(changes),
            Section::Ammunition => self.ammunition(changes),
        };
    }

    fn clock(&mut self, changes: &[Change]) -> Outcome
    {
        for change in changes
        {
            let missing = || return "this save does not record the time of day".to_owned();
            let (name, highest) = CLOCK.get(change.item).copied().ok_or_else(missing)?;
            if !(0..=highest).contains(&change.to)
            {
                return Err(format!("{} is not between 0 and {highest}", change.to));
            }
            let at = clock_offset(self.body.container, name).ok_or_else(missing)?;
            self.body.write(at, change.to.cast_unsigned());
        }
        return Ok(());
    }
}

impl Change
{
    /// Whether the caller marked the item done.
    pub(super) fn is_done(self) -> Outcome<bool>
    {
        return match self.to
        {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(format!("an item is 1 when it is done and 0 when it is not, never {other}")),
        };
    }

    /// The item's number, as the scripts count.
    pub(super) fn number(self) -> Outcome<u32>
    {
        return u32::try_from(self.item).map_err(|_| return "the item number is too large".to_owned());
    }
}

/// Whether any item is taken back.
pub(super) fn takes_back(changes: &[Change]) -> bool
{
    return changes.iter().any(|change| return change.to == 0);
}
