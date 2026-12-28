//! The hoods as the city file draws them: a border seen from above, and the
//! height of the floor inside it. A hood can have more than one part, and four
//! parts lie under the streets.

use crate::prelude::*;

/// The file with the borders.
pub const CITY_FILE: &str = "sr2_city.city_pc";
/// The table that names the hoods.
pub const HOOD_TABLE: &str = "neighborhoods.xtbl";
/// The table that names the districts the hoods are in.
pub const DISTRICT_TABLE: &str = "districts.xtbl";

/// More corners than any border of the game has, fewer than would be read from
/// bytes that are no border.
const MOST_CORNERS: usize = 2000;
/// A place farther out than this, in metres, is not in the city.
const CITY_REACH: f32 = 10_000.0;
const CORNER_SIZE: usize = 12;

/// One part of a hood.
pub(super) struct HoodPart
{
    /// The hood's name in the table, not the one the player reads.
    pub(super) hood: String,
    pub(super) outline: Vec<[f64; 2]>,
    pub(super) floor: f64,
}

/// Every part the city file has of the hoods named, in the file's order.
pub(super) fn hood_parts(city: &[u8], hoods: &BTreeSet<&str>) -> Vec<HoodPart>
{
    // The file is large: one pass over it, not one for each name.
    let longest = hoods.iter().map(|name| return name.len()).max().unwrap_or(0);
    return (0..city.len())
        .filter_map(|offset| {
            let (name, corners_at) = name_at(city, offset, longest)?;
            let hood = hoods.get(name)?;
            let (outline, floor) = border(city, corners_at)?;
            return Some(HoodPart { hood: (*hood).to_string(), outline, floor });
        })
        .collect();
}

/// Whether a place is inside a border: a line from it along x then crosses the
/// border an odd number of times.
pub(crate) fn is_inside(corners: &[[f64; 2]], [x, z]: [f64; 2]) -> bool
{
    return crossings(corners, z).filter(|crossed| return x < *crossed).count() % 2 == 1;
}

/// Where the line along x at the height `z` of the map crosses the border.
pub(super) fn crossings(corners: &[[f64; 2]], z: f64) -> impl Iterator<Item = f64>
{
    let next = corners.iter().cycle().skip(1);
    return corners
        .iter()
        .zip(next)
        .filter(move |([_, from_z], [_, to_z])| return (*from_z > z) != (*to_z > z))
        .map(move |([from_x, from_z], [to_x, to_z])| {
            return from_x + (z - from_z) / (to_z - from_z) * (to_x - from_x);
        });
}

/// The name in a record that starts here, and where the number of corners
/// stands. A record is the length of the name with the zero that ends it, the
/// name, zeros up to a multiple of four bytes, the number of corners and three
/// numbers for each: x, height and z.
fn name_at(city: &[u8], offset: usize, longest: usize) -> Option<(&str, usize)>
{
    let name_start = offset.checked_add(4)?;
    let [length, 0, 0, 0] = city.get(offset..name_start)? else
    {
        return None;
    };
    let length = usize::from(*length).checked_sub(1).filter(|length| return (1..=longest).contains(length))?;
    let name_end = name_start.checked_add(length)?;
    let name = city.get(name_start..name_end)?;
    if city.get(name_end) != Some(&0) || !name.iter().all(u8::is_ascii_graphic)
    {
        return None;
    }
    return Some((str::from_utf8(name).ok()?, name_end.checked_add(1)?.checked_next_multiple_of(4)?));
}

/// The border whose number of corners stands at `count_at`, and its height,
/// which is the same all around.
fn border(city: &[u8], count_at: usize) -> Option<(Vec<[f64; 2]>, f64)>
{
    let corners_at = count_at.checked_add(4)?;
    let count = u32::from_le_bytes(city.get(count_at..corners_at)?.try_into().ok()?);
    let count = usize::try_from(count).ok().filter(|count| return (3..=MOST_CORNERS).contains(count))?;
    let end = corners_at.checked_add(count.checked_mul(CORNER_SIZE)?)?;
    let corners: Vec<[f64; 3]> =
        city.get(corners_at..end)?.as_chunks::<CORNER_SIZE>().0.iter().map(corner).collect::<Option<_>>()?;
    let [_, floor, _] = *corners.first()?;
    return Some((corners.iter().map(|[x, _, z]| return [*x, *z]).collect(), floor));
}

fn corner(bytes: &[u8; CORNER_SIZE]) -> Option<[f64; 3]>
{
    let [x, height, z] = bytes.as_chunks::<4>().0 else
    {
        return None;
    };
    let corner = [x, height, z].map(|number| return f32::from_le_bytes(*number));
    let is_in_reach = corner.iter().all(|number| return number.is_finite() && number.abs() <= CITY_REACH);
    return is_in_reach.then(|| return corner.map(f64::from));
}

/// Hood records as the city file has them, for the tests of what reads them.
#[cfg(test)]
pub(super) mod records
{
    /// Add a hood's record to a city file.
    pub(crate) fn add_record(city: &mut Vec<u8>, name: &str, floor: f32, corners: &[[f32; 2]])
    {
        city.extend(u32::try_from(name.len().saturating_add(1)).expect("a short name").to_le_bytes());
        city.extend(name.as_bytes());
        city.push(0);
        city.resize(city.len().next_multiple_of(4), 0);
        city.extend(u32::try_from(corners.len()).expect("few corners").to_le_bytes());
        for [x, z] in corners
        {
            for number in [*x, floor, *z]
            {
                city.extend(number.to_le_bytes());
            }
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::records::add_record;
    use super::*;

    #[test]
    fn a_hood_has_a_part_for_every_border_with_its_name()
    {
        let mut city = b"junk".to_vec();
        let square = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
        add_record(&mut city, "hood_a", 7.0, &square);
        add_record(&mut city, "hood_b", 7.0, &square);
        add_record(&mut city, "hood_a", -107.5, &square);
        let parts = hood_parts(&city, &BTreeSet::from(["hood_a", "hood_c"]));
        let parts: Vec<(&str, usize, f64)> =
            parts.iter().map(|part| return (part.hood.as_str(), part.outline.len(), part.floor)).collect();
        assert_eq!(parts, [("hood_a", 4, 7.0), ("hood_a", 4, -107.5)]);
    }
}
