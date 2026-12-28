//! What the game keeps a record of, although its own 100% list has no entry for it:
//! each parachute jump, the stock car races, the stunt plane time trials, and the
//! figures behind three achievements.
//!
//! The members, their meaning and the scripts that prove it are listed in
//! `docs/formats/gta-v-save.md`.

use super::{Instance, int_stat};
use crate::pso::Container;

/// The parachute jumps, a bit each: `BJ_iCompletedFlags`.
pub(super) const PARACHUTE_JUMPS: u32 = 13;
/// The stock car races, by the car that is won in each.
const STOCK_CAR_WINS: [&str; 5] = [
    "COUNTRY_RACE_bStallionUnlocked",
    "COUNTRY_RACE_bGauntletUnlocked",
    "COUNTRY_RACE_bDominatorUnlocked",
    "COUNTRY_RACE_bBuffaloUnlocked",
    "COUNTRY_RACE_bMarshallUnlocked",
];
/// The slowest time in seconds for gold and for bronze in each stunt plane time
/// trial, as the script of the trials has them. Silver ends halfway between the two.
const TRIAL_LIMITS: [(f32, f32); 5] =
    [(70.0, 130.0), (75.0, 120.0), (72.0, 120.0), (120.0, 170.0), (115.0, 180.0)];
const MONEY_SPENT: [&str; 3] =
    ["SP0_MONEY_TOTAL_SPENT", "SP1_MONEY_TOTAL_SPENT", "SP2_MONEY_TOTAL_SPENT"];

pub(super) const STOCK_CAR_RACES: usize = STOCK_CAR_WINS.len();
pub(super) const PLANE_TRIALS: usize = TRIAL_LIMITS.len();
pub(super) const FIGURES: usize = 3;

/// The records, each `None` when the save does not hold it as a whole.
#[derive(Default)]
pub(crate) struct Feats
{
    /// One bit a parachute jump.
    pub(super) jumps: Option<u32>,
    /// 1 for each stock car race that was won.
    pub(super) stock_cars: Option<Vec<u8>>,
    /// The medal of the best time in each trial: 3 gold, 2 silver, 1 bronze.
    pub(super) plane_trials: Option<Vec<u8>>,
    /// How many people were brought to the Altruists, what was made with stocks,
    /// and what the three spent.
    pub(super) figures: [Option<i32>; FIGURES],
}

impl Feats
{
    pub(super) fn read(container: &Container<'_>, script: &Instance<'_, '_>) -> Self
    {
        let number = |group: &str, name: &str| return script.structure(group)?.int(name);
        let stock_cars = script.structure("COUNTRY_RACE_SAVED_STRUCT");
        let trials = script
            .structure("SPTT_DATA_SAVED_STRUCT")
            .and_then(|trials| return trials.structure("SPTT_TIMES"));
        let figures: Option<Vec<i32>> = [
            number("RANDOM_EVENTS_SAVED", "RE_NUMBER_OF_PEDS_DELIVERED"),
            number("FINANCE_SAVED_ARRAY", "Profloss"),
            money_spent(container),
        ]
        .into_iter()
        .collect();
        return Self {
            jumps: number("BASEJUMP_SAVED_STRUCT", "BJ_iCompletedFlags").map(i32::cast_unsigned),
            stock_cars: stock_cars.and_then(|races| {
                return STOCK_CAR_WINS
                    .iter()
                    .map(|win| return races.int(win).map(|won| return u8::from(won != 0)))
                    .collect();
            }),
            plane_trials: trials.and_then(|trials| {
                return TRIAL_LIMITS
                    .iter()
                    .enumerate()
                    .map(|(trial, (gold, bronze))| {
                        let time = trials.float(&format!("SPTT_TIMES_BestTime_{trial}"))?;
                        return Some(medal(time, *gold, *bronze));
                    })
                    .collect();
            }),
            figures: figures
                .and_then(|figures| return <[i32; FIGURES]>::try_from(figures).ok())
                .map_or([None; FIGURES], |figures| return figures.map(Some)),
        };
    }
}

/// What all three spent together. The most a number can hold stands for more.
fn money_spent(container: &Container<'_>) -> Option<i32>
{
    return MONEY_SPENT.iter().try_fold(0i32, |sum, name| {
        return Some(sum.saturating_add(int_stat(container, name)?));
    });
}

/// The medal for a best time in seconds; a trial that was never flown has 0.
fn medal(time: f32, gold: f32, bronze: f32) -> u8
{
    let silver = f32::midpoint(gold, bronze);
    return match time
    {
        time if time.is_nan() || time <= 0.0 => 0,
        time if time <= gold => 3,
        time if time <= silver => 2,
        time if time <= bronze => 1,
        _ => 0,
    };
}
