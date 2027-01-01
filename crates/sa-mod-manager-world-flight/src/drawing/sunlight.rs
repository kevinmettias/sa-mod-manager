//! The world as the sun sees it, which says where its light does not reach.

use sa_mod_manager_world_scene::World;

use crate::camera::{Camera, across, along, columns, straight};

/// So many points a side has a shadow.
pub(super) const POINTS: u32 = 4096;
/// How far the two shadows reach around the place that is looked at, for each metre of the
/// distance from there, and at least.
const REACH: [(f32, f32); 2] = [(0.75, 90.0), (3.6, 420.0)];
/// Things so far above or below that place still throw a shadow.
const HIGH: f32 = 900.0;
/// One that reaches so many times further than it has to is too coarse.
const COARSE: f32 = 2.0;

/// One shadow: what lies in it, and how large a point of it is.
#[derive(Clone, Copy, Debug)]
pub(super) struct SunView
{
    /// Where the sun stands, so that a shadow for another sun is not taken for this one.
    toward: [f32; 3],
    aside: [f32; 3],
    ahead: [f32; 3],
    /// Its middle along the two directions and toward the sun.
    middle: [f32; 3],
    reach: f32,
}

impl SunView
{
    /// The close and the wide one for a camera, with the sun toward `toward`.
    pub(super) fn both(camera: &Camera, toward: [f32; 3]) -> [Self; 2]
    {
        let aside = straight(across([0.0, 1.0, 0.0], toward)).unwrap_or([1.0, 0.0, 0.0]);
        let ahead = across(toward, aside);
        // A camera that leans sees more in front of the place than behind it.
        let (side, front) = camera.heading.sin_cos();
        return REACH.map(|(times, least)| {
            let reach = (camera.distance * times).max(least);
            let before = reach * 0.45 * camera.tilt.sin();
            let focus = [camera.target[0] + side * before, camera.target[1] + front * before, camera.target[2]];
            return Self { toward, aside, ahead, middle: [along(aside, focus), along(ahead, focus), along(toward, focus)], reach }.with_room(1.0);
        });
    }

    /// The same around the same place, reaching so many times further.
    pub(super) fn with_room(self, room: f32) -> Self
    {
        let wider = Self { reach: self.reach * room, ..self };
        // It moves by whole points, or the edges of the shadows would swim.
        let point = wider.point();
        let snapped = |middle: f32| return (middle / point).round() * point;
        let [aside, ahead, toward] = self.middle;
        return Self { middle: [snapped(aside), snapped(ahead), toward], ..wider };
    }

    /// Whether this one can stand in for another: it holds all of it, and is not much coarser.
    pub(super) fn is_enough_for(&self, least: &Self) -> bool
    {
        // Another sun throws shadows that are not these.
        let [a, b, c] = self.toward;
        let [x, y, z] = least.toward;
        let turned = [(a - x).abs(), (b - y).abs(), (c - z).abs()].into_iter().fold(0.0_f32, f32::max);
        if turned > 1.0e-3
        {
            return false;
        }
        let [aside, ahead, toward] = [0, 1, 2].map(|way: usize| {
            let middle = |view: &Self| return view.middle.get(way).copied().unwrap_or_default();
            return (middle(self) - middle(least)).abs();
        });
        // Both are moved by up to a point.
        let holds = |away: f32| return away + least.reach <= self.reach + self.point() * 2.0;
        return holds(aside) && holds(ahead) && toward < HIGH / 4.0 && self.reach <= least.reach * COARSE;
    }

    pub(super) fn point(&self) -> f32
    {
        // cast: allow a shadow has some thousand points
        return self.reach * 2.0 / POINTS as f32;
    }

