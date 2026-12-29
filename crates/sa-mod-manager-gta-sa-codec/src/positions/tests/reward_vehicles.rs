//! Which vehicles come with an item, read from a made-up script.

use super::script_places::{main_script, script_name};
use super::vehicle_jobs::{generator, placed_at, switch};
use super::{at, call, floats, global, named, refusal, short};

const CODEC: &str = "gta-sa.reward-vehicle-positions";
const KART: i16 = 571;
const HUNTER: i16 = 425;
const SPARROW: i16 = 469;

#[test]
fn a_vehicle_belongs_to_the_mission_that_switches_it_on()
{
    let read = main_script(&[
        script_name("INITIAL"),
        [(1.0, 5), (2.0, 6), (3.0, 7)].map(|(x, handle)| return generator(placed_at(x, x), KART, handle)).concat(),
        generator(placed_at(4.0, 4.0), HUNTER, 8),
        generator(placed_at(5.0, 5.0), SPARROW, 9),
        [5, 6, 7, 8, 9].map(|handle| return switch(global(handle), 0)).concat(),
        script_name("MANSON5"),
        switch(global(5), 101),
        // One car only, one that is put away, and one that is no gift of this mission.
        switch(global(6), 1),
        switch(global(7), 0),
        switch(global(9), 101),
        script_name("DESERT5"),
        switch(global(8), 101),
        script_name("OTHER"),
        switch(global(7), 101),
    ]);
    assert_eq!(
        named(CODEC, &read),
        vec![
            at("missions_desert/learning-to-fly", 4.0, 4.0),
            at("school_gold_medals/pilot-school-*", 4.0, 4.0),
            at("missions_return/cut-throat-business", 1.0, 1.0),
        ]
    );
}

#[test]
fn a_script_that_gives_no_vehicle_is_refused_with_its_name()
{
    let read = main_script(&[script_name("INITIAL"), call(0x014B, &[floats(&[1.0]), short(KART)])]);
    let reason = refusal(CODEC, &read);
    assert!(reason.contains(CODEC) && reason.contains("main.scm"), "{reason}");
}
