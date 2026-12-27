//! The districts of San Andreas, named as the game shows them: its navigation
//! zones (`data/info.zon`) with the names of its text file. Facts and checks:
//! `docs/formats/gta-sa-progress.md`, "Areas".

use crate::CodecError;
use crate::positions::{ReadFile, Zone, ZONE_FILE, required, zones};
use crate::text_file::{TEXT_FILE, TextFile};

/// One district, or one part of a district in several boxes.
#[derive(Clone, Debug, PartialEq)]
pub struct MapArea
{
    pub name: String,
    /// The city a neighbourhood is in.
    pub region: Option<String>,
    pub outline: Vec<[f64; 2]>,
}

impl MapArea
{
    /// Whether a place is inside the outline: a line from it to the east then
    /// crosses the outline an odd number of times.
    pub(crate) fn is_around(&self, [x, y]: [f64; 2]) -> bool
    {
        let next_corners = self.outline.iter().cycle().skip(1);
        let crossings = self.outline.iter().zip(next_corners).filter(|([from_x, from_y], [to_x, to_y])| {
            let is_level_with = (*from_y > y) != (*to_y > y);
            return is_level_with && x < from_x + (y - from_y) / (to_y - from_y) * (to_x - from_x);
        });
        return !crossings.count().is_multiple_of(2);
    }
}

/// The install files the districts come from.
pub fn area_sources() -> Vec<String>
{
    return vec![ZONE_FILE.to_string(), TEXT_FILE.to_string()];
}

/// The zones of the three cities. Their boxes reach far out to sea and into the
/// country, so a city is said to be made of its neighbourhoods. A county is more
/// than the few places with a name in it, and stays the box the game has.
const CITIES: [&str; 3] = ["LA", "SF", "VE"];

/// Every district. A city and the neighbourhoods in it overlap; the smaller
/// box is the one the game names.
pub fn map_areas(read: ReadFile<'_>) -> Result<Vec<MapArea>, CodecError>
{
    let text = required(read, TEXT_FILE)?;
    let text = TextFile::read(&text)?;
    let zones = zones(read)?;
    let city_of = |inner: &Zone| {
        let city = zones.iter().find(|zone| return CITIES.contains(&zone.name.as_str()) && zone.is_around(inner.centre()))?;
        return (city.name != inner.name).then(|| return text.text(&city.text_key)).flatten();
    };
    let areas: Vec<MapArea> = zones
        .iter()
        .filter_map(|zone| {
            let name = text.text(&zone.text_key)?;
            return Some(MapArea { name, region: city_of(zone), outline: outline(zone) });
        })
        .filter(|area| return !area.name.trim().is_empty())
        .collect();
    if areas.is_empty()
    {
        return Err(CodecError::new(format!("`{TEXT_FILE}` names no zone of `{ZONE_FILE}`")));
    }
    return Ok(areas);
}

/// The install file the gang territories come from.
pub fn territory_sources() -> Vec<String>
{
    return vec![ZONE_FILE.to_string()];
}

/// Every zone under its own name in small letters, which is what the checklist
/// calls a gang territory; the other zones are nobody's item.
pub fn territory_areas(read: ReadFile<'_>) -> Result<Vec<MapArea>, CodecError>
{
    let named = |zone: &Zone| return MapArea { name: zone.name.to_ascii_lowercase(), region: None, outline: outline(zone) };
    return Ok(zones(read)?.iter().map(named).collect());
}

fn outline(zone: &Zone) -> Vec<[f64; 2]>
{
    let [west, south] = zone.lowest;
    let [east, north] = zone.highest;
    return vec![[west, south], [east, south], [east, north], [west, north]];
}

#[cfg(test)]
mod tests;
