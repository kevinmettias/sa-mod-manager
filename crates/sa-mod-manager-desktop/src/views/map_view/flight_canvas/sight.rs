//! What the camera over the world sees, and where that is on the screen and on the map.

use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};
use sa_mod_manager_world_flight::{Camera, Seen};

use super::super::super::super::window::Flown;

/// Of the ground so many times as far away as the place in the middle nothing can be made out.
const IN_VIEW: f32 = 4.0;

/// How far one point is from another one, on both axes.
pub(in super::super) fn away(from: Pos2, to: Pos2) -> Vec2
{
    return vec2(to.x - from.x, to.y - from.y);
}

/// The point that is so many times `way` away from another one.
pub(super) fn along(from: Pos2, way: Vec2, times: f32) -> Pos2
{
    return pos2(from.x + way.x * times, from.y + way.y * times);
}

/// What the camera sees, and where that is on the screen.
pub(in super::super) struct Sight<'a>
{
    pub(in super::super) flown: &'a Flown,
    pub(in super::super) camera: Camera,
    pub(super) seen: Seen,
    pub(super) canvas: Rect,
}

impl<'a> Sight<'a>
{
    /// The look of a camera that fills the canvas.
    pub(in super::super) fn over(flown: &'a Flown, camera: Camera, canvas: Rect) -> Self
    {
        return Self { flown, camera, seen: camera.seen(canvas.width() / canvas.height()), canvas };
    }

    /// Where a place of the world is on the canvas, 0 to 1 on both axes, and how far away.
    pub(super) fn on_canvas(&self, place: [f32; 3]) -> Option<(Pos2, f32)>
    {
        let ([x, y], depth) = self.seen.on_picture(place)?;
        return ((-0.2..1.2).contains(&x) && (-0.2..1.2).contains(&y)).then(|| return (pos2(x, y), depth));
    }

    /// The point of the screen a place of the world is at, for a line that may leave the canvas.
    pub(in super::super) fn on_screen(&self, place: [f32; 3]) -> Option<Pos2>
    {
        let ([x, y], _) = self.seen.on_picture(place)?;
        return ((-3.0..4.0).contains(&x) && (-3.0..4.0).contains(&y)).then(|| return self.canvas.lerp_inside(vec2(x, y)));
    }

    /// A point far off the canvas in the direction in which a place of the map lies, for one that
    /// is not in the picture.
    pub(super) fn toward(&self, place: Pos2) -> Pos2
    {
        let ([x, y], [target_x, target_y, _]) = (self.flown.in_world(place), self.camera.target);
        let (side, ahead) = self.camera.heading.sin_cos();
        let (east, north) = (x - target_x, y - target_y);
        let way = vec2(east * ahead - north * side, -(east * side + north * ahead)).normalized();
        return along(self.canvas.center(), way, self.canvas.size().length() * 2.0);
    }

    /// The place of the map under a point of the screen: what stands there, or the flat ground.
    pub(super) fn under(&self, screen: Pos2) -> Option<Pos2>
    {
        let at = [(screen.x - self.canvas.left()) / self.canvas.width(), (screen.y - self.canvas.top()) / self.canvas.height()];
        let met = self.flown.heights().met(self.seen.eye, self.seen.through(at), self.camera.distance * 6.0);
        let place = met.or_else(|| return self.level_under(at))?;
        return Some(self.flown.on_map([place[0], place[1]]));
    }

    fn level_under(&self, at: [f32; 2]) -> Option<[f32; 3]>
    {
        return self.seen.on_level(at, self.camera.target[2]);
    }

    /// How far the ground goes by, on the map, when the pointer drags it so far.
    pub(super) fn dragged(&self, pointer: Pos2, by: Vec2) -> Option<Vec2>
    {
        let part = |screen: Pos2| return [(screen.x - self.canvas.left()) / self.canvas.width(), (screen.y - self.canvas.top()) / self.canvas.height()];
        let on_map = |screen: Pos2| return self.level_under(part(screen)).map(|[x, y, _]| return self.flown.on_map([x, y]));
        let moved = away(on_map(along(pointer, by, -1.0))?, on_map(pointer)?);
        // Close to the horizon a point is a kilometre wide.
        let most = self.camera.distance * 1.5 / self.flown.sides().min_elem();
        let shorter = (most / moved.length().max(f32::MIN_POSITIVE)).min(1.0);
        return Some(vec2(moved.x * shorter, moved.y * shorter));
    }

    /// The corners of the ground that is in the picture, on the map, one after the other from
    /// the lower left. Where the look goes over the horizon it ends in the distance.
    pub(super) fn ground_in_view(&self) -> [Pos2; 4]
    {
        let ([x, y, _], most) = (self.seen.eye, self.camera.distance * IN_VIEW);
        return [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]].map(|corner| {
            let [aside, ahead, _] = self.seen.through(corner);
            let long = aside.hypot(ahead).max(f32::MIN_POSITIVE);
            let met = self.level_under(corner).filter(|[met_x, met_y, _]| return (met_x - x).hypot(met_y - y) < most);
            let place = met.map_or([x + aside / long * most, y + ahead / long * most], |[met_x, met_y, _]| return [met_x, met_y]);
            return self.flown.on_map(place);
        });
    }
}
