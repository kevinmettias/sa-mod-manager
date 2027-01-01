//! Approximate water levels in metres for the Enhanced map. The radar gives
//! the course, and cross sections of the terrain give the bed and banks.
//! Extend each span into the banks so the terrain cuts out the shoreline.

use std::collections::BTreeMap;
use sa_mod_manager_world_scene::{Placed, WaterFace};

/// Water materials have flow and fog maps in place of a diffuse sheet.
/// Keep their geometry until the map positions it in world space.
#[derive(Default)]
pub(crate) struct Channels(BTreeMap<u32, Vec<WaterFace>>);

impl Channels
{
    pub(crate) fn record(&mut self, number: u32, faces: &[[[f32; 3]; 3]])
    {
        if !faces.is_empty()
        {
            self.0.insert(number, faces.iter().map(|corners| return WaterFace { corners: *corners }).collect());
        }
    }

    pub(crate) fn place(&self, placed: Placed, initial: usize, water: &mut Vec<WaterFace>)
    {
        let Some(faces) = self.0.get(&placed.model) else
        {
            return;
        };
        for face in faces
        {
            let mut corners = face.corners.map(|point| return placed.in_world(point));
            if !corners.iter().flatten().all(|n| return n.is_finite() && n.abs() < 20_000.0)
                || corners.iter().all(|point| return point[2] <= 0.01)
            {
                continue;
            }
            let [[a, b, _], [c, d, _], [e, f, _]] = corners;
            let area = (c - a) * (f - b) - (d - b) * (e - a);
            if area.abs() < 0.0001
            {
                continue;
            }
            if area < 0.0
            {
                corners.swap(1, 2);
            }
            // One translucent surface per river. Keep the continuous strips
            // over the falls and fill the other tributaries from the models.
            let center = [(a + c + e) / 3.0, (b + d + f) / 3.0];
            if !water.iter().take(initial).any(|old| return above_sea_at(old, center))
            {
                water.push(WaterFace { corners });
            }
        }
    }
}

fn above_sea_at(face: &WaterFace, [x, y]: [f32; 2]) -> bool
{
    let [one, two, three] = face.corners;
    let inside = |[a, b, _]: [f32; 3], [c, d, _]: [f32; 3]| return (x - a) * (d - b) <= (y - b) * (c - a);
    return face.corners.iter().any(|point| return point[2] > 0.0)
        && inside(one, two) && inside(two, three) && inside(three, one);
}

/// Along the channel, low and high limits across it, height above the ocean.
type Section = (i16, i16, i16, f32);

/// Join successive cross sections without overlapping the two triangles.
/// A northbound strip runs from east to west across each section.
fn strip(water: &mut Vec<WaterFace>, north: bool, sections: &[Section])
{
    let ends = |&(along, low, high, level): &Section| {
        let [a, b, c] = [along, low, high].map(f32::from);
        return if north { [[c, a, level], [b, a, level]] } else { [[a, b, level], [a, c, level]] };
    };
    for (left, right) in sections.iter().zip(sections.iter().skip(1))
    {
        let [a, b] = ends(left);
        let [c, d] = ends(right);
        water.extend([WaterFace { corners: [a, c, d] }, WaterFace { corners: [a, d, b] }]);
    }
}

