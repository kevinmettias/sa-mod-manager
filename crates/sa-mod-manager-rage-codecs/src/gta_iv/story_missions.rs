//! Where the story missions start.
//!
//! Most start at the contact that gives them. The others start by themselves,
//! by phone or from another script; for those the place is the first one the
//! mission's own script marks on the map, which is where it sends the player.

use crate::{CodecError, FileSource};

use super::item_places::{ItemPlaces, named};
use super::script_places::Point;
use super::scripts::Scripts;
use super::world_tables::WorldTables;

/// Missions that start at a contact although the table of missions does not
/// say so, with that contact.
///
/// - 41, 49 and 70 count as the second parts of what 40, 48 and 69 begin, each
///   at its contact.
/// - 60, 84 and 87 are started by the story's script, at the house of the family
///   or the boss that gives the missions around them.
/// - 91 is either ending's last mission; which one, the player decides at the
///   contact of the scene before it.
/// - Tony gives his missions at the clubs. His launcher script waits at
///   contact 1 or 2 when the story has set a flag for that, else at 3.
const BASE_CONTACTS: &[(i32, i32)] =
    &[(41, 13), (49, 19), (60, 23), (70, 26), (84, 35), (87, 35), (91, 36)];
const TONY_CONTACTS: &[(i32, i32)] =
    &[(122, 2), (123, 1), (124, 3), (125, 2), (127, 1), (128, 1)];
/// `Blog This!` counts as its second part but starts with the first.
const BLOG_FIRST_PART: i32 = 124;
const BLOG_SECOND_PART: i32 = 126;

/// Tells where missions start.
struct Starts<'a, 'b, S>
{
    scripts: &'a Scripts<'b, S>,
    tables: WorldTables,
    contacts: &'static [(i32, i32)],
}

impl<S: FileSource> Starts<'_, '_, S>
{
    fn numbers(&self) -> Vec<i32>
    {
        let mut numbers: Vec<i32> =
            self.tables.missions.iter().map(|mission| return mission.number).collect();
        numbers.sort_unstable();
        numbers.dedup();
        return numbers.into_iter().filter(|number| return *number > 0).collect();
    }

    fn of(&self, number: i32) -> Option<Point>
    {
        let listed =
            self.contacts.iter().find(|(known, _)| return *known == number).map(|(_, id)| return *id);
        let rows = || {
            return self.tables.missions.iter().filter(|mission| return mission.number == number);
        };
        let contact = listed.or_else(|| return rows().find_map(|mission| return mission.contact));
        return contact
            .and_then(|contact| return self.tables.contacts.get(&contact).copied())
            .or_else(|| {
                return rows().find_map(|mission| {
                    return self.scripts.first_blip(&format!("{}.sco", mission.script));
                });
            });
    }

}

pub fn story_missions<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let tables = WorldTables::read(scripts)?;
    let starts = Starts { scripts, tables, contacts: BASE_CONTACTS };
    let places = starts.numbers().into_iter().map(|number| return (format!("mission-{number}"), starts.of(number)));
    return named("story missions", places.collect::<Vec<_>>());
}

pub fn lost_and_damned_missions<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    let starts = Starts { scripts, tables: WorldTables::read(scripts)?, contacts: &[] };
    let places = starts
        .numbers()
        .into_iter()
        .map(|number| return (format!("tlad-mission-{number}"), starts.of(number)));
    return named("story missions", places.collect::<Vec<_>>());
}

pub fn gay_tony_missions<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    let starts = Starts { scripts, tables: WorldTables::read(scripts)?, contacts: TONY_CONTACTS };
    let places = starts.numbers().into_iter().map(|number| {
        let started = if number == BLOG_SECOND_PART { BLOG_FIRST_PART } else { number };
        return (format!("tbogt-mission-{number}"), starts.of(started));
    });
    return named("story missions", places.collect::<Vec<_>>());
}

/// The scores have an item for each part of a mission. The second part of
/// `Blog This!` starts with a phone call, wherever the player is.
pub fn gay_tony_scores<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    let starts = Starts { scripts, tables: WorldTables::read(scripts)?, contacts: TONY_CONTACTS };
    let places = starts
        .numbers()
        .into_iter()
        .filter(|number| return *number != BLOG_SECOND_PART)
        .map(|number| return (format!("tbogt-score-{number}"), starts.of(number)));
    return named("mission scores", places.collect::<Vec<_>>());
}
