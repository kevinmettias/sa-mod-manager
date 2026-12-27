//! The neighbourhoods of Liberty City and the names the game shows for them.
//!
//! `info.zon` lists boxes, one a line: name, type, two opposite corners, level
//! and the label of the text to show. A neighbourhood takes several boxes.

use crate::{CodecError, FileSource};

use super::effective_path;
use super::game_text::TextTable;
use super::script_places::Point;

const ZONES: &str = "common/data/info.zon";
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
    label: &'a str,
}

impl<'a> Zone<'a>
{
    /// None for a line that is no zone: the first and the last one, a comment.
    fn from_line(line: &'a str) -> Option<Self>
    {
        let parts: Vec<&str> = line.split(',').map(str::trim).collect();
        let [_, _, x1, y1, z1, x2, y2, z2, _, label] = parts.as_slice() else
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
        return Some(Self { corners, label: *label });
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

/// The files the areas are read from, relative to the install root.
pub fn area_sources<S: FileSource>(source: &S) -> Result<Vec<String>, CodecError>
{
    return [ZONES, TEXTS]
        .into_iter()
        .map(|path| {
            return effective_path(source, path)?
                .ok_or_else(|| return CodecError::new(format!("`{path}` is missing")));
        })
        .collect();
}

/// Every neighbourhood with a name, box by box. The two episodes play in the
/// same city and have no names of their own.
pub fn areas<S: FileSource>(source: &S) -> Result<Vec<Area>, CodecError>
{
    let paths = area_sources(source)?;
    let [zones, texts] = paths.as_slice() else
    {
        return Err(CodecError::new("the zone file or the text file is missing"));
    };
    let length = source.file_len(zones)?.and_then(|length| return usize::try_from(length).ok());
    let listed = source.read_range(zones, 0, length.unwrap_or(0))?;
    let listed = String::from_utf8_lossy(&listed);
    let table = TextTable::open(source, texts, TEXT_TABLE)?;
    let found: Vec<Area> = listed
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
    return Ok(found);
}
