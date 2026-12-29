//! Where the player wakes up after a death or an arrest, and what the garages of the city
//! are for: a new coat of paint, a bomb, a car of his own or one that the police took.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "Services".

use super::level::placement_sources;
use super::placement_rows;
use super::script::{ADD_HOSPITAL, ADD_POLICE_STATION, Script};
use super::{MarkerPositions, ReadFile, SCRIPT_FILE, Spot, listed_spots, required};
use crate::CodecError;

/// The codec that answers with these places.
pub(super) const SERVICE_CODEC: &str = "gta-sa.service-positions";

/// What a garage of the map files is for, by the number of its use there. The other
/// numbers are doors of the story, of the shops that tune cars and of the burglars.
fn garage_kind(purpose: i32) -> Option<&'static str>
{
    return match purpose
    {
        2..=4 => Some("bomb-shop"),
        5 => Some("spray-shop"),
        33..=35 => Some("impound"),
        16..=18 | 24..=32 | 39..=42 | 45 => Some("garage"),
        _ => None,
    };
}

/// The files [`service_positions`] reads.
///
/// # Errors
///
/// When the game's list of map files is missing.
pub(super) fn service_sources(read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    return Ok([vec![SCRIPT_FILE.to_string()], placement_sources(read)?].concat());
}

/// Every such place, under what it is.
pub(super) fn service_positions(read: ReadFile<'_>) -> Result<MarkerPositions, CodecError>
{
    let mut spots: Vec<Spot> = placement_rows(read, "grge")?.iter().filter_map(|row| return garage(row)).collect();
    let script = Script::read(required(read, SCRIPT_FILE)?);
    for (command, kind) in [(&ADD_HOSPITAL, "hospital"), (&ADD_POLICE_STATION, "police-station")]
    {
        spots.extend(script.calls(&[command]).iter().filter_map(|call| return Some(Spot::new(kind, script.point(call, 0)?))));
    }
    return Ok(listed_spots(spots));
}

/// A garage has a corner (3), the corner next to it on the one side (2), that on the
/// other side (2), its height, how its door opens, its use and its name. Its floor can be
/// below the street, so it says nothing of how high it is.
fn garage(row: &Vec<String>) -> Option<Spot>
{
    let number = |column: usize| return row.get(column)?.parse::<f64>().ok();
    let kind = garage_kind(row.get(9)?.parse().ok()?)?;
    return Some(Spot::on_the_ground(kind, [f64::midpoint(number(3)?, number(5)?), f64::midpoint(number(4)?, number(6)?)]));
}
