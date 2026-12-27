//! Which region a place is in, the city or county or borough, and which district
//! of it.

use super::NamedArea;
use super::boundary::AreaGround;
use std::collections::BTreeMap;

/// The districts of one game, ready to be asked. The smallest outlines come
/// first, so that a neighbourhood goes before the city around it.
#[derive(Debug, Default)]
pub(crate) struct Districts
{
    outlines: Vec<Outline>,
}

#[derive(Clone, Debug)]
struct Outline
{
    name: String,
    corners: Vec<[f64; 2]>,
    /// Twice the surface; only compared.
    size: f64,
    /// The same of every outline with this name together. A region can be made
    /// of several, of which one is smaller than a district in it.
    whole: f64,
}

/// Where the name of a district is written on the map.
#[derive(Clone, Debug, PartialEq)]
pub struct DistrictPlace
{
    pub name: String,
    /// The middle of the box around its largest outline, and the box's sides.
    pub middle: [f64; 2],
    pub sides: [f64; 2],
    /// A city, a county or a borough, and no part of one.
    pub is_region: bool,
}

impl Districts
{
    /// Every district once, the regions before their parts and then the largest
    /// first. One of several parts is written on its largest.
    pub(super) fn places(&self) -> Vec<DistrictPlace>
    {
        let mut places: Vec<DistrictPlace> = Vec::new();
        for outline in self.outlines.iter().rev()
        {
            if places.iter().any(|place| return place.name == outline.name)
            {
                continue;
            }
            if outline.corners.is_empty()
            {
                continue;
            }
            let around = Bounds::of(&outline.corners);
            let middle = around.middle();
            places.push(DistrictPlace {
                name: outline.name.clone(),
                middle,
                sides: around.sides(),
                is_region: self.region_at(middle).is_none_or(|region| return region == outline.name),
            });
        }
        places.sort_by_key(|place| return !place.is_region);
        return places;
    }

    pub(super) fn new(areas: Vec<NamedArea>) -> Self
    {
        let mut outlines: Vec<Outline> = areas
            .into_iter()
            .map(|area| {
                let size = double_surface(&area.outline);
                return Outline { name: area.name, corners: area.outline, size, whole: 0.0 };
            })
            .collect();
        let mut wholes: BTreeMap<String, f64> = BTreeMap::new();
        for outline in &outlines
        {
            *wholes.entry(outline.name.clone()).or_default() += outline.size;
        }
        for outline in &mut outlines
        {
            outline.whole = wholes.get(&outline.name).copied().unwrap_or_default();
        }
        outlines.sort_by(|left, right| return left.size.total_cmp(&right.size));
        return Self { outlines };
    }

    /// The name of the district a place is in: the smallest outline around it in
    /// its region, and the region itself where it has none there. None for a
    /// place outside all.
    pub(super) fn name_at(&self, place: [f64; 2]) -> Option<&str>
    {
        let region = self.region_at(place)?;
        let within = self.around(place).find(|outline| return outline.name != region);
        return Some(within.map_or(region, |outline| return outline.name.as_str()));
    }

    /// The name of the region a place is in: the city or the county that the
    /// district is a part of, or the district itself where it is part of none.
    pub(super) fn region_at(&self, place: [f64; 2]) -> Option<&str>
    {
        let largest = self.around(place).max_by(|one, other| return one.whole.total_cmp(&other.whole));
        return largest.map(|outline| return outline.name.as_str());
    }

    /// The ground that goes by this name: that of a region with all that is in
    /// it, and that of a district without the smaller ones that lie in it.
    pub(super) fn ground_of(&self, name: &str) -> Option<AreaGround>
    {
        let place = self.places().into_iter().find(|place| return place.name == name)?;
        let own = || return self.outlines.iter().filter(|outline| return outline.name == name);
        let whole = own().next()?.whole;
        let around = Bounds::of(own().flat_map(|outline| return &outline.corners));
        // Only what is as large takes ground from a region, and the districts in
        // it would only make the search longer.
        let near = self.outlines.iter().filter(|outline| {
            return (!place.is_region || outline.whole >= whole) && Bounds::of(&outline.corners).meets(&around);
        });
        let near = Self { outlines: near.cloned().collect() };
        let outlines: Vec<&[[f64; 2]]> = near.outlines.iter().map(|outline| return outline.corners.as_slice()).collect();
        let ground = AreaGround::find(&outlines, |at| {
            let owner = if place.is_region { near.region_at(at) } else { near.name_at(at) };
            return owner == Some(name);
        });
        return (!ground.lines.is_empty()).then_some(ground);
    }

