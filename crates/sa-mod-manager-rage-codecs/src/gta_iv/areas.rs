//! The neighbourhoods of Liberty City and the names the game shows for them.
//!
//! `info.zon` lists boxes, one a line: name, type, two opposite corners, level
//! and the label of the text to show. A neighbourhood takes several boxes.
//! `map.zon` has the boroughs in the same way, told apart by their level.

use crate::{CodecError, FileSource};

use super::effective_path;
use super::game_text::TextTable;
use super::script_places::Point;

const ZONES: &str = "common/data/info.zon";
const BOROUGHS: &str = "common/data/map.zon";
/// The boroughs by their level, of which the first is two boroughs. The labels
/// of the file have no text in the game, so the names are written here.
const BOROUGH_NAMES: [&str; 4] = ["Broker and Dukes", "Bohan", "Algonquin", "Alderney"];
const TEXTS: &str = "common/text/american.gxt";
/// The table of the texts that are always loaded, which holds the zone names.
const TEXT_TABLE: &str = "MAIN";
/// A box wholly under this height is a tunnel under a river. On a map seen from
/// above it would hide the neighbourhood over it.
const SEA_LEVEL: f64 = 0.0;

/// One box of a neighbourhood, seen from above.
#[derive(Clone, Debug, PartialEq)]
pub struct Area
{
    pub name: String,
    pub outline: [Point; 4],
}

/// A line of the zone file.
struct Zone<'a>
{
    corners: [[f64; 3]; 2],
    level: &'a str,
    label: &'a str,
}

impl<'a> Zone<'a>
{
    /// None for a line that is no zone: the first and the last one, a comment.
    fn from_line(line: &'a str) -> Option<Self>
    {
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        let [_, _, x1, y1, z1, x2, y2, z2, level, label] = parts.as_slice() else
        {
            return None;
        };
        let number = |text: &str| {
            return text.parse::<f64>().ok().filter(|value| return value.is_finite());
        };
        let corners = [
            [number(x1)?, number(y1)?, number(z1)?],
            [number(x2)?, number(y2)?, number(z2)?],
        ];
        return Some(Self { corners, level: *level, label: *label });
    }

    fn reaches_the_surface(&self) -> bool
    {
        let [[_, _, one], [_, _, other]] = self.corners;
        return one.max(other) >= SEA_LEVEL;
    }

    fn outline(&self) -> [Point; 4]
    {
        let [[x1, y1, _], [x2, y2, _]] = self.corners;
        return [[x1, y1], [x2, y1], [x2, y2], [x1, y2]];
    }
}

/// The files the areas are read from, relative to the install root: the zones,
/// their texts, and the boroughs where the file is there.
pub fn area_sources<S: FileSource>(source: &S) -> Result<Vec<String>, CodecError>
{
    let needed = [ZONES, TEXTS].into_iter().map(|path| {
        return effective_path(source, path)?.ok_or_else(|| return CodecError::new(format!("`{path}` is missing")));
    });
    let mut paths = needed.collect::<Result<Vec<String>, CodecError>>()?;
    paths.extend(effective_path(source, BOROUGHS)?);
    return Ok(paths);
}

fn read_text<S: FileSource>(source: &S, path: &str) -> Result<String, CodecError>
{
    let length = source.file_len(path)?.and_then(|length| return usize::try_from(length).ok());
    let bytes = source.read_range(path, 0, length.unwrap_or(0))?;
    return Ok(String::from_utf8_lossy(&bytes).into_owned());
}

/// The boroughs, box by box.
fn boroughs(listed: &str) -> Vec<Area>
{
    let named = listed.lines().filter_map(Zone::from_line).filter_map(|zone| {
        let name = BOROUGH_NAMES.get(zone.level.parse::<usize>().ok()?)?;
        return Some(Area { name: (*name).to_string(), outline: zone.outline() });
    });
    return named.collect();
}

/// Every neighbourhood with a name, box by box, and after them the boroughs. The
/// two episodes play in the same city and have no names of their own.
pub fn areas<S: FileSource>(source: &S) -> Result<Vec<Area>, CodecError>
{
    let paths = area_sources(source)?;
    let [zones, texts, others @ ..] = paths.as_slice() else
    {
        return Err(CodecError::new("the zone file or the text file is missing"));
    };
    let listed = read_text(source, zones)?;
    let table = TextTable::open(source, texts, TEXT_TABLE)?;
    let mut found: Vec<Area> = listed
        .lines()
        .filter_map(Zone::from_line)
        .filter(Zone::reaches_the_surface)
        .filter_map(|zone| {
            return Some(Area { name: table.text(zone.label)?, outline: zone.outline() });
        })
        .collect();
    if found.is_empty()
    {
        return Err(CodecError::new(format!("`{zones}` lists no zone that `{texts}` names")));
    }
    for path in others
    {
        found.extend(boroughs(&read_text(source, path)?));
    }
    return Ok(found);
}
