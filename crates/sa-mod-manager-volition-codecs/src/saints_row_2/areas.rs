//! The hoods as the districts of the map, and the district of the city each is
//! in, by the names the game shows.

use crate::prelude::*;
use super::cts::Navpoint;
use super::hood_parts::{HoodPart, hood_parts, is_inside};
use super::start_places::element;
use super::string_table::shown_text;
use super::territories::middles;

pub const AREA_CODEC: &str = "saints-row-2.areas";

/// The streets lie above this height everywhere. The caverns, the mall, the old
/// town and the base under the city have their floors at -100 and below.
pub(super) const BELOW_THE_STREETS: f64 = -60.0;
/// Half a side of the box drawn around a place under the streets, in metres.
const BOX_REACH: f64 = 1.0;

/// A named polygon of the map.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedOutline
{
    pub name: String,
    /// The district of the city that a hood is in.
    pub region: Option<String>,
    pub outline: Vec<[f64; 2]>,
}

/// The files that say where the hoods are and what the game calls them.
#[derive(Clone, Copy, Debug)]
pub struct HoodFiles<'files>
{
    pub city: &'files [u8],
    pub hoods: &'files [u8],
    pub districts: &'files [u8],
    pub texts: &'files [u8],
}

/// What the player reads for a hood: its name and that of its district.
struct ShownHood
{
    name: String,
    district: Option<String>,
}

/// The text a row of a table shows, unless it is empty.
fn shown_name(row: &str, texts: &[u8]) -> Option<String>
{
    let text = shown_text(texts, &element(row, "DisplayName")?)?.trim().to_string();
    return (!text.is_empty()).then_some(text);
}

/// The outline of every hood with a name. The map is flat, and four hoods lie
/// under others: those are named only at the `places` that are in them and at
/// their own markers, with a small box around each.
#[must_use]
pub fn map_areas(files: HoodFiles<'_>, places: &[Navpoint]) -> Vec<NamedOutline>
{
    let table = String::from_utf8_lossy(files.districts);
    let districts: BTreeMap<String, String> = table
        .split("<District>")
        .skip(1)
        .filter_map(|row| return Some((element(row, "Name")?, shown_name(row, files.texts)?)))
        .collect();
    let table = String::from_utf8_lossy(files.hoods);
    let shown: BTreeMap<String, ShownHood> = table
        .split("<Neighborhood>")
        .skip(1)
        .filter_map(|row| {
            let district = element(row, "District").and_then(|district| return districts.get(&district).cloned());
            return Some((element(row, "Name")?, ShownHood { name: shown_name(row, files.texts)?, district }));
        })
        .collect();
    let parts = hood_parts(files.city, &shown.keys().map(String::as_str).collect());
    let named = |part: &HoodPart, outline: Vec<[f64; 2]>| {
        let hood = shown.get(&part.hood)?;
        return Some(NamedOutline { name: hood.name.clone(), region: hood.district.clone(), outline });
    };
    let streets = parts
        .iter()
        .filter(|part| return part.floor > BELOW_THE_STREETS)
        .filter_map(|part| return named(part, part.outline.clone()));
    let middles = middles(&parts);
    let below = places.iter().chain(&middles).filter_map(|place| {
        let part = part_at(&parts, place).filter(|part| return part.floor <= BELOW_THE_STREETS)?;
        return named(part, box_around(place.position));
    });
    return streets.chain(below).collect();
}

/// The part a place is in: of those around it, the one with the highest floor
/// that is not above the place.
fn part_at<'parts>(parts: &'parts [HoodPart], place: &Navpoint) -> Option<&'parts HoodPart>
{
    return parts
        .iter()
        .filter(|part| return part.floor <= place.height && is_inside(&part.outline, place.position))
        .max_by(|left, right| return left.floor.total_cmp(&right.floor));
}

fn box_around([x, z]: [f64; 2]) -> Vec<[f64; 2]>
{
    return vec![
        [x - BOX_REACH, z - BOX_REACH],
        [x + BOX_REACH, z - BOX_REACH],
        [x + BOX_REACH, z + BOX_REACH],
        [x - BOX_REACH, z + BOX_REACH],
    ];
}

#[cfg(test)]
mod tests
{
    use super::super::hood_parts::records::add_record;
    use super::super::string_table::tables::string_table;
    use super::*;

    const HOODS: &[u8] = b"<root><Table>\r\n<Neighborhood>\r\n<Name>hill</Name><DisplayName>HOOD_HILL</DisplayName></Neighborhood>\
<Neighborhood><Name>mall</Name><District>Below</District><DisplayName>HOOD_MALL</DisplayName></Neighborhood>\
<Neighborhood><Name>sea</Name><DisplayName>HOOD_NONE</DisplayName></Neighborhood>\
<Neighborhood><Name>gone</Name><DisplayName>HOOD_GONE</DisplayName></Neighborhood></Table></root>";
    const DISTRICTS: &[u8] = b"<root><Table>\r\n<District>\r\n<Name>Below</Name><DisplayName>DISTRICT_BELOW</DisplayName></District>\
<District><Name>Ocean</Name><DisplayName>HOOD_NONE</DisplayName></District></Table></root>";
    const HILL: [[f32; 2]; 4] = [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];

    fn city() -> Vec<u8>
    {
        let mut city = Vec::new();
        add_record(&mut city, "hill", 7.0, &HILL);
        add_record(&mut city, "mall", -101.0, &[[10.0, 10.0], [50.0, 10.0], [50.0, 50.0], [10.0, 50.0]]);
        add_record(&mut city, "sea", -10.0, &[[-900.0, 0.0], [0.0, 0.0], [0.0, 900.0]]);
        return city;
    }

    fn areas(places: &[Navpoint]) -> Vec<NamedOutline>
    {
        let texts =
            string_table(&[("HOOD_HILL", "Nob Hill"), ("HOOD_MALL", "The Mall"), ("HOOD_NONE", ""), ("DISTRICT_BELOW", "Underground")]);
        return map_areas(HoodFiles { city: &city(), hoods: HOODS, districts: DISTRICTS, texts: &texts }, places);
    }

    fn hill() -> NamedOutline
    {
        return NamedOutline { name: "Nob Hill".to_string(), region: None, outline: HILL.map(|corner| return corner.map(f64::from)).to_vec() };
    }

    /// The mall is under the hill, so only a box says where it is.
    fn mall_at(middle: f64) -> NamedOutline
    {
        let (low, high) = (middle - BOX_REACH, middle + BOX_REACH);
        let outline = vec![[low, low], [high, low], [high, high], [low, high]];
        return NamedOutline { name: "The Mall".to_string(), region: Some("Underground".to_string()), outline };
    }

    #[test]
    fn hoods_get_the_names_the_game_shows()
    {
        assert_eq!(areas(&[]), [hill(), mall_at(30.0)], "the sea has no name, and the last hood no border");
    }

    #[test]
    fn a_place_under_the_streets_is_named_after_the_hood_it_is_in()
    {
        let place = |position: [f64; 2], height: f64| {
            return Navpoint { name: "place".to_string(), position, height };
        };
        let in_the_mall = place([20.0, 20.0], -8.0);
        let above_it = place([30.0, 30.0], 26.0);
        let beside_it = place([90.0, 90.0], -8.0);
        assert_eq!(areas(&[in_the_mall, above_it, beside_it]), [hill(), mall_at(20.0), mall_at(30.0)]);
    }
}
