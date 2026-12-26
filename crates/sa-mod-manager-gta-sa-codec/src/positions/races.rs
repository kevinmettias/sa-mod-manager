//! Where the races start.
//!
//! Five are first won in a mission or at a stadium (`starts::SINGLE_RACES`).
//! The others are chosen at a tournament marker, and the race script says which
//! races each tournament offers.

use super::Marker;
use super::script::{
    Argument, Call, IS_GLOBAL_EQUAL, IS_NEAR_ON_FOOT, SET_GLOBAL_CONSTANT, SET_LOCAL_INTEGER,
    SHOW_TITLE, Script,
};
use super::starts::{SINGLE_RACES, is_title, marker_place, markers as start_markers};

/// The races by the number the script gives them.
const RACES: [&str; 27] = [
    "high-stakes-low-rider",
    "little-loop",
    "backroad-wanderer",
    "city-circuit",
    "vinewood",
    "freeway",
    "into-the-country",
    "wu-zi-mu",
    "farewell-my-love",
    "dirtbike-danger",
    "bandito-county",
    "go-go-karting",
    "san-fierro-fastlane",
    "san-fierro-hills",
    "country-endurance",
    "sf-to-lv",
    "dam-rider",
    "desert-tricks",
    "lv-ringroad",
    "world-war-ace",
    "barnstorming",
    "military-service",
    "chopper-checkpoint",
    "whirly-bird-waypoint",
    "heli-hell",
    "8-track",
    "dirt-track",
];

/// The script that waits at the tournament markers, and the title it shows.
const TOURNAMENT_SCRIPT: &str = "TRACE";
const TOURNAMENT_TITLE: &str = "TRACE_1";
const RACE_SCRIPT: &str = "CPRACE";

pub(super) fn markers(script: Script) -> Vec<Marker>
{
    let scripts = [script];
    let mut markers = start_markers(&scripts, SINGLE_RACES);
    for script in &scripts
    {
        for (number, place) in tournaments(script).into_iter().flat_map(|tournament| {
            return tournament.races.map(move |number| return (number, tournament.place));
        })
        {
            if let Some(race) = RACES.get(number)
                && !markers.iter().any(|marker| return marker.id == *race)
            {
                markers.push(Marker::new(*race, place));
            }
        }
    }
    return markers;
}

struct Tournament
{
    place: [f64; 2],
    races: std::ops::RangeInclusive<usize>,
}

/// Every tournament marker with its races. The tournament script shows the
/// title at a marker and then notes the tournament's number.
fn tournaments(script: &Script) -> Vec<Tournament>
{
    let mut tournaments = Vec::new();
    let wanted = [&IS_NEAR_ON_FOOT, &SHOW_TITLE, &SET_GLOBAL_CONSTANT];
    for calls in script.named(TOURNAMENT_SCRIPT, &wanted)
    {
        for (index, shown) in calls.iter().enumerate()
        {
            if !shown.is(&SHOW_TITLE) || !is_title(shown, TOURNAMENT_TITLE)
            {
                continue;
            }
            let marker = index.checked_sub(1).and_then(|before| return calls.get(before));
            let noted = index.checked_add(1).and_then(|after| return calls.get(after));
            let place = marker
                .filter(|call| return call.is(&IS_NEAR_ON_FOOT))
                .and_then(|call| return marker_place(script, call));
            let races = noted
                .filter(|call| return call.is(&SET_GLOBAL_CONSTANT))
                .and_then(|call| return offered_races(script, call));
            if let (Some(place), Some(races)) = (place, races)
            {
                tournaments.push(Tournament { place, races });
            }
        }
    }
    return tournaments;
}

/// The first and the last race of a tournament. The race script asks for the
/// number that `noted` sets and then keeps both in two variables of its own.
fn offered_races(script: &Script, noted: &Call) -> Option<std::ops::RangeInclusive<usize>>
{
    let wanted = [&IS_GLOBAL_EQUAL, &SET_LOCAL_INTEGER];
    return script.named(RACE_SCRIPT, &wanted).iter().find_map(|calls| {
        return calls.array_windows().find_map(|[asked, first, last]| {
            let is_answer = asked.is(&IS_GLOBAL_EQUAL)
                && asked.arguments == noted.arguments
                && first.is(&SET_LOCAL_INTEGER)
                && last.is(&SET_LOCAL_INTEGER);
            return is_answer.then(|| return Some(race_number(first)?..=race_number(last)?))?;
        });
    });
}

fn race_number(call: &Call) -> Option<usize>
{
    let Some(Argument::Integer(number)) = call.arguments.get(1) else
    {
        return None;
    };
    return usize::try_from(*number).ok();
}
