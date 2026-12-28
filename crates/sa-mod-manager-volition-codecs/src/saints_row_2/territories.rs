//! Where the territories are: the borders of their hoods, and the middle of each.

use crate::prelude::*;
use super::areas::{BELOW_THE_STREETS, NamedOutline};
use super::cts::Navpoint;
use super::hood_parts::{HoodPart, crossings, hood_parts, is_inside};

pub const TERRITORY_CODEC: &str = "saints-row-2.territory-positions";
pub const TERRITORY_AREA_CODEC: &str = "saints-row-2.territory-areas";

/// The middle of every hood the table names and the city file has a border for.
#[must_use]
pub fn territory_places(city: &[u8], hoods: &[u8]) -> Vec<Navpoint>
{
    return middles(&named_parts(city, hoods));
}

/// The border of every hood by its name in the table. The four under the streets
/// are left out: on a flat map they would cover the hoods above them.
#[must_use]
pub fn territory_areas(city: &[u8], hoods: &[u8]) -> Vec<NamedOutline>
{
    return named_parts(city, hoods)
        .into_iter()
        .filter(|part| return part.floor > BELOW_THE_STREETS)
        .map(|part| return NamedOutline { name: part.hood, region: None, outline: part.outline })
        .collect();
}

fn named_parts(city: &[u8], hoods: &[u8]) -> Vec<HoodPart>
{
    let hoods = String::from_utf8_lossy(hoods);
    let names: BTreeSet<&str> = hoods
        .split("<Name>")
        .skip(1)
        .filter_map(|rest| return Some(rest.split_once('<')?.0.trim()))
        .filter(|name| return !name.is_empty())
        .collect();
    return hood_parts(city, &names);
}

/// The middle of each hood's first part.
pub(super) fn middles(parts: &[HoodPart]) -> Vec<Navpoint>
{
    let mut places: BTreeMap<String, Navpoint> = BTreeMap::new();
    for part in parts
    {
        if let Some(position) = middle(&part.outline)
        {
            // A second part of the same hood lies under the first.
            places
                .entry(part.hood.clone())
                .or_insert_with(|| return Navpoint { name: part.hood.clone(), position, height: part.floor });
        }
    }
    return places.into_values().collect();
}

/// The centre of the area inside a border.
pub(crate) fn middle(corners: &[[f64; 2]]) -> Option<[f64; 2]>
{
    let next = corners.iter().cycle().skip(1);
    let mut area = 0.0;
    let mut sum = [0.0, 0.0];
    for ([x, z], [next_x, next_z]) in corners.iter().zip(next)
    {
        let twice = x * next_z - next_x * z;
        area += twice;
        let [sum_x, sum_z] = &mut sum;
        *sum_x += (x + next_x) * twice;
        *sum_z += (z + next_z) * twice;
    }
    let middle = sum.map(|sum| return sum / (3.0 * area));
    if !middle.iter().all(|number| return number.is_finite())
    {
        return None;
    }
    return if is_inside(corners, middle) { Some(middle) } else { widest_stretch(corners, middle) };
}

/// The middle of the widest stretch of the hood on the line along x through
/// `middle`, for a hood that bends around its own middle.
fn widest_stretch(corners: &[[f64; 2]], [_, z]: [f64; 2]) -> Option<[f64; 2]>
{
    let mut crossed: Vec<f64> = crossings(corners, z).collect();
    crossed.sort_by(f64::total_cmp);
    return crossed
        .as_chunks::<2>()
        .0
        .iter()
        .max_by(|[from, to], [other_from, other_to]| return (to - from).total_cmp(&(other_to - other_from)))
        .map(|[from, to]| return [f64::midpoint(*from, *to), z]);
}

#[cfg(test)]
mod tests
{
    use super::super::hood_parts::records::add_record;
    use super::*;

    const FLOOR: f32 = -50.0;

    fn record(name: &str, corners: &[[f32; 2]]) -> Vec<u8>
    {
        let mut city = Vec::new();
        add_record(&mut city, name, FLOOR, corners);
        return city;
    }

    #[test]
    fn a_territory_is_marked_in_the_middle_of_its_border()
    {
        let hoods = b"<root><Neighborhood><Name>hood_a</Name></Neighborhood>\
<Neighborhood><Name> hood_b </Name></Neighborhood><Neighborhood><Name>hood_c</Name></Neighborhood></root>";
        for before in 0..4
        {
            let mut city = vec![0xEE; before];
            add_record(&mut city, "hood_a", FLOOR, &[[0.0, 0.0], [10.0, 0.0], [10.0, 20.0], [0.0, 20.0]]);
            // A name without its border, as other parts of the file have them.
            city.extend(b"hood_b\0");
            add_record(&mut city, "hood_b", FLOOR, &[[0.0, 0.0], [-6.0, 0.0], [0.0, -6.0]]);
            let places = territory_places(&city, hoods);
            let places: Vec<(&str, [i64; 2])> = places
                .iter()
                // cast: allow the made-up middles are whole numbers
                .map(|place| return (place.name.as_str(), place.position.map(|number| return number.round() as i64)))
                .collect();
            assert_eq!(places, [("hood_a", [5, 10]), ("hood_b", [-2, -2])], "{before} bytes before");
        }
    }

    #[test]
    fn a_territory_under_the_streets_has_a_place_and_no_outline()
    {
        let corners = [[0.0, 0.0], [10.0, 0.0], [10.0, 20.0], [0.0, 20.0]];
        let mut city = record("street", &corners);
        add_record(&mut city, "cavern", -110.0, &corners);
        let hoods = b"<Name>street</Name><Name>cavern</Name>";
        let areas = territory_areas(&city, hoods);
        let names: Vec<&str> = areas.iter().map(|area| return area.name.as_str()).collect();
        assert_eq!(names, ["street"]);
        assert_eq!(territory_places(&city, hoods).len(), 2);
    }

    #[test]
    fn a_hood_that_bends_around_its_middle_is_marked_on_its_widest_side()
    {
        // The letter U on its side: open at the left, with a thick back.
        let around: [[f32; 2]; 8] =
            [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 9.0], [7.0, 9.0], [7.0, 1.0], [0.0, 1.0]];
        let hood = record("hood_a", &around);
        let places = territory_places(&hood, b"<Name>hood_a</Name>");
        let [place] = places.as_slice() else
        {
            panic!("one hood gives one place");
        };
        assert!((place.position[0] - 8.5).abs() < 1e-6 && (place.position[1] - 5.0).abs() < 1e-6, "{:?}", place.position);
    }

    #[test]
    fn bytes_that_are_no_border_give_no_place()
    {
        let hoods = b"<Name>hood_a</Name>";
        let flat = record("hood_a", &[[1.0, 1.0], [2.0, 2.0], [3.0, 3.0]]);
        let far = record("hood_a", &[[0.0, 0.0], [9.0e9, 0.0], [0.0, 9.0e9]]);
        let mut cut = record("hood_a", &[[0.0, 0.0], [9.0, 0.0], [0.0, 9.0]]);
        cut.pop();
        for city in [flat, far, cut, Vec::new()]
        {
            assert!(territory_places(&city, hoods).is_empty());
        }
    }
}
