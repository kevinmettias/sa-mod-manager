//! Where the territories are: the city file has the border of every hood.

use crate::prelude::*;
use super::cts::Navpoint;

pub const TERRITORY_CODEC: &str = "saints-row-2.territory-positions";
/// The file with the borders.
pub const CITY_FILE: &str = "sr2_city.city_pc";
/// The table that names the hoods.
pub const HOOD_TABLE: &str = "neighborhoods.xtbl";

/// More corners than any border of the game has, fewer than would be read from
/// bytes that are no border.
const MOST_CORNERS: usize = 2000;
/// A place farther out than this, in metres, is not in the city.
const CITY_REACH: f32 = 10_000.0;
const CORNER_SIZE: usize = 12;

/// The middle of every hood the table names and the city file has a border for.
#[must_use]
pub fn territory_places(city: &[u8], hoods: &[u8]) -> Vec<Navpoint>
{
    let hoods = String::from_utf8_lossy(hoods);
    let mut names: BTreeSet<&str> = hoods
        .split("<Name>")
        .skip(1)
        .filter_map(|rest| return Some(rest.split_once('<')?.0.trim()))
        .filter(|name| return !name.is_empty())
        .collect();
    // The file is large: one pass over it, not one for each name.
    let longest = names.iter().map(|name| return name.len()).max().unwrap_or(0);
    let mut places = Vec::new();
    for offset in 0..city.len()
    {
        let Some((name, corners_at)) = name_at(city, offset, longest) else
        {
            continue;
        };
        if names.contains(name)
            && let Some(position) = border(city, corners_at).and_then(|corners| return middle(&corners))
        {
            names.remove(name);
            places.push(Navpoint { name: name.to_string(), position });
        }
    }
    places.sort_by(|left, right| return left.name.cmp(&right.name));
    return places;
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

/// The corners of the border whose number of corners stands at `count_at`.
fn border(city: &[u8], count_at: usize) -> Option<Vec<[f64; 2]>>
{
    let corners_at = count_at.checked_add(4)?;
    let count = u32::from_le_bytes(city.get(count_at..corners_at)?.try_into().ok()?);
    let count = usize::try_from(count).ok().filter(|count| return (3..=MOST_CORNERS).contains(count))?;
    let end = corners_at.checked_add(count.checked_mul(CORNER_SIZE)?)?;
    return city.get(corners_at..end)?.as_chunks::<CORNER_SIZE>().0.iter().map(corner).collect();
}

fn corner(bytes: &[u8; CORNER_SIZE]) -> Option<[f64; 2]>
{
    let [x, _, z] = bytes.as_chunks::<4>().0 else
    {
        return None;
    };
    let corner = [f32::from_le_bytes(*x), f32::from_le_bytes(*z)];
    let is_in_reach = corner.iter().all(|number| return number.is_finite() && number.abs() <= CITY_REACH);
    return is_in_reach.then(|| return corner.map(f64::from));
}

/// The centre of the area inside a border.
fn middle(corners: &[[f64; 2]]) -> Option<[f64; 2]>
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
    return middle.iter().all(|number| return number.is_finite()).then_some(middle);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Add a hood's record to a city file.
    fn add_record(city: &mut Vec<u8>, name: &str, corners: &[[f32; 2]])
    {
        city.extend(u32::try_from(name.len().saturating_add(1)).expect("a short name").to_le_bytes());
        city.extend(name.as_bytes());
        city.push(0);
        city.resize(city.len().next_multiple_of(4), 0);
        city.extend(u32::try_from(corners.len()).expect("few corners").to_le_bytes());
        for [x, z] in corners
        {
            for number in [*x, -50.0, *z]
            {
                city.extend(number.to_le_bytes());
            }
        }
    }

    fn record(name: &str, corners: &[[f32; 2]]) -> Vec<u8>
    {
        let mut city = Vec::new();
        add_record(&mut city, name, corners);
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
            add_record(&mut city, "hood_a", &[[0.0, 0.0], [10.0, 0.0], [10.0, 20.0], [0.0, 20.0]]);
            // A name without its border, as other parts of the file have them.
            city.extend(b"hood_b\0");
            add_record(&mut city, "hood_b", &[[0.0, 0.0], [-6.0, 0.0], [0.0, -6.0]]);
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
