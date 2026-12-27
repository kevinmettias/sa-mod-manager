//! Which district a place is in: the smallest named outline around it.

use super::NamedArea;

/// The districts of one game, ready to be asked. The smallest come first, so
/// that a neighbourhood goes before the city around it.
#[derive(Debug, Default)]
pub(crate) struct Districts
{
    outlines: Vec<Outline>,
}

#[derive(Debug)]
struct Outline
{
    name: String,
    corners: Vec<[f64; 2]>,
    /// Twice the surface; only compared.
    size: f64,
}

/// Where the name of a district is written on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct DistrictPlace
{
    pub name: String,
    /// The middle of the box around its largest outline, and the box's sides.
    pub middle: [f64; 2],
    pub sides: [f64; 2],
}

impl Districts
{
    /// Every district once, the largest first. One of several parts is written
    /// on its largest.
    pub(super) fn places(&self) -> Vec<DistrictPlace>
    {
        let mut places: Vec<DistrictPlace> = Vec::new();
        for outline in self.outlines.iter().rev()
        {
            if places.iter().any(|place| return place.name == outline.name)
            {
                continue;
            }
            let start = ([f64::MAX; 2], [f64::MIN; 2]);
            let (low, high) = outline.corners.iter().fold(start, |([left, bottom], [right, top]), [x, y]| {
                return ([left.min(*x), bottom.min(*y)], [right.max(*x), top.max(*y)]);
            });
            let ([left, bottom], [right, top]) = (low, high);
            if right < left
            {
                continue;
            }
            places.push(DistrictPlace {
                name: outline.name.clone(),
                middle: [(left + right) / 2.0, (bottom + top) / 2.0],
                sides: [right - left, top - bottom],
            });
        }
        return places;
    }

    pub(super) fn new(areas: Vec<NamedArea>) -> Self
    {
        let mut outlines: Vec<Outline> = areas
            .into_iter()
            .map(|area| {
                let size = double_surface(&area.outline);
                return Outline { name: area.name, corners: area.outline, size };
            })
            .collect();
        outlines.sort_by(|left, right| return left.size.total_cmp(&right.size));
        return Self { outlines };
    }

    /// The name of the district a place is in; none for a place outside all.
    pub(super) fn name_at(&self, place: [f64; 2]) -> Option<&str>
    {
        return self
            .outlines
            .iter()
            .find(|outline| return is_inside(&outline.corners, place))
            .map(|outline| return outline.name.as_str());
    }
}

/// Every side of a polygon, the closing one included.
fn sides(corners: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_
{
    return corners.iter().copied().zip(corners.iter().copied().cycle().skip(1));
}

fn double_surface(corners: &[[f64; 2]]) -> f64
{
    return sides(corners)
        .map(|([from_x, from_y], [to_x, to_y])| return from_x * to_y - to_x * from_y)
        .sum::<f64>()
        .abs();
}

/// Whether a line from the place to the right leaves the polygon: it then
/// crosses an odd number of sides.
pub(super) fn is_inside(corners: &[[f64; 2]], [x, y]: [f64; 2]) -> bool
{
    let crossed = sides(corners)
        .filter(|([from_x, from_y], [to_x, to_y])| {
            if (*from_y > y) == (*to_y > y)
            {
                return false;
            }
            let along = (y - from_y) / (to_y - from_y);
            return x < from_x + along * (to_x - from_x);
        })
        .count();
    return crossed % 2 == 1;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn area(name: &str, outline: &[[f64; 2]]) -> NamedArea
    {
        return NamedArea { name: name.to_string(), outline: outline.to_vec() };
    }

    #[test]
    fn a_place_is_in_the_smallest_district_around_it()
    {
        let districts = Districts::new(vec![
            area("City", &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]),
            area("Harbour", &[[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]]),
        ]);
        assert_eq!(districts.name_at([20.0, 20.0]), Some("Harbour"));
        assert_eq!(districts.name_at([50.0, 50.0]), Some("City"));
        assert_eq!(districts.name_at([-1.0, 50.0]), None, "outside every district");
    }

    #[test]
    fn a_name_is_written_once_on_the_largest_part_and_the_largest_come_first()
    {
        let districts = Districts::new(vec![
            area("Harbour", &[[10.0, 10.0], [30.0, 10.0], [30.0, 20.0], [10.0, 20.0]]),
            area("City", &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]),
            area("Harbour", &[[40.0, 40.0], [45.0, 40.0], [45.0, 45.0], [40.0, 45.0]]),
            area("Nowhere", &[]),
        ]);
        let places = districts.places();
        let names: Vec<&str> = places.iter().map(|place| return place.name.as_str()).collect();
        assert_eq!(names, ["City", "Harbour"]);
        let harbour = places.last().expect("the harbour");
        assert_eq!((harbour.middle, harbour.sides), ([20.0, 15.0], [20.0, 10.0]));
    }

    #[test]
    fn a_district_need_not_be_a_box_and_can_have_several_parts()
    {
        // An L: the missing quarter is not part of it. Its corners go the other
        // way round, which changes nothing.
        let bend = [[0.0, 0.0], [0.0, 20.0], [10.0, 20.0], [10.0, 10.0], [20.0, 10.0], [20.0, 0.0]];
        let island = [[50.0, 50.0], [60.0, 50.0], [55.0, 60.0]];
        let districts = Districts::new(vec![area("Bend", &bend), area("Bend", &island)]);
        assert_eq!(districts.name_at([5.0, 15.0]), Some("Bend"));
        assert_eq!(districts.name_at([15.0, 5.0]), Some("Bend"));
        assert_eq!(districts.name_at([15.0, 15.0]), None);
        assert_eq!(districts.name_at([55.0, 53.0]), Some("Bend"));
    }
}
