//! Where San Andreas sends the police: the parts of the map that the story has
//! not opened yet, and the military zones. Sources and checks:
//! `docs/formats/gta-sa-progress.md`, "Closed areas".

use crate::areas::MapArea;
use crate::positions::{ReadFile, placement_rows, placement_sources};
use crate::{CodecError, read_u32};

/// The program of the game, by the names its editions and patches give it.
const PROGRAMS: [&str; 3] = ["gta_sa.exe", "gta-sa.exe", "gta-sa-steam.exe"];

/// How far the map reaches from its middle.
const EDGE: f32 = 3000.0;

/// A corner of an outline in the program: three numbers, the last one unused.
const CORNER_BYTES: usize = 12;
const WORD_BYTES: usize = 4;

/// An outline crosses the land from one edge of the map to another, by at least
/// so many corners. Other tables of the program hold the map's corners too.
const LEAST_INNER_CORNERS: usize = 3;
const MOST_CORNERS: usize = 64;

/// The two outlines, by the corner of the map that they end in.
const OUTLINES: [(&str, [f32; 2]); 2] = [("San Fierro", [-EDGE, -EDGE]), ("Las Venturas", [EDGE, EDGE])];

const MILITARY_ZONE: &str = "Military zone";
/// The flag of a zone in which the player is hunted at once.
const MILITARY_FLAG: u32 = 0x1000;

/// The install files the closed areas come from.
///
/// # Errors
///
/// When the game's list of map files is missing.
pub fn closed_area_sources(read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    let (program, _) = program(read)?;
    let mut sources = vec![program.to_string()];
    sources.extend(placement_sources(read)?);
    return Ok(sources);
}

/// The program that [`unopened_parts`] reads, if the install has one.
pub(crate) fn program_file(read: ReadFile<'_>) -> Option<&'static str>
{
    return program(read).ok().map(|(name, _)| return name);
}

/// The two parts of the map that open with the story, and every military zone.
///
/// # Errors
///
/// When a file is missing, or the program has no such outline.
pub fn closed_areas(read: ReadFile<'_>) -> Result<Vec<MapArea>, CodecError>
{
    let mut areas = unopened_parts(read)?;
    areas.extend(military_zones(read)?);
    return Ok(areas);
}

/// The two parts of the map that open with the story, in the order they open.
pub(crate) fn unopened_parts(read: ReadFile<'_>) -> Result<Vec<MapArea>, CodecError>
{
    let (name, bytes) = program(read)?;
    let mut areas = Vec::new();
    for (area, corner) in OUTLINES
    {
        let outline = outline_ending_in(&bytes, corner)
            .ok_or_else(|| return CodecError::new(format!("`{name}` has no outline of the closed part `{area}`")))?;
        areas.push(MapArea { name: area.to_string(), region: None, outline });
    }
    return Ok(areas);
}

/// The bases that stay guarded to the end.
pub(crate) fn military_zones(read: ReadFile<'_>) -> Result<Vec<MapArea>, CodecError>
{
    let zones = placement_rows(read, "cull")?;
    return Ok(zones.iter().filter_map(|row| return military_zone(row)).collect());
}

fn program(read: ReadFile<'_>) -> Result<(&'static str, Vec<u8>), CodecError>
{
    let found = PROGRAMS.into_iter().find_map(|name| return read(name).map(|bytes| return (name, bytes)));
    return found.ok_or_else(|| return CodecError::new(format!("the game folder has none of `{}`", PROGRAMS.join("`, `"))));
}

/// The outline whose last corner is this corner of the map. It is read
/// backwards: the corners on the edge of the map, those across the land, and the
/// first one, which is on the edge again.
fn outline_ending_in(program: &[u8], [x, y]: [f32; 2]) -> Option<Vec<[f64; 2]>>
{
    // A program keeps its numbers at whole words. A module may do only so much
    // work, so the loop over the whole program looks for one word and no more.
    let words = program.as_chunks::<WORD_BYTES>().0;
    let first = x.to_le_bytes();
    let starts: Vec<usize> =
        words.iter().enumerate().filter(|(_, word)| return **word == first).map(|(index, _)| return index).collect();
    let is_at = |index: usize, number: f32| return words.get(index) == Some(&number.to_le_bytes());
    let mut ends = starts.into_iter().filter(|index| {
        return is_at(index.saturating_add(1), y) && is_at(index.saturating_add(2), 0.0);
    });
    return ends.find_map(|index| return outline_before(program, index.checked_mul(WORD_BYTES)?));
}

fn outline_before(program: &[u8], last: usize) -> Option<Vec<[f64; 2]>>
{
    let mut corners = Vec::new();
    let mut inner = 0usize;
    for index in 0..MOST_CORNERS
    {
        let corner = corner_at(program, last.checked_sub(index.checked_mul(CORNER_BYTES)?)?)?;
        let is_on_edge = corner.iter().any(|side| return side.abs() >= f64::from(EDGE));
        corners.push(corner);
        if is_on_edge && inner > 0
        {
            corners.reverse();
            return (inner >= LEAST_INNER_CORNERS).then_some(corners);
        }
        inner = if is_on_edge { 0 } else { inner.saturating_add(1) };
    }
    return None;
}

fn corner_at(program: &[u8], offset: usize) -> Option<[f64; 2]>
{
    let number = |index: usize| {
        let bits = read_u32(program, offset.checked_add(index.checked_mul(4)?)?)?;
        return Some(f32::from_bits(bits)).filter(|number| return number.is_finite() && number.abs() <= EDGE);
    };
    let (x, y) = (number(0)?, number(1)?);
    let is_flat = number(2)?.to_bits() == 0;
    return is_flat.then_some([f64::from(x), f64::from(y)]);
}

/// A `cull` row: the middle (3), the half side along the map with its lean (2)
/// and lowest height, the half side across it (2) and greatest height, flags.
fn military_zone(row: &[String]) -> Option<MapArea>
{
    let number = |index: usize| return row.get(index)?.parse::<f64>().ok();
    let flags: u32 = row.get(9)?.parse().ok()?;
    if flags & MILITARY_FLAG == 0
    {
        return None;
    }
    let (x, y) = (number(0)?, number(1)?);
    let (along_x, along_y, across_x, across_y) = (number(3)?, number(4)?, number(6)?, number(7)?);
    let corner = |along: f64, across: f64| {
        return [x + along * along_x + across * across_x, y + along * along_y + across * across_y];
    };
    return Some(MapArea {
        region: None,
        name: MILITARY_ZONE.to_string(),
        outline: vec![corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0)],
    });
}

#[cfg(test)]
mod tests;