    /// Every outline around a place, the smallest first.
    fn around(&self, place: [f64; 2]) -> impl Iterator<Item = &Outline>
    {
        return self.outlines.iter().filter(move |outline| return is_inside(&outline.corners, place));
    }
}

/// The box around some places.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds
{
    low: [f64; 2],
    high: [f64; 2],
}

impl Bounds
{
    pub(super) fn of<'p>(places: impl IntoIterator<Item = &'p [f64; 2]>) -> Self
    {
        let start = Self { low: [f64::MAX; 2], high: [f64::MIN; 2] };
        return places.into_iter().fold(start, |Self { low: [left, bottom], high: [right, top] }, [x, y]| {
            return Self { low: [left.min(*x), bottom.min(*y)], high: [right.max(*x), top.max(*y)] };
        });
    }

    fn meets(&self, other: &Self) -> bool
    {
        let ([left, bottom], [right, top]) = (self.low, self.high);
        let ([other_left, other_bottom], [other_right, other_top]) = (other.low, other.high);
        return left <= other_right && other_left <= right && bottom <= other_top && other_bottom <= top;
    }

    /// Its sides, below zero when it is around nothing.
    pub(super) fn sides(&self) -> [f64; 2]
    {
        let ([left, bottom], [right, top]) = (self.low, self.high);
        return [right - left, top - bottom];
    }

    fn middle(&self) -> [f64; 2]
    {
        let ([left, bottom], [right, top]) = (self.low, self.high);
        return [(left + right) / 2.0, (bottom + top) / 2.0];
    }
}

/// Every side of a polygon, the closing one included.
pub(super) fn sides(corners: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_
{
    return corners.iter().copied().zip(corners.iter().copied().cycle().skip(1));
}

pub(super) fn double_surface(corners: &[[f64; 2]]) -> f64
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
    fn a_region_is_the_largest_district_around_a_place()
    {
        let districts = Districts::new(vec![
            area("City", &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]),
            area("Harbour", &[[10.0, 10.0], [30.0, 10.0], [30.0, 30.0], [10.0, 30.0]]),
            area("Lighthouse", &[[12.0, 12.0], [14.0, 12.0], [14.0, 14.0], [12.0, 14.0]]),
            area("Island", &[[200.0, 0.0], [220.0, 0.0], [220.0, 20.0], [200.0, 20.0]]),
        ]);
        assert_eq!(districts.region_at([13.0, 13.0]), Some("City"));
        assert_eq!(districts.region_at([210.0, 10.0]), Some("Island"), "it is part of nothing larger");
        assert_eq!(districts.region_at([-1.0, 50.0]), None);
    }

    #[test]
    fn a_region_of_several_parts_can_have_one_that_is_smaller_than_a_district()
    {
        let districts = Districts::new(vec![
            area("City", &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]),
            area("City", &[[100.0, 0.0], [110.0, 0.0], [110.0, 100.0], [100.0, 100.0]]),
            area("Harbour", &[[70.0, 10.0], [110.0, 10.0], [110.0, 60.0], [70.0, 60.0]]),
        ]);
        for place in [[80.0, 20.0], [105.0, 20.0]]
        {
            assert_eq!((districts.name_at(place), districts.region_at(place)), (Some("Harbour"), Some("City")), "{place:?}");
        }
        assert_eq!(districts.name_at([105.0, 90.0]), Some("City"), "no district is there");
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
    fn a_small_region_comes_before_a_larger_part_of_another()
    {
        let districts = Districts::new(vec![
            area("City", &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]),
            area("Works", &[[10.0, 10.0], [70.0, 10.0], [70.0, 70.0], [10.0, 70.0]]),
            area("Island", &[[200.0, 0.0], [230.0, 0.0], [230.0, 30.0], [200.0, 30.0]]),
        ]);
        let places = districts.places();
        let told: Vec<(&str, bool)> = places.iter().map(|place| return (place.name.as_str(), place.is_region)).collect();
        assert_eq!(told, [("City", true), ("Island", true), ("Works", false)]);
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