    pub(super) fn matrix(&self) -> [[f32; 4]; 4]
    {
        let row = |way: [f32; 3], middle: f32, size: f32| {
            let [x, y, z] = way.map(|number| return number / size);
            return [x, y, z, -middle / size];
        };
        let [aside, ahead, toward] = self.middle;
        let [x, y, z, back] = row(self.toward, toward, -2.0 * HIGH);
        return columns([row(self.aside, aside, self.reach), row(self.ahead, ahead, self.reach), [x, y, z, back + 0.5], [0.0, 0.0, 0.0, 1.0]]);
    }

    /// How many points of it a ball reaches that throws a shadow into it, when that can be made
    /// out.
    pub(super) fn size_of(&self, middle: [f32; 3], reach: f32) -> Option<f32>
    {
        let away = |way: [f32; 3], own: f32| return (along(way, middle) - own).abs() <= self.reach + reach;
        let size = reach / self.point();
        return (size > 1.5 && away(self.aside, self.middle[0]) && away(self.ahead, self.middle[1])).then_some(size);
    }
}

/// The lower left and the upper right corner of a world.
pub(crate) fn corners_of(world: &World) -> ([f32; 2], [f32; 2])
{
    let mut corners = ([f32::MAX; 2], [f32::MIN; 2]);
    for placed in world.placed.iter().chain(&world.far)
    {
        let reach = usize::try_from(placed.model).ok().and_then(|model| return world.models.get(model)).map_or(0.0, |model| return placed.reaching(model.reach));
        for ((least, most), own) in corners.0.iter_mut().zip(&mut corners.1).zip(placed.place)
        {
            (*least, *most) = (least.min(own - reach), most.max(own + reach));
        }
    }
    return if corners.0[0] > corners.1[0] { ([0.0; 2], [1.0; 2]) } else { corners };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use sa_mod_manager_world_scene::Sky;

    fn put_through([first, second, third, fourth]: [[f32; 4]; 4], place: [f32; 3]) -> [f32; 3]
    {
        let sum = |row: usize| {
            let part = |column: [f32; 4]| return column.get(row).copied().unwrap_or_default();
            return part(first) * place[0] + part(second) * place[1] + part(third) * place[2] + part(fourth);
        };
        return [sum(0), sum(1), sum(2)];
    }

    #[test]
    fn the_place_that_is_looked_at_is_in_the_middle_and_what_is_higher_comes_first()
    {
        let camera = Camera { target: [500.0, -200.0, 20.0], distance: 400.0, heading: 1.0, tilt: 0.0, open_to: None };
        let sun = Sky::day().toward_sun;
        for view in SunView::both(&camera, sun)
        {
            let [x, y, depth] = put_through(view.matrix(), camera.target);
            assert!(x.abs() < 0.01 && y.abs() < 0.01 && (depth - 0.5).abs() < 0.01, "{x} {y} {depth}");
            // Along a ray of the sun everything falls onto the same point.
            let above = [camera.target[0] + sun[0] * 50.0, camera.target[1] + sun[1] * 50.0, camera.target[2] + sun[2] * 50.0];
            let [also_x, also_y, nearer] = put_through(view.matrix(), above);
            assert!((also_x - x).abs() < 0.001 && (also_y - y).abs() < 0.001 && nearer < depth);
            assert!(view.size_of(camera.target, 20.0).is_some() && view.size_of([9000.0, 0.0, 0.0], 20.0).is_none());
        }
    }

    #[test]
    fn a_world_reaches_as_far_as_its_things()
    {
        use sa_mod_manager_world_scene::{Model, Placed};
        let placed = |x: f32| return Placed { model: 0, place: [x, 7.0, 0.0], ..Placed::default() };
        let world = World { models: vec![Model { reach: 10.0, ..Model::default() }], placed: vec![placed(-100.0)], far: vec![placed(50.0)], ..World::default() };
        assert_eq!(corners_of(&world), ([-110.0, -3.0], [60.0, 17.0]));
        assert_eq!(corners_of(&World::default()), ([0.0; 2], [1.0; 2]));
    }
}
