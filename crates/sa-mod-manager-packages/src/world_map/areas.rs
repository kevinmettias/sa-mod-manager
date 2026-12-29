//! Which region a place is in, the city or county or borough, and which district
//! of it.

use super::NamedArea;
use super::boundary::{AreaGround, Settled};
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
    /// The region it is said to be in. Without one it is told by what lies around.
    region: Option<String>,
    corners: Vec<[f64; 2]>,
    around: Bounds,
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
        let mut places = self.said_regions();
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
            let (middle, is_region) = (outline.around.middle(), self.is_own_region(outline));
            places.push(DistrictPlace { name: outline.name.clone(), middle, sides: outline.around.sides(), is_region });
        }
        places.sort_by_key(|place| return !place.is_region);
        return places;
    }

    /// Whether this outline, the largest of its name, is a region and not a part of one.
    fn is_own_region(&self, outline: &Outline) -> bool
    {
        return outline.region.is_none() && self.region_at(outline.around.middle()).is_none_or(|region| return region == outline.name);
    }

    /// The regions that the districts themselves name, the largest first. The
    /// name of one that bends around its middle is written on its largest part.
    fn said_regions(&self) -> Vec<DistrictPlace>
    {
        let mut parts: BTreeMap<&str, Vec<&Outline>> = BTreeMap::new();
        for outline in self.outlines.iter().filter(|outline| return !outline.corners.is_empty())
        {
            if let Some(region) = &outline.region
            {
                parts.entry(region).or_default().push(outline);
            }
        }
        let mut regions: Vec<(f64, DistrictPlace)> = parts
            .into_iter()
            .map(|(name, parts)| {
                let whole = Bounds::of(parts.iter().flat_map(|part| return &part.corners));
                let is_inside = self.region_at(whole.middle()) == Some(name);
                let written_on = parts.last().filter(|_| return !is_inside).map_or(whole, |part| return part.around);
                let size = parts.iter().map(|part| return part.size).sum();
                let (middle, sides) = (written_on.middle(), written_on.sides());
                return (size, DistrictPlace { name: name.to_string(), middle, sides, is_region: true });
            })
            .collect();
        regions.sort_by(|(one, _), (other, _)| return other.total_cmp(one));
        return regions.into_iter().map(|(_, place)| return place).collect();
    }

    pub(super) fn new(areas: Vec<NamedArea>) -> Self
    {
        let mut outlines: Vec<Outline> = areas
            .into_iter()
            .map(|area| {
                let size = double_surface(&area.outline);
                let around = Bounds::of(&area.outline);
                return Outline { name: area.name, region: area.region, corners: area.outline, around, size, whole: 0.0 };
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
        return self.found_at(place).map(|(district, _)| return district.name.as_str());
    }

    /// The name of the region a place is in: the city or the county that the
    /// district is a part of, or the district itself where it is part of none.
    pub(super) fn region_at(&self, place: [f64; 2]) -> Option<&str>
    {
        let (district, largest) = self.found_at(place)?;
        let said = district.region.as_ref().or(largest.region.as_ref());
        return Some(said.unwrap_or(&largest.name));
    }

    /// The district beside a place that lies outside all, such as one on a bridge or in the
    /// water off the shore. It is no farther away than half its own width: from there on
    /// nobody would look for the place by its name.
    pub(super) fn beside(&self, place: [f64; 2]) -> Option<&str>
    {
        let outlines = self.outlines.iter().filter(|outline| return !outline.corners.is_empty());
        let away = outlines.map(|outline| return (outline, way_to_outline(&outline.corners, place)));
        let (nearest, away) = away.min_by(|(_, one), (_, other)| return one.total_cmp(other))?;
        let [width, height] = nearest.around.sides();
        return (away <= width.max(height) / 2.0).then_some(nearest.name.as_str());
    }

    /// The outline of the district a place is in, and the largest around it.
    fn found_at(&self, place: [f64; 2]) -> Option<(&Outline, &Outline)>
    {
        let largest = self.around(place).max_by(|one, other| return one.whole.total_cmp(&other.whole))?;
        let within = self.around(place).find(|outline| return outline.name != largest.name);
        return Some((within.unwrap_or(largest), largest));
    }

    /// The ground that goes by this name: that of a region with all that is in
    /// it, and that of a district without the smaller ones that lie in it.
    pub(super) fn ground_of(&self, name: &str) -> Option<AreaGround>
    {
        let is_part = |outline: &Outline| return outline.region.as_deref() == Some(name);
        // The districts of such a region are what it is made of, and a borough
        // then ends at its shore.
        let is_said = self.outlines.iter().any(is_part);
        let own = || return self.outlines.iter().filter(|outline| return if is_said { is_part(outline) } else { outline.name == name });
        let largest = own().filter(|outline| return !outline.corners.is_empty()).last()?;
        let (whole, is_region) = (largest.whole, is_said || self.is_own_region(largest));
        let around = Bounds::of(own().flat_map(|outline| return &outline.corners));
        // A bridge that is in no region takes no ground from one that is made of
        // its districts. Of a region that holds them only what is as large does,
        // and they would only make the search longer.
        let near = self.outlines.iter().filter(|outline| {
            let counts = outline.region.is_some() || !is_region || (!is_said && outline.whole >= whole);
            return counts && outline.around.meets(&around);
        });
        let near = Self { outlines: settled(near.cloned().collect()) };
        let outlines: Vec<&[[f64; 2]]> = near.outlines.iter().map(|outline| return outline.corners.as_slice()).collect();
        let owns = |at| {
            return match (is_said, is_region)
            {
                (true, _) => near.found_at(at).is_some_and(|(district, _)| return is_part(district)),
                (false, true) => near.region_at(at) == Some(name),
                (false, false) => near.name_at(at) == Some(name),
            };
        };
        // A gap between the districts of a city that is no other place is the
        // city too.
        let closes = |at| return is_said && self.region_at(at).is_none_or(|region| return region == name);
        let ground = AreaGround::find(&outlines, owns, closes);
        return (!ground.lines.is_empty()).then_some(ground);
    }

    /// Every outline around a place, the smallest first.
    fn around(&self, place: [f64; 2]) -> impl Iterator<Item = &Outline>
    {
        return self.outlines.iter().filter(move |outline| return outline.around.holds(place) && is_inside(&outline.corners, place));
    }
}

/// The outlines with sides that nearly meet brought together.
fn settled(mut outlines: Vec<Outline>) -> Vec<Outline>
{
    let settled = Settled::of(outlines.iter().flat_map(|outline| return &outline.corners));
    for outline in &mut outlines
    {
        outline.corners = outline.corners.iter().map(|corner| return settled.place(*corner)).collect();
        outline.around = Bounds::of(&outline.corners);
    }
    return outlines;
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

    fn holds(&self, [x, y]: [f64; 2]) -> bool
    {
        let ([left, bottom], [right, top]) = (self.low, self.high);
        return left <= x && x <= right && bottom <= y && y <= top;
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

/// How far it is from a place to the nearest point of an outline.
fn way_to_outline(corners: &[[f64; 2]], [x, y]: [f64; 2]) -> f64
{
    let ways = sides(corners).map(|([from_x, from_y], [to_x, to_y])| {
        let (along_x, along_y) = (to_x - from_x, to_y - from_y);
        let square = along_x * along_x + along_y * along_y;
        let part = if square > 0.0 { (((x - from_x) * along_x + (y - from_y) * along_y) / square).clamp(0.0, 1.0) } else { 0.0 };
        return (from_x + part * along_x - x).hypot(from_y + part * along_y - y);
    });
    return ways.fold(f64::INFINITY, f64::min);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn area(name: &str, outline: &[[f64; 2]]) -> NamedArea
    {
        return NamedArea { name: name.to_string(), region: None, outline: outline.to_vec() };
    }

    fn part(region: &str, name: &str, [left, bottom, right, top]: [f64; 4]) -> NamedArea
    {
        let outline = vec![[left, bottom], [right, bottom], [right, top], [left, top]];
        return NamedArea { name: name.to_string(), region: Some(region.to_string()), outline };
    }

    #[test]
    fn a_district_that_names_its_region_is_in_it_whatever_lies_around()
    {
        let districts = Districts::new(vec![
            area("Bay", &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]]),
            part("Town", "Market", [0.0, 0.0, 30.0, 30.0]),
            part("Town", "Dock", [30.0, 0.0, 50.0, 30.0]),
            part("Under the streets", "Cave", [10.0, 10.0, 20.0, 20.0]),
        ]);
        let found = |place| return (districts.name_at(place), districts.region_at(place));
        assert_eq!(found([5.0, 5.0]), (Some("Market"), Some("Town")));
        assert_eq!(found([11.0, 11.0]), (Some("Cave"), Some("Under the streets")));
        assert_eq!(found([90.0, 90.0]), (Some("Bay"), Some("Bay")));

        let places: Vec<(String, bool)> = districts.places().into_iter().map(|place| return (place.name, place.is_region)).collect();
        let names: Vec<(&str, bool)> = places.iter().map(|(name, is_region)| return (name.as_str(), *is_region)).collect();
        let expected = [("Town", true), ("Under the streets", true), ("Bay", true), ("Market", false), ("Dock", false), ("Cave", false)];
        assert_eq!(names, expected);

        let sides = |name: &str| return districts.ground_of(name).map(|ground| return ground.lines.len());
        assert_eq!(sides("Town"), Some(2), "around it and around the cave");
        assert_eq!(sides("Bay"), Some(1), "the town takes a corner of it");
        assert_eq!(sides("Nowhere"), None);
    }

    #[test]
    fn the_name_of_a_region_that_bends_around_its_middle_is_on_its_largest_part()
    {
        let districts = Districts::new(vec![
            part("County", "Hills", [0.0, 80.0, 100.0, 100.0]),
            part("County", "Coast", [0.0, 0.0, 10.0, 80.0]),
            part("City", "Centre", [10.0, 0.0, 100.0, 80.0]),
        ]);
        let places: Vec<(String, [f64; 2], [f64; 2])> =
            districts.places().into_iter().take(2).map(|place| return (place.name, place.middle, place.sides)).collect();
        assert_eq!(places, [("City".to_string(), [55.0, 40.0], [90.0, 80.0]), ("County".to_string(), [50.0, 90.0], [100.0, 20.0])]);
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
    fn a_place_outside_every_district_is_beside_the_nearest_one()
    {
        let districts = Districts::new(vec![
            area("Harbour", &[[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [0.0, 20.0]]),
            area("Hill", &[[100.0, 0.0], [130.0, 0.0], [130.0, 30.0], [100.0, 30.0]]),
        ]);
        assert_eq!([[55.0, 10.0], [90.0, 10.0], [20.0, 25.0]].map(|place| return districts.beside(place)), [Some("Harbour"), Some("Hill"), Some("Harbour")]);
        assert_eq!(districts.beside([70.0, 10.0]), None, "in the middle between both");
        assert_eq!(districts.beside([20.0, 300.0]), None, "an island far out is beside nothing");
        assert_eq!(Districts::default().beside([0.0, 0.0]), None);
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