pub(crate) fn surfaces() -> Vec<WaterFace>
{
    let mut water = Vec::new();
    // The largest surface establishes sea level for the flight camera.
    strip(&mut water, false, &[(-10000, -10000, 10000, 0.0), (10000, -10000, 10000, 0.0)]);

    // Alamo Sea, including the two narrow outlets and the eastern coves.
    strip(&mut water, false, &[
        (-235, 3820, 4310, 30.0), (-100, 3620, 4470, 30.0), (125, 3440, 4500, 30.0),
        (310, 3440, 4500, 30.0), (600, 3500, 4440, 30.0), (1200, 3500, 4550, 30.0),
        (1500, 3620, 4570, 30.0), (1800, 3780, 4700, 30.0), (2470, 3700, 4780, 30.0),
    ]);

    // Cassidy Creek and the falls in Raton Canyon.
    strip(&mut water, false, &[
        (-1860, 4450, 4670, 0.0), (-1740, 4410, 4590, 1.1), (-1600, 4300, 4490, 1.4),
        (-1450, 4250, 4430, 1.6), (-1370, 4250, 4430, 2.0), (-1340, 4260, 4440, 5.7),
        (-1160, 4300, 4480, 6.0), (-1145, 4330, 4480, 11.1), (-1060, 4300, 4460, 11.8),
        (-895, 4300, 4500, 11.8), (-875, 4320, 4520, 16.5), (-555, 4310, 4550, 16.8),
        (-525, 4310, 4530, 31.0), (-395, 4320, 4530, 31.0), (-350, 4340, 4520, 30.0),
        (-235, 4210, 4380, 30.0), (-150, 4160, 4320, 30.0),
    ]);

    // Zancudo River from the tidal marsh to the bend under the highway.
    strip(&mut water, false, &[
        (-2100, 2450, 2750, 0.0), (-1600, 2480, 2720, 0.8), (-1350, 2510, 2730, 1.2),
        (-1100, 2690, 2890, 1.4), (-1040, 2750, 2910, 6.0), (-910, 2740, 2900, 10.6),
        (-805, 2740, 2900, 11.6), (-750, 2770, 2960, 14.8), (-600, 2820, 3040, 15.0),
        (-355, 2880, 3090, 15.2), (-295, 2930, 3110, 19.0), (-165, 2960, 3150, 19.8),
        (-85, 3010, 3200, 27.0), (15, 3030, 3190, 27.3), (115, 3070, 3190, 27.5),
    ]);
    strip(&mut water, true, &[
        (3110, 15, 130, 27.3), (3230, 15, 150, 27.6), (3285, 45, 150, 31.0),
        (3360, 80, 180, 31.0), (3440, 110, 230, 30.0), (3510, 120, 285, 30.0),
    ]);

    // Vinewood reservoir. Stop at the dam above the city.
    strip(&mut water, false, &[
        (-350, 790, 950, 196.0), (-250, 740, 950, 196.0), (-135, 630, 930, 196.0),
        (-45, 625, 880, 196.0), (50, 640, 1010, 196.0), (225, 795, 960, 196.0),
    ]);
    // Land Act reservoir, Mirror Park lake, and the Los Santos River channel.
    strip(&mut water, false, &[(1665, -110, 150, 157.0), (1880, -120, 460, 157.0), (2120, -60, 510, 157.0)]);
    strip(&mut water, false, &[(1012, -695, -665, 56.5), (1060, -741, -566, 56.5), (1110, -745, -542, 56.5), (1142, -710, -590, 56.5)]);
    strip(&mut water, true, &[
        (-2180, 585, 660, 0.0), (-2100, 580, 675, 3.5), (-2040, 598, 680, 8.9),
        (-1800, 626, 685, 9.0), (-1650, 640, 710, 9.1), (-1550, 620, 691, 9.1),
        (-1300, 548, 625, 9.1), (-1140, 545, 627, 9.2), (-900, 544, 628, 9.6),
    ]);
    return water;
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    #[test]
    fn real_water_adds_tributaries_but_never_double_draws_the_sea_or_lake()
    {
        let mut channels = Channels::default();
        channels.0.insert(3, vec![WaterFace { corners: [[0.0; 3], [0.0, 3.0, 0.0], [3.0, 0.0, 0.0]] }]);
        let mut water = surfaces();
        let count = water.len();
        for place in [[-1100.0, -1150.0, -0.5], [1100.0, 3900.0, 29.9], [-1500.0, 1550.0, 110.0]]
        {
            channels.place(Placed { model: 3, place, ..Placed::default() }, count, &mut water);
        }
        assert_eq!(water.len(), count + 1);
        assert!(above_sea_at(&water[count], [-1499.0, 1551.0]));
    }

    #[test]
    fn surfaces_face_up_and_follow_the_river_down_to_the_ocean()
    {
        let faces = surfaces();
        for face in &faces
        {
            let [[x, y, _], [a, b, _], [c, d, _]] = face.corners;
            assert!((a - x) * (d - y) > (b - y) * (c - x));
        }
        let level = |x: f32, y: f32| {
            return faces.iter().filter_map(|face| {
                let [[a, b, z], [c, d, h], [e, f, k]] = face.corners;
                let area = (c - a) * (f - b) - (d - b) * (e - a);
                let u = ((x - a) * (f - b) - (y - b) * (e - a)) / area;
                let v = ((c - a) * (y - b) - (d - b) * (x - a)) / area;
                return (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then_some(z + u * (h - z) + v * (k - z));
            }).fold(f32::MIN, f32::max);
        };
        assert_eq!(level(1000.0, 3900.0), 30.0);
        assert_eq!(level(-2300.0, 4500.0), 0.0);
        assert!(level(-1200.0, 4370.0) < level(-700.0, 4440.0));
        assert!(level(-900.0, 2820.0) < level(-300.0, 3000.0));
        // The fast drops must still clear the high side of each rock ledge.
        assert!(level(-1140.0, 4396.0) > 9.4);
        assert!(level(-880.0, 4412.0) > 14.0);
        assert!(level(-525.0, 4432.0) > 30.0);
        assert_eq!(level(1950.0, 130.0), 157.0);
        assert_eq!(level(0.0, 700.0), 196.0);
    }
}
