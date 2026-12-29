//! Every door of the world outside: where it is, what it leads into, when it is
//! open, and where it comes out when it is no door of an interior but a lift.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "Doors".

use super::level::{placement_rows, placement_sources};
use super::{MarkerPositions, ReadFile, Spot, listed_spots, required};
use crate::CodecError;
use crate::text_file::{TEXT_FILE, TextFile};

/// The codec that answers with these places.
pub const ENTRANCE_CODEC: &str = "gta-sa.entrance-positions";

const BUILDING: &str = "building";
const HOUSE: &str = "house";
const PASSAGE: &str = "passage";

/// The flag of a door that is shut unless the burglary job runs.
const BURGLARY_FLAG: u32 = 0x1000;
/// The interiors stand this high above the world.
const INDOOR_HEIGHT: f64 = 900.0;
/// Two ends of a way through that are closer than this are the same door, seen
/// from its two sides.
const DOORSTEP: f64 = 12.0;
/// A way that climbs more than this is named by the climb.
const CLIMB: f64 = 5.0;
const WHOLE_DAY: [u8; 2] = [0, 24];

/// The script shuts these when a game begins and opens them for a date.
const OPEN_ON_A_DATE: [&str; 5] = ["FDREST1", "REST2", "DINER1", "DINER2", "TSDINER"];
/// The script shuts these when a game begins, opens them in one mission and shuts
/// them again when it is passed.
const OPEN_IN_A_MISSION: [&str; 6] = ["PDOMES", "PDOMES2", "GANG", "PAPER", "LACRAK", "ABATOIR"];

/// An `enex` row: a door of a building, or the door inside its interior.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Entrance
{
    pub(super) place: [f64; 3],
    /// Where the player stands after coming through it.
    exit: [f64; 3],
    size: [f64; 2],
    /// The interior the door is in; 0 is the world outside.
    pub(super) interior: i32,
    flags: u32,
    /// The doors that belong together share it, and it is the text key of what
    /// they lead into.
    pub(super) name: String,
    /// The hours at which it opens and shuts.
    hours: [u8; 2],
}

impl Entrance
{
    /// Entrance `x`, `y`, `z`, angle, size (2), 8, exit `x`, `y`, `z`, angle,
    /// interior, flags, name, sky, people, and the hours it opens and shuts.
    fn read(row: &[String]) -> Option<Self>
    {
        let number = |column: usize| return row.get(column)?.parse::<f64>().ok();
        let point = |first: usize| {
            return Some([number(first)?, number(first.checked_add(1)?)?, number(first.checked_add(2)?)?]);
        };
        let hour = |column: usize| return row.get(column).and_then(|cell| return cell.parse().ok());
        return Some(Self {
            place: point(0)?,
            exit: point(7)?,
            size: [number(4)?, number(5)?],
            interior: row.get(11)?.parse().ok()?,
            flags: row.get(12)?.parse().ok()?,
            name: row.get(13)?.trim_matches('"').to_string(),
            hours: [hour(16).unwrap_or(0), hour(17).unwrap_or(24)],
        });
    }

    pub(super) fn is_outside(&self) -> bool
    {
        return self.interior == 0;
    }

    /// Whether it is a door that the player can walk to and through, outside.
    fn is_on_the_map(&self) -> bool
    {
        let [_, _, height] = self.place;
        return height < INDOOR_HEIGHT && self.size.iter().all(|side| return *side > 0.0);
    }

    pub(super) fn is_named(&self, name: &str) -> bool
    {
        return !name.is_empty() && self.name.eq_ignore_ascii_case(name);
    }

    pub(super) fn on_the_map(&self) -> [f64; 2]
    {
        return flat(self.place);
    }

    fn is_for_burglars(&self) -> bool
    {
        return self.flags & BURGLARY_FLAG != 0;
    }

    /// What the player has to know of getting in; `None` when it is always open.
    pub(super) fn access(&self) -> Option<String>
    {
        let is_one_of = |names: &[&str]| return names.iter().any(|name| return self.is_named(name));
        if is_one_of(&OPEN_ON_A_DATE)
        {
            return Some("Open on a date only".to_string());
        }
        if is_one_of(&OPEN_IN_A_MISSION)
        {
            return Some("Open in a mission only".to_string());
        }
        let [opens, shuts] = self.hours;
        let hours = format!("{opens}:00 to {shuts}:00");
        if self.is_for_burglars()
        {
            return Some(format!("Open to burglars, {hours}"));
        }
        return (self.hours != WHOLE_DAY && opens != shuts).then(|| return format!("Open {hours}"));
    }
}

