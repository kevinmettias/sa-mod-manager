//! The vehicles that wait on the map from the moment something is done: a mission,
//! a race or a school switches on a car generator that was off until then.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "What each item brings".

use super::Marker;
use super::parked_cars::{COMMANDS, MOST_COUNTED_CARS, created};
use super::script::{Argument, Call, SWITCH_CAR_GENERATOR, Script};

/// Which vehicles a script gives, and for what.
struct Gift
{
    script: &'static str,
    /// Their models. A script also brings back what it only put away.
    models: &'static [i32],
    /// The checklist items, as patterns of `category/item`.
    items: &'static [&'static str],
}

const fn gift(script: &'static str, models: &'static [i32], items: &'static [&'static str]) -> Gift
{
    return Gift { script, models, items };
}

const GIFTS: [Gift; 23] = [
    gift("SWEET6", &[567], &["missions_los_santos/cesar-vialpando"]),
    gift("TRUTH1", &[532], &["missions_badlands/body-harvest"]),
    gift("STEAL1", &[558], &["missions_san_fierro/zeroing-in"]),
    gift("STEAL2", &[560, 562], &["missions_san_fierro/test-drive"]),
    gift("STEAL4", &[567], &["missions_san_fierro/customs-fast-track"]),
    gift("STEAL5", &[561], &["missions_san_fierro/puncture-wounds"]),
    gift("DESERT4", &[432], &["missions_desert/verdant-meadows"]),
    gift("DESERT5", &[476, 513], &["missions_desert/learning-to-fly"]),
    gift("DESERT5", &[425], &["missions_desert/learning-to-fly", "school_gold_medals/pilot-school-*"]),
    gift("HEIST5", &[417], &["missions_las_venturas/up-up-and-away"]),
    gift("MANSIO1", &[469], &["missions_return/a-home-in-the-hills"]),
    gift("MANSIO2", &[520], &["missions_return/vertical-bird"]),
    gift("MANSON5", &[539, 571], &["missions_return/cut-throat-business"]),
    gift("CPRACE", &[494, 556], &["races/8-track"]),
    gift("CPRACE", &[424], &["races/dirt-track"]),
    gift("DSKOOL", &[429, 506, 541], &["schools/driving-school"]),
    gift("DSKOOL", &[434], &["school_gold_medals/driving-school-*"]),
    gift("BOAT", &[446, 484], &["schools/boat-school"]),
    gift("BOAT", &[493], &["school_gold_medals/boat-school-*"]),
    gift("BSKOOL", &[463, 521], &["schools/bike-school"]),
    gift("BSKOOL", &[522], &["school_gold_medals/bike-school-*"]),
    gift("BLOOD", &[504], &["challenges/bloodring"]),
    gift("KICKSTA", &[573], &["challenges/kickstart"]),
];

/// Each of these vehicles with an item that brings it. One that comes with several
/// items is there several times.
pub(super) fn markers(script: &Script) -> Vec<Marker>
{
    let created = created(script, &script.calls(&COMMANDS));
    let given = |gift: &Gift| {
        let switched: Vec<u16> =
            script.named(gift.script, &[&SWITCH_CAR_GENERATOR]).iter().flatten().filter_map(switched_on).collect();
        let cars = created.iter().filter(|(handle, car)| return gift.models.contains(&car.model) && switched.contains(handle));
        let places = cars.map(|(_, car)| {
            let [x, y, _] = car.point;
            return [x, y];
        });
        return places
            .flat_map(|place| return gift.items.iter().map(move |item| return Marker::new(*item, place)))
            .collect::<Vec<Marker>>();
    };
    return GIFTS.iter().flat_map(given).collect();
}

/// The generator that a call switches on for good. A whole array of them is switched
/// for another reason: aircraft that come with the flying skill.
fn switched_on(call: &Call) -> Option<u16>
{
    return match call.arguments.as_slice()
    {
        [Argument::Global(handle), Argument::Integer(amount)] => (*amount > MOST_COUNTED_CARS).then_some(*handle),
        _ => None,
    };
}
