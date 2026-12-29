//! Places in the game's text map files: gang tags, the doors of buildings and
//! the map zones.

use super::script::{Argument, IS_NEAR_ON_FOOT, Script};
use super::{Marker, ReadFile, required};
use crate::CodecError;
use std::collections::BTreeSet;

pub(super) const LEVEL_FILE: &str = "data/gta.dat";
pub(crate) const ZONE_FILE: &str = "data/info.zon";
/// The object-definition flag of a sprayable gang tag.
const TAG_FLAG: u32 = 0x0010_0000;
/// The flag of a door that is shut unless the burglary job runs.
const BURGLARY_FLAG: u32 = 0x1000;

/// The object definition (`.ide`) and placement (`.ipl`) files the game loads,
/// in load order.
pub(super) struct LevelFile
{
    pub(super) definitions: Vec<String>,
    pub(super) placements: Vec<String>,
}

impl LevelFile
{
    pub(super) fn read(read: ReadFile<'_>) -> Result<Self, CodecError>
    {
        let bytes = required(read, LEVEL_FILE)?;
        let text = String::from_utf8_lossy(&bytes);
        let listed = |keyword: &str| -> Vec<String> {
            return text
                .lines()
                .filter_map(|line| return line.trim().split_once(char::is_whitespace))
                .filter(|(word, _)| return word.eq_ignore_ascii_case(keyword))
                .map(|(_, path)| return path.trim().replace('\\', "/"))
                .collect();
        };
        return Ok(Self {
            definitions: listed("IDE"),
            placements: listed("IPL"),
        });
    }
}

/// Every object whose model is a gang tag, in the order the game loads them:
/// the level file's `IPL` lines, then each file's instances.
pub(super) fn tag_positions(read: ReadFile<'_>) -> Result<Vec<[f64; 3]>, CodecError>
{
    let level = LevelFile::read(read)?;
    let mut models = Vec::new();
    for path in &level.definitions
    {
        let text = required(read, path)?;
        for row in section_rows(&text, "objs")
        {
            let flags = row.last().and_then(|cell| return cell.parse::<u32>().ok());
            if flags.is_some_and(|flags| return flags & TAG_FLAG != 0)
                && let Some(model) = row.first()
            {
                models.push(model.clone());
            }
        }
    }
    if models.is_empty()
    {
        return Err(CodecError::new(format!(
            "no object definition listed in `{LEVEL_FILE}` is a gang tag"
        )));
    }
    let mut positions = Vec::new();
    for path in &level.placements
    {
        let text = required(read, path)?;
        for row in section_rows(&text, "inst")
        {
            if row.first().is_some_and(|model| return models.contains(model))
            {
                positions.push(instance_position(&row).ok_or_else(|| {
                    return CodecError::new(format!("`{path}` places a gang tag without coordinates"));
                })?);
            }
        }
    }
    if positions.is_empty()
    {
        return Err(CodecError::new(format!(
            "no placement file listed in `{LEVEL_FILE}` places a gang tag"
        )));
    }
    return Ok(positions);
}

/// An `inst` row: id, model name, interior, x, y, z, rotation (4), lod.
fn instance_position(row: &[String]) -> Option<[f64; 3]>
{
    return Some([row.get(3)?.parse().ok()?, row.get(4)?.parse().ok()?, row.get(5)?.parse().ok()?]);
}

/// The numbers of the models with these names, given in small letters.
pub(super) fn models_named(read: ReadFile<'_>, names: &[&str]) -> Result<BTreeSet<i32>, CodecError>
{
    let mut models = BTreeSet::new();
    for path in &LevelFile::read(read)?.definitions
    {
        for row in section_rows(&required(read, path)?, "objs")
        {
            if row.get(1).is_some_and(|name| return names.contains(&name.to_ascii_lowercase().as_str()))
            {
                models.extend(row.first().and_then(|number| return number.parse::<i32>().ok()));
            }
        }
    }
    return Ok(models);
}

/// The files [`models_named`] reads.
pub(super) fn definition_sources(read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    return Ok([vec![LEVEL_FILE.to_string()], LevelFile::read(read)?.definitions].concat());
}

/// The comma-separated rows of one section of a definition or placement file.
/// A section runs from a line with its name to a line `end`.
pub(super) fn section_rows(text: &[u8], section: &str) -> Vec<Vec<String>>
{
    let mut rows = Vec::new();
    let mut inside = false;
    for line in text.split(|byte| return *byte == b'\n')
    {
        // Some files are megabytes of numbers in other sections.
        let is_worded = line.trim_ascii_start().first().is_some_and(u8::is_ascii_alphabetic);
        if !inside && !is_worded
        {
            continue;
        }
        let line = String::from_utf8_lossy(line);
        let line = line.split('#').next().unwrap_or("").trim();
        if !line.is_empty() && line.bytes().all(|byte| return byte.is_ascii_alphanumeric())
        {
            inside = line.eq_ignore_ascii_case(section);
            continue;
        }
        if inside && !line.is_empty()
        {
            rows.push(line.split(',').map(|cell| return cell.trim().to_string()).collect());
        }
    }
    return rows;
}

/// The rows of one section in every placement file the game loads, in load order.
pub(crate) fn placement_rows(read: ReadFile<'_>, section: &str) -> Result<Vec<Vec<String>>, CodecError>
{
    let mut rows = Vec::new();
    for path in &LevelFile::read(read)?.placements
    {
        rows.extend(section_rows(&required(read, path)?, section));
    }
    return Ok(rows);
}

/// The files [`placement_rows`] reads.
pub(crate) fn placement_sources(read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    let mut sources = vec![LEVEL_FILE.to_string()];
    sources.extend(LevelFile::read(read)?.placements);
    return Ok(sources);
}

/// An `enex` row: a door of a building, or the door inside its interior.
struct Door
{
    point: [f64; 3],
    /// The interior the door is in; 0 is the world outside.
    interior: i32,
    /// The doors of one interior share its name.
    name: String,
    flags: u32,
}

impl Door
{
    /// Entrance `x`, `y`, `z`, angle, size (2), 8, exit `x`, `y`, `z`, angle,
    /// interior, flags, name, and when it is open.
    fn read(row: &[String]) -> Option<Self>
    {
        return Some(Self {
            point: [row.first()?.parse().ok()?, row.get(1)?.parse().ok()?, row.get(2)?.parse().ok()?],
            interior: row.get(11)?.parse().ok()?,
            name: row.get(13)?.trim_matches('"').to_string(),
            flags: row.get(12)?.parse().ok()?,
        });
    }

    fn is_outside(&self) -> bool
    {
        return self.interior == 0;
    }

    fn place(&self) -> [f64; 2]
    {
        let [x, y, _] = self.point;
        return [x, y];
    }
}

/// Every door, in the order the game loads them.
fn doors(read: ReadFile<'_>) -> Result<Vec<Door>, CodecError>
{
    let rows = placement_rows(read, "enex")?;
    return Ok(rows.iter().filter_map(|row| return Door::read(row)).collect());
}

/// The place of every door, in the order the game loads them. A save names a
/// door by its number in this order: the doors the player went through to be
/// where he is (`enex.path`), the first of them outside.
pub(super) fn door_positions(read: ReadFile<'_>) -> Result<Vec<[f64; 3]>, CodecError>
{
    let doors = doors(read)?;
    if doors.is_empty()
    {
        return Err(CodecError::new(format!(
            "no placement file listed in `{LEVEL_FILE}` has a door"
        )));
    }
    return Ok(doors.iter().map(|door| return door.point).collect());
}

/// The place in front of each door outside whose interior has one of these names, given in
/// small letters, with that name.
pub(super) fn doors_to(read: ReadFile<'_>, interiors: &BTreeSet<String>) -> Result<Vec<Marker>, CodecError>
{
    let outside = doors(read)?.into_iter().filter(Door::is_outside);
    let named = outside.map(|door| return Marker::new(door.name.to_ascii_lowercase(), door.place()));
    return Ok(named.filter(|marker| return interiors.contains(&marker.id)).collect());
}

/// The middle of every garage, with its name in small letters. A row has a corner (3), the
/// corner next to it on the one side (2), that on the other side (3), door, use and name.
pub(super) fn garages(read: ReadFile<'_>) -> Result<Vec<Marker>, CodecError>
{
    let garage = |row: &Vec<String>| {
        let number = |column: usize| return row.get(column)?.parse::<f64>().ok();
        let middle = [f64::midpoint(number(3)?, number(5)?), f64::midpoint(number(4)?, number(6)?)];
        return Some(Marker::new(row.last()?.to_ascii_lowercase(), middle));
    };
    return Ok(placement_rows(read, "grge")?.iter().filter_map(garage).collect());
}

/// The doors of houses that only a burglar gets through.
pub(super) fn break_in_doors(read: ReadFile<'_>) -> Result<Vec<[f64; 2]>, CodecError>
{
    let doors = doors(read)?;
    let locked = doors.iter().filter(|door| return door.is_outside() && door.flags & BURGLARY_FLAG != 0);
    return Ok(locked.map(Door::place).collect());
}

/// The interiors of the three gyms, which have one door outside each.
const GYMS: [(&str, &str); 3] = [
    ("gym-los-santos", "GYM1"),
    ("gym-san-fierro", "GYM2"),
    ("gym-las-venturas", "GYM3"),
];

pub(super) fn gyms(read: ReadFile<'_>) -> Result<Vec<Marker>, CodecError>
{
    let doors = doors(read)?;
    return Ok(GYMS
        .iter()
        .filter_map(|(gym, interior)| {
            let mut outside =
                doors.iter().filter(|door| return door.is_outside() && door.name == *interior);
            let door = outside.next()?;
            return outside.next().is_none().then(|| return Marker::new(*gym, door.place()));
        })
        .collect());
}

/// The rounds of the shooting range by weapon.
const RANGE_WEAPONS: [&str; 4] = ["pistol", "micro-smg", "shotgun", "ak-47"];
const RANGE_SCRIPT: &str = "SHOOT";

/// The shooting range. Several Ammu-Nations have one, any of them will do, and
/// the script keeps one count for all. An item has one place, so the items are
/// at the first door of the first range that has a door.
pub(super) fn shooting_range(script: &Script, read: ReadFile<'_>) -> Result<Vec<Marker>, CodecError>
{
    let doors = doors(read)?;
    let door = ranges(script).into_iter().find_map(|range| {
        let away = |door: &&Door| return distance(door.point, range);
        let shop = doors
            .iter()
            .filter(|door| return !door.is_outside())
            .min_by(|left, right| return away(left).total_cmp(&away(right)))?;
        return doors.iter().find(|door| return door.is_outside() && door.name == shop.name);
    });
    let Some(door) = door else
    {
        return Ok(Vec::new());
    };
    return Ok(RANGE_WEAPONS.map(|weapon| return Marker::new(weapon, door.place())).into());
}

/// The points inside the shops where the script offers the range. It asks for
/// them in one command with arrays of `x`, `y` and `z`.
fn ranges(script: &Script) -> Vec<[f64; 3]>
{
    for call in script.named(RANGE_SCRIPT, &[&IS_NEAR_ON_FOOT]).iter().flatten()
    {
        if let Some(Argument::GlobalArray { size, .. }) = call.arguments.get(1)
        {
            return (0..*size).filter_map(|range| return script.array_point(call, 1, range)).collect();
        }
    }
    return Vec::new();
}

fn distance(left: [f64; 3], right: [f64; 3]) -> f64
{
    let squares = left.iter().zip(right).map(|(left, right)| return (left - right).powi(2));
    return squares.sum::<f64>().sqrt();
}

/// A box of the game's zone table. Zones overlap: a city holds neighbourhoods.
pub(crate) struct Zone
{
    pub(crate) name: String,
    pub(crate) lowest: [f64; 2],
    pub(crate) highest: [f64; 2],
    /// The text key of the name the game shows.
    pub(crate) text_key: String,
}

impl Zone
{
    /// A `zone` row: name, kind, the lowest `x`, `y` and `z`, the highest,
    /// level, text key.
    fn read(row: &[String]) -> Option<Self>
    {
        let number = |column: usize| return row.get(column)?.parse::<f64>().ok();
        return Some(Self {
            name: row.first()?.clone(),
            lowest: [number(2)?, number(3)?],
            highest: [number(5)?, number(6)?],
            text_key: row.get(9)?.clone(),
        });
    }

    pub(crate) fn is_around(&self, [x, y]: [f64; 2]) -> bool
    {
        let ([west, south], [east, north]) = (self.lowest, self.highest);
        return (west..=east).contains(&x) && (south..=north).contains(&y);
    }

    pub(crate) fn centre(&self) -> [f64; 2]
    {
        let [west, south] = self.lowest;
        let [east, north] = self.highest;
        return [f64::midpoint(west, east), f64::midpoint(south, north)];
    }
}

/// Every zone the game shows a name for.
pub(crate) fn zones(read: ReadFile<'_>) -> Result<Vec<Zone>, CodecError>
{
    let text = required(read, ZONE_FILE)?;
    return Ok(section_rows(&text, "zone").iter().filter_map(|row| return Zone::read(row)).collect());
}

/// The centre of every zone, under its name in small letters. The checklist
/// calls a gang territory by the name of its zone; the other zones are nobody's
/// item.
pub(super) fn zone_markers(read: ReadFile<'_>) -> Result<Vec<Marker>, CodecError>
{
    return Ok(zones(read)?
        .iter()
        .map(|zone| return Marker::new(zone.name.to_ascii_lowercase(), zone.centre()))
        .collect());
}
