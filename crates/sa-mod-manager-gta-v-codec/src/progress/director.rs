//! What the game notes of its Director Mode, and it does so in the save of the
//! story: which actors and places were unlocked, how often a scene was started,
//! and the actors that were played last.
//!
//! The members, their meaning and the scripts that prove it are listed in
//! `docs/formats/gta-v-save.md`.

use super::Instance;

/// The bits of the actors from the story, in the order of the game. Number 15 is
/// Lester, whom nothing unlocks and the game's own count leaves out.
pub(super) const STORY_ACTORS: [u32; 27] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27,
];
/// The bits of the people for a heist crew.
pub(super) const CREW: [u32; 13] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
/// The bits of the special actors. Number 9 is the mime, who cannot be unlocked
/// either.
pub(super) const SPECIAL_ACTORS: [u32; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12];
/// The bits of the animals. The last one is what the golden peyote plants give.
pub(super) const ANIMALS: [u32; 22] =
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21];
/// The bits of the places to travel to. The two before them are the player's own
/// places and the one after them is the mark on the map; the game sets these three
/// by itself.
pub(super) const PLACES: [u32; 27] = [
    2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28,
];

/// The numbers of the two Online characters in the game's list of actors.
const ONLINE_ACTORS: [i32; 2] = [328, 329];
/// The first ten of the noted actors are the player's shortlist, the next ten the
/// ones that were played last, the newest first.
const FIRST_PLAYED: usize = 10;
const LAST_PLAYED: usize = 19;

/// The records, each `None` when the save does not hold it.
#[derive(Clone, Copy, Default)]
pub(crate) struct Director
{
    pub(super) story_actors: Option<u32>,
    pub(super) crew: Option<u32>,
    pub(super) special_actors: Option<u32>,
    pub(super) animals: Option<u32>,
    pub(super) places: Option<u32>,
    /// How often a scene was started.
    pub(super) scenes: Option<i32>,
    /// Whether an Online character was played. `None` when only other actors are
    /// on a full list, for older ones have dropped out of it.
    pub(super) online_actor: Option<bool>,
}

impl Director
{
    pub(super) fn read(script: &Instance<'_, '_>) -> Self
    {
        let Some(record) = script.structure("DIRECTOR_SAVED_STRUCT") else
        {
            return Self::default();
        };
        let bits = |name: &str| return record.int(name).map(i32::cast_unsigned);
        return Self {
            story_actors: bits("BitsetCharacterStoryUnlock"),
            crew: bits("BitsetCharacterHeistUnlock"),
            special_actors: bits("BitsetCharacterSpecialUnlock"),
            animals: bits("BitsetCharacterAnimalUnlock"),
            places: bits("BitsetTravelLocationRevealed"),
            scenes: record.int("DirMode_LaunchCount"),
            online_actor: online_actor(&record),
        };
    }
}

fn online_actor(record: &Instance<'_, '_>) -> Option<bool>
{
    let actors = record.structure("DirMode_bookmarkcat")?;
    let played = (FIRST_PLAYED..=LAST_PLAYED)
        .map(|number| return actors.int(&format!("DirMode_bookmarkcat{number}")))
        .collect::<Option<Vec<i32>>>()?;
    if played.iter().any(|actor| return ONLINE_ACTORS.contains(actor))
    {
        return Some(true);
    }
    let models = record.structure("DirMode_bookmarkmodel")?;
    let oldest = models.int(&format!("DirMode_bookmarkmodel{LAST_PLAYED}"))?;
    return (oldest == 0).then_some(false);
}
