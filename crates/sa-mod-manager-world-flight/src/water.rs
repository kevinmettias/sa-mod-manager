//! The water of the world, and the open sea around it up to the horizon.

use sa_mod_manager_world_scene::World;

/// The sea goes on for so many metres beyond the world.
const FAR_OUT: f32 = 60_000.0;
/// A game has its sea at one height; faces this close to it belong to it.
const LEVEL: f32 = 0.3;
/// When the sea covers less than this share of the world by itself, the game leaves it to
/// whoever draws it, and it lies under everything. A country can be mostly land, and has
/// fields below the sea that would be under water then.
const COVERED: f32 = 0.1;
/// Water that covers less than this share of the world is no sea.
const POND: f32 = 0.02;

/// Triangles, corner after corner.
pub(crate) struct Water
{
    pub(crate) corners: Vec<[f32; 3]>,
}

impl Water
{
    /// `least` and `most` are the corners of the world.
    pub(crate) fn of(world: &World, least: [f32; 2], most: [f32; 2]) -> Self
    {
        let whole = (most[0] - least[0]) * (most[1] - least[1]);
        let level = sea_level(world, whole * POND);
        let is_sea = |corners: &[[f32; 3]; 3]| return corners.iter().all(|corner| return (corner[2] - level).abs() < LEVEL);
        let covered: f32 = world.water.iter().filter(|face| return is_sea(&face.corners)).map(|face| return area(&face.corners)).sum();
        let has_sea = covered > whole * COVERED;
        let faces = world.water.iter().filter(|face| return has_sea || !is_sea(&face.corners));
        let mut corners: Vec<[f32; 3]> = faces.flat_map(|face| return face.corners).collect();
        let mut square = |[left, near]: [f32; 2], [right, far]: [f32; 2]| {
            let [one, two, three, four] = [[left, near, level], [right, near, level], [right, far, level], [left, far, level]];
            corners.extend([one, two, three, one, three, four]);
        };
        let (outer_least, outer_most) = (least.map(|side| return side - FAR_OUT), most.map(|side| return side + FAR_OUT));
        if !has_sea
        {
            square(outer_least, outer_most);
            return Self { corners };
        }
        // Around what the game covers itself.
        let points = || return world.water.iter().filter(|face| return is_sea(&face.corners)).flat_map(|face| return face.corners);
        let edge = |axis: fn([f32; 3]) -> f32| return points().map(axis).fold([f32::MAX, f32::MIN], |[low, high], number| return [low.min(number), high.max(number)]);
        let ([left, right], [near, far]) = (edge(|corner| return corner[0]), edge(|corner| return corner[1]));
        square(outer_least, [left, outer_most[1]]);
        square([right, outer_least[1]], outer_most);
        square([left, outer_least[1]], [right, near]);
        square([left, far], [right, outer_most[1]]);
        return Self { corners };
    }
}

fn area([one, two, three]: &[[f32; 3]; 3]) -> f32
{
    return ((two[0] - one[0]) * (three[1] - one[1]) - (two[1] - one[1]) * (three[0] - one[0])).abs() / 2.0;
}

/// The height of the water that covers the most, if that is more than `least`; else nought,
/// where most games have their sea.
fn sea_level(world: &World, least: f32) -> f32
{
    let mut levels: std::collections::BTreeMap<i32, f32> = std::collections::BTreeMap::new();
    for face in &world.water
    {
        // cast: allow a height is some hundred metres
        *levels.entry((face.corners[0][2] * 4.0).round() as i32).or_default() += area(&face.corners);
    }
    let most = levels.into_iter().filter(|(_, area)| return *area > least).max_by(|(_, one), (_, other)| return one.total_cmp(other));
    // cast: allow it was made from a height
    return most.map_or(0.0, |(level, _)| return level as f32 / 4.0);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use sa_mod_manager_world_scene::WaterFace;

    fn square(side: f32, height: f32) -> [WaterFace; 2]
    {
        let corner = |x: f32, y: f32| return [x, y, height];
        return [
            WaterFace { corners: [corner(0.0, 0.0), corner(side, 0.0), corner(side, side)] },
            WaterFace { corners: [corner(0.0, 0.0), corner(side, side), corner(0.0, side)] },
        ];
    }

    #[test]
    fn the_sea_goes_on_around_what_the_game_covers()
    {
        let world = World { water: [square(1000.0, 5.0), square(10.0, 90.0)].concat(), ..World::default() };
        let water = Water::of(&world, [0.0; 2], [1000.0; 2]);
        assert_eq!(water.corners.len(), 4 * 3 + 4 * 6);
        let lowest = water.corners.iter().map(|corner| return corner[2]).fold(f32::MAX, f32::min);
        assert!((lowest - 5.0).abs() < 0.01);
    }

    #[test]
    fn a_country_with_little_sea_is_not_put_under_water()
    {
        let world = World { water: square(500.0, 0.0).to_vec(), ..World::default() };
        let water = Water::of(&world, [0.0; 2], [1000.0; 2]);
        let is_wet = |[x, y]: [f32; 2]| {
            return water.corners.as_chunks::<3>().0.iter().any(|[one, two, three]| {
                let edge = |one: [f32; 3], other: [f32; 3]| return (other[0] - one[0]) * (y - one[1]) - (other[1] - one[1]) * (x - one[0]);
                let sides = [edge(*one, *two), edge(*two, *three), edge(*three, *one)];
                return sides.iter().all(|side| return *side >= 0.0) || sides.iter().all(|side| return *side <= 0.0);
            });
        };
        assert!(is_wet([200.0, 100.0]) && is_wet([5000.0, 200.0]), "a quarter of it is sea, and that goes on outside");
        let field = World { water: square(500.0, 0.0).into_iter().chain([WaterFace { corners: [[900.0, 900.0, 0.0], [1000.0, 900.0, 0.0], [1000.0, 1000.0, 0.0]] }]).collect(), ..World::default() };
        let water = Water::of(&field, [0.0; 2], [1000.0; 2]);
        assert_eq!(water.corners.len(), 3 * 3 + 4 * 6, "nothing lies under the land between them");
    }

    #[test]
    fn a_sea_that_the_game_does_not_have_lies_under_everything()
    {
        let world = World { water: square(10.0, 90.0).to_vec(), ..World::default() };
        let water = Water::of(&world, [0.0; 2], [1000.0; 2]);
        assert_eq!(water.corners.len(), 12, "a pond on a hill stays there");
        assert!(water.corners.iter().rev().take(6).all(|corner| return corner[2].abs() < 0.01));
        assert_eq!(Water::of(&World::default(), [0.0; 2], [1000.0; 2]).corners.len(), 6);
    }
}
