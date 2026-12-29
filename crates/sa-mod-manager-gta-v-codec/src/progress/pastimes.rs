//! What else the story keeps a record of, one by one: the four people sought for bail
//! and whether they lived, the golden peyote plants and the Beast, the shops that were
//! held up, the garages, and what was hunted.
//!
//! The members, their meaning and the scripts that prove it are listed in
//! `docs/formats/gta-v-save.md`.

use super::{Instance, int_stat, word_bit};
use crate::pso::Container;

/// The people sought for bail: the quarry, the farm, the hobo camp and the mountain.
pub(super) const BAIL_JOBS: usize = 4;
/// Behind the bit for a job that is done stands one, so much further on, for a target
/// who was killed.
const KILLED_AFTER: u32 = 4;
/// The bits of the player's own hangars, marina slips, helipads and garages, Michael's,
/// Franklin's and Trevor's in turn.
const VEHICLE_HOMES: [u32; 12] = [12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23];
const OWNED_BIT: u32 = 5;
pub(super) const VEHICLE_HOME_COUNT: usize = VEHICLE_HOMES.len();
/// The shops that can be held up: petrol stations, liquor stores, convenience stores.
pub(super) const SHOPS: usize = 19;
/// The golden plants that were eaten in the right order, in the three bits from here on.
const GOLDEN_PLANTS_AT: u32 = 11;
const GOLDEN_PLANTS: u32 = 7;
/// All seven were eaten, which sets the number back.
const HUNT_OPEN_BIT: u32 = 7;
const BEAST_BEATEN_BIT: u32 = 10;
const HUNTING: [&str; 4] =
    ["HUNTING_HISCORE_FREE_MODE", "CHALLENGE_FREE_MODE0", "CHALLENGE_FREE_MODE1", "CHALLENGE_FREE_MODE2"];

/// The records, each `None` when the save does not hold it as a whole.
#[derive(Default)]
pub(crate) struct Pastimes
{
    /// Golden peyote plants eaten in the right order, 0 to 7.
    pub(super) golden_plants: Option<i32>,
    /// 1 once the Beast is beaten.
    pub(super) beast: Option<i32>,
    /// The best score of the hunt, then how many of the challenges for the hunter,
    /// the photographer and the weapons are done.
    pub(super) hunting: [Option<i32>; HUNTING.len()],
    /// 1 for each target of a bail job who was brought in alive.
    pub(super) bail_alive: Option<Vec<u8>>,
    /// 1 for each hangar, slip, helipad and garage that is owned.
    pub(super) vehicle_homes: Option<Vec<u8>>,
    /// 1 for each shop that was held up.
    pub(super) shops: Option<Vec<u8>>,
}

impl Pastimes
{
    pub(super) fn read(container: &Container<'_>, script: &Instance<'_, '_>) -> Self
    {
        let word = |group: &str, name: &str| return script.structure(group)?.int(name).map(i32::cast_unsigned);
        let hunt = word("FLOW_CUSTOM_STRUCT", "spInitBitset");
        let jobs = word("BAIL_BOND_SAVED_STRUCT", "Launcher_Bit_Flags");
        return Self {
            golden_plants: hunt.map(golden_plants),
            beast: hunt.and_then(|hunt| return word_bit(&[hunt], BEAST_BEATEN_BIT)).map(i32::from),
            hunting: HUNTING.map(|name| return int_stat(container, name)),
            bail_alive: jobs.and_then(|jobs| return (0..KILLED_AFTER).map(|job| return brought_in_alive(jobs, job)).collect()),
            vehicle_homes: script
                .structure("VEHICLE_GEN_SAVED_DATA_STRUCT")
                .and_then(|vehicles| return vehicles.structure("VEHICLE_GEN_PROPERTIES"))
                .and_then(|homes| {
                    return VEHICLE_HOMES
                        .iter()
                        .map(|home| return word_bit(&[homes.int(&format!("VEHGEN_{home}"))?.cast_unsigned()], OWNED_BIT).map(u8::from))
                        .collect();
                }),
            shops: script
                .structure("SHOPROBBERIES_SAVED_STRUCT")
                .and_then(|robberies| return robberies.structure("ShopRob_NumTimesRobbed_Array"))
                .and_then(|robbed| {
                    return (0..SHOPS)
                        .map(|shop| return Some(u8::from(robbed.int(&format!("ShopRob_NumTimesRobbed{shop}"))? > 0)))
                        .collect();
                }),
        };
    }
}

fn golden_plants(hunt: u32) -> i32
{
    let eaten = (hunt >> GOLDEN_PLANTS_AT) & GOLDEN_PLANTS;
    let is_open = word_bit(&[hunt], HUNT_OPEN_BIT) == Some(true);
    return if is_open { GOLDEN_PLANTS } else { eaten }.cast_signed();
}

fn brought_in_alive(jobs: u32, job: u32) -> Option<u8>
{
    let was_killed = word_bit(&[jobs], job.checked_add(KILLED_AFTER)?)?;
    return Some(u8::from(word_bit(&[jobs], job)? && !was_killed));
}
