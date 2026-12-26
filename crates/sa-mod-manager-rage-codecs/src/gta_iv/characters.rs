//! Where the random characters are met.

use crate::{CodecError, FileSource};

use super::item_places::{ItemPlaces, named};
use super::script_places::first_character;
use super::scripts::Scripts;
use super::world_tables::WorldTables;

/// The characters of the game and the script of the first meeting with each.
const CHARACTERS: [(&str, &str); 14] = [
    ("badman", "badman_1.sco"),
    ("brian", "brian_1.sco"),
    ("cherise", "cherise.sco"),
    ("eddie", "eddie1.sco"),
    ("gracie", "gracie.sco"),
    ("hossan", "hossan_1.sco"),
    ("ilyena", "ilyena.sco"),
    ("ivan", "ivan_1.sco"),
    ("jeff", "jeff_1.sco"),
    ("marnie", "marnie1.sco"),
    ("clarence", "clarence.sco"),
    ("mel", "mel.sco"),
    ("pathos", "pathos1.sco"),
    ("sara", "sara_1.sco"),
];

fn meetings<S: FileSource>(
    scripts: &Scripts<'_, S>,
    prefix: &str,
) -> Result<ItemPlaces, CodecError>
{
    let places = CHARACTERS.map(|(name, script)| {
        let place =
            scripts.script(script).ok().and_then(|script| return first_character(&script));
        return (format!("{prefix}-{name}"), place);
    });
    return named("the random characters", places);
}

/// The characters whose errands count.
pub fn random_characters<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return meetings(scripts, "character");
}

/// All characters that can be met.
pub fn random_characters_met<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return meetings(scripts, "character_met");
}

/// The episodes list their characters with the script of each meeting.
fn listed<S: FileSource>(
    scripts: &Scripts<'_, S>,
    characters: &[(&str, &str)],
) -> Result<ItemPlaces, CodecError>
{
    let tables = WorldTables::read(scripts)?;
    return named(
        "the random characters",
        characters.iter().map(|(id, script)| return (*id, tables.characters.get(*script).copied())),
    );
}

pub fn lost_and_damned_characters<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return listed(scripts, &[("tlad-character-dave", "dave"), ("tlad-character-malc", "malc1")]);
}

pub fn gay_tony_characters<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return listed(
        scripts,
        &[
            ("tbogt-character-arnaud", "arnaud1"),
            ("tbogt-character-daisie", "daisy1"),
            ("tbogt-character-margot", "margot1"),
        ],
    );
}