/// Every door outside and inside, in the order the game loads them.
pub(super) fn entrances(read: ReadFile<'_>) -> Result<Vec<Entrance>, CodecError>
{
    let rows = placement_rows(read, "enex")?;
    return Ok(rows.iter().filter_map(|row| return Entrance::read(row)).collect());
}

/// The files [`entrance_positions`] reads.
///
/// # Errors
///
/// When the game's list of map files is missing.
pub(super) fn entrance_sources(read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    let mut files = placement_sources(read)?;
    files.push(TEXT_FILE.to_string());
    return Ok(files);
}

/// Every door outside, under what it is: `building`, `house` for one that only a
/// burglar gets through, `passage` for one that leads to another place outside.
pub(super) fn entrance_positions(read: ReadFile<'_>) -> Result<MarkerPositions, CodecError>
{
    let doors = entrances(read)?;
    let text = required(read, TEXT_FILE)?;
    let text = TextFile::read(&text)?;
    let outside = doors.iter().filter(|door| return door.is_on_the_map() && leads_in(door, &doors));
    return Ok(listed_spots(outside.map(|door| return spot(door, &doors, &text)).collect()));
}

/// Whether the player meets the door outside: it is there, or it is the only way
/// into its interior. The way out of such an interior is not on the map, because
/// it is under the ground.
fn leads_in(door: &Entrance, doors: &[Entrance]) -> bool
{
    let is_alone = |inner: &Entrance| {
        return !inner.is_outside() && !doors.iter().any(|other| return other.is_outside() && other.is_named(&inner.name));
    };
    if !door.is_outside()
    {
        return is_alone(door) && !door.name.is_empty();
    }
    return !doors
        .iter()
        .any(|inner| return inner.is_on_the_map() && is_alone(inner) && distance(inner.exit, door.place) < DOORSTEP);
}

fn spot(door: &Entrance, doors: &[Entrance], text: &TextFile<'_>) -> Spot
{
    let kind = if door.is_for_burglars() { HOUSE } else { BUILDING };
    let name = text.text(&door.name).filter(|_| return !door.name.is_empty());
    let Some(exit) = other_end(door, doors) else
    {
        return Spot { name, note: door.access(), ..Spot::new(kind, door.on_the_map()) };
    };
    let ([_, _, from], [_, _, to]) = (door.place, exit);
    let climb = to - from;
    let (name, note) = if climb.abs() > CLIMB
    {
        let way = if climb > 0.0 { "up" } else { "down" };
        (format!("Way {way}"), format!("Comes out {:.0} m further {way}", climb.abs()))
    }
    else
    {
        ("Way through".to_string(), format!("Comes out {:.0} m away", distance(door.place, exit)))
    };
    return Spot { name: Some(name), note: Some(note), end: Some(flat(exit)), ..Spot::new(PASSAGE, door.on_the_map()) };
}

/// Where a door comes out that leads into no interior: at the other door of its
/// name, or where its own row says.
fn other_end(door: &Entrance, doors: &[Entrance]) -> Option<[f64; 3]>
{
    if !door.is_outside() || doors.iter().any(|inner| return !inner.is_outside() && inner.is_named(&door.name))
    {
        return None;
    }
    let others = doors.iter().filter(|other| return *other != door && other.is_named(&door.name)).map(|other| return other.exit);
    return [door.exit].into_iter().chain(others).find(|exit| return distance(*exit, door.place) > DOORSTEP);
}

pub(super) fn distance([x, y, z]: [f64; 3], [other_x, other_y, other_z]: [f64; 3]) -> f64
{
    return (x - other_x).hypot(y - other_y).hypot(z - other_z);
}

pub(super) fn flat([x, y, _]: [f64; 3]) -> [f64; 2]
{
    return [x, y];
}

/// The curtain of a wardrobe is a door as well, but leads nowhere.
const WARDROBE: &str = "CHANGER";
/// Nothing in an interior that the player can walk to is further from its door. The
/// game has some rooms without a door, and those have to stay without one.
const REACH: f64 = 75.0;

/// The doors outside that lead to a place in an interior: those with the name of
/// the nearest door in there.
pub(super) fn street_doors(doors: &[Entrance], place: [f64; 3], interior: Option<i32>) -> Vec<&Entrance>
{
    let is_in = |door: &&Entrance| return !door.is_outside() && !door.is_named(WARDROBE) && interior.is_none_or(|interior| return door.interior == interior);
    let away = |door: &&Entrance| return distance(door.place, place);
    let nearest = doors.iter().filter(is_in).filter(|door| return away(door) < REACH).min_by(|left, right| return away(left).total_cmp(&away(right)));
    return nearest.map(|inner| return doors_named(doors, &inner.name)).unwrap_or_default();
}

/// The doors outside with this name.
pub(super) fn doors_named<'a>(doors: &'a [Entrance], name: &str) -> Vec<&'a Entrance>
{
    return doors.iter().filter(|door| return door.is_outside() && door.is_on_the_map() && door.is_named(name)).collect();
}
