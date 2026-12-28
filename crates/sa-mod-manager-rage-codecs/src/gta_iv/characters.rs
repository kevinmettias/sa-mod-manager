//! Where the random characters are met, and where Niko's girlfriends live.

use crate::{CodecError, FileSource};

use super::item_places::{Choice, ItemPlaces, chosen};
use super::script_places::{Point, first_character, record_points_by_case};
use super::scripts::Scripts;
use super::world_tables::WorldTables;

/// A character by the name in the item's id, and the script of each meeting. The
/// save keeps the number of the next one, and 99 after the last.
type Character = (&'static str, &'static [&'static str]);

const CHARACTERS: [Character; 14] = [
    ("badman", &["badman_1.sco"]),
    ("brian", &["brian_1.sco", "brian_2.sco", "brian_3.sco"]),
    ("cherise", &["cherise.sco"]),
    ("eddie", &["eddie1.sco", "eddie2.sco"]),
    ("gracie", &["gracie.sco"]),
    ("hossan", &["hossan_1.sco"]),
    ("ilyena", &["ilyena.sco"]),
    ("ivan", &["ivan_1.sco"]),
    ("jeff", &["jeff_1.sco", "jeff_2.sco", "jeff_3.sco"]),
    ("marnie", &["marnie1.sco", "marnie2.sco"]),
    ("clarence", &["clarence.sco"]),
    ("mel", &["mel.sco"]),
    ("pathos", &["pathos1.sco", "pathos2.sco"]),
    ("sara", &["sara_1.sco", "sara2.sco"]),
];

const LOST_AND_DAMNED_CHARACTERS: [Character; 2] = [("dave", &["dave"]), ("malc", &["malc1", "malc2"])];

const GAY_TONY_CHARACTERS: [Character; 3] = [
    ("arnaud", &["arnaud1", "arnaud2"]),
    ("daisie", &["daisy1"]),
    ("margot", &["margot1", "margot2"]),
];

/// Where the car stands in front of each girlfriend's home, a few steps from where she
/// is picked up. The scripts of all five have the same list of these places, by the
/// number that `main.sco` has for each.
pub fn girlfriends<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    const SCRIPT: &str = "dating_michelle.sco";
    const GIRLFRIENDS: usize = 5;
    let homes = record_points_by_case(&scripts.script(SCRIPT)?, GIRLFRIENDS)
        .ok_or_else(|| return CodecError::new(format!("`{SCRIPT}` does not describe {GIRLFRIENDS} places")))?;
    return Ok(ItemPlaces::Listed(homes));
}

/// The place of every meeting, by the number the save has for it.
fn meetings(
    prefix: &str,
    characters: &[Character],
    place_of: impl Fn(&str) -> Option<Point>,
) -> Result<ItemPlaces, CodecError>
{
    let mut choices = Vec::new();
    for (name, scripts) in characters
    {
        for (number, script) in (1..).zip(*scripts)
        {
            if let Some(place) = place_of(script)
            {
                choices.push(Choice { id: format!("{prefix}-{name}"), number: Some(number), place, end: None });
            }
        }
    }
    return chosen("the random characters", choices);
}

/// Where a script of the game has its character wait.
fn waiting<S: FileSource>(scripts: &Scripts<'_, S>, script: &str) -> Option<Point>
{
    return first_character(&scripts.script(script).ok()?);
}

/// The characters whose errands count.
pub fn random_characters<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return meetings("character", &CHARACTERS, |script| return waiting(scripts, script));
}

/// All characters that can be met.
pub fn random_characters_met<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return meetings("character_met", &CHARACTERS, |script| return waiting(scripts, script));
}

// The episodes list their characters with the script of each meeting.

pub fn lost_and_damned_characters<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    let listed = WorldTables::read(scripts)?.characters;
    return meetings("tlad-character", &LOST_AND_DAMNED_CHARACTERS, |script| return listed.get(script).copied());
}

pub fn gay_tony_characters<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    let listed = WorldTables::read(scripts)?.characters;
    return meetings("tbogt-character", &GAY_TONY_CHARACTERS, |script| return listed.get(script).copied());
}
