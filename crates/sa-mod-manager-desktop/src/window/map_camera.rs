//! Which part of the map the canvas shows: the zoom and the picture point in
//! its middle. Both are independent of the window's size, so resizing keeps
//! the place in view.

use eframe::egui::{Pos2, Rangef, Rect, Vec2, pos2, vec2};

/// The whole map fits the canvas.
const WHOLE_MAP: f32 = 1.0;

/// So far a map that fills its canvas gets smaller to lie beside the buttons on it.
const LEAST_ZOOM: f32 = 0.8;

/// The room of the buttons at the right side of the canvas.
const BUTTONS_ROOM: f32 = 56.0;

/// How far out the wheel can go.
const FARTHEST: f32 = 0.5;

/// Screen points one picture pixel may cover at the closest zoom, until the picture
/// says how closely it can be looked at.
const CLOSEST_PIXEL: f32 = 8.0;

/// The share of the canvas that a part shown as a whole takes, so that nothing
/// lies on its edge.
const PART_SHARE: f32 = 0.85;

/// The same for all the land there is: around it is only the sea.
const LAND_SHARE: f32 = 0.95;

/// How much of the canvas the sea beyond the shore may take.
const SHORE_SHARE: f32 = 0.03;

const MIDDLE: Pos2 = pos2(0.5, 0.5);

#[derive(Clone, Copy, Debug)]
pub(crate) struct MapCamera
{
    /// 1 shows the whole map.
    pub(crate) zoom: f32,
    /// The picture point in the middle of the canvas, 0 to 1 on both axes.
    pub(crate) center: Pos2,
    /// Screen points one picture pixel may cover at the closest zoom.
    pub(crate) closest_pixel: f32,
    /// It was sent to a place, and not only closer or farther away.
    was_sent: bool,
}

/// Two that show the same are the same, however they came there.
impl PartialEq for MapCamera
{
    fn eq(&self, other: &Self) -> bool
    {
        return (self.zoom, self.center, self.closest_pixel) == (other.zoom, other.center, other.closest_pixel);
    }
}

impl Default for MapCamera
{
    fn default() -> Self
    {
        return Self {
            zoom: WHOLE_MAP,
            center: MIDDLE,
            closest_pixel: CLOSEST_PIXEL,
            was_sent: false,
        };
    }
}

impl MapCamera
{
    /// Where the picture lies on screen, in its own proportions.
    pub(crate) fn placed(&self, canvas: Rect, picture: Vec2) -> Rect
    {
        let fit = fit_scale(canvas, picture);
        let size = vec2(picture.x * fit * self.zoom, picture.y * fit * self.zoom);
        let middle = canvas.center();
        let corner = pos2(middle.x - self.center.x * size.x, middle.y - self.center.y * size.y);
        return Rect::from_min_size(corner, size);
    }

    pub(crate) fn drag(&mut self, canvas: Rect, picture: Vec2, moved: Vec2)
    {
        let size = self.placed(canvas, picture).size();
        self.set_center(pos2(self.center.x - moved.x / size.x, self.center.y - moved.y / size.y));
        self.was_sent = true;
    }

    /// Zoom by `factor` while the picture point under `pointer` stays there.
    pub(crate) fn zoom_about(&mut self, canvas: Rect, picture: Vec2, pointer: Pos2, factor: f32)
    {
        let before = self.placed(canvas, picture);
        let closest = (self.closest_pixel / fit_scale(canvas, picture)).max(WHOLE_MAP);
        let held = pos2(
            (pointer.x - before.min.x) / before.width(),
            (pointer.y - before.min.y) / before.height(),
        );
        self.zoom = (self.zoom * factor).clamp(FARTHEST, closest);
        let size = self.placed(canvas, picture).size();
        let middle = canvas.center();
        self.set_center(pos2(
            held.x - (pointer.x - middle.x) / size.x,
            held.y - (pointer.y - middle.y) / size.y,
        ));
    }

    /// Bring one picture point to the middle, at least `zoom` close.
    pub(crate) fn look_at(&mut self, point: Pos2, zoom: f32)
    {
        self.zoom = self.zoom.max(zoom);
        self.set_center(point);
        self.was_sent = true;
    }

    /// The same view, sent there by the user.
    pub(crate) fn sent(self) -> Self
    {
        return Self { was_sent: true, ..self };
    }

    /// Whether it was sent to a place since somebody asked last.
    pub(crate) fn take_sent(&mut self) -> bool
    {
        return std::mem::take(&mut self.was_sent);
    }

    /// Show this part of the picture, 0 to 1 on both axes, as large as the
    /// canvas has room for, but not closer than `closest`.
    pub(crate) fn show_part(&mut self, canvas: Rect, picture: Vec2, part: Rect, closest: f32)
    {
        self.show_part_in(canvas, canvas, picture, part, closest);
    }

    /// The same in the `room` that other windows leave of the canvas.
    pub(crate) fn show_part_in(&mut self, room: Rect, canvas: Rect, picture: Vec2, part: Rect, closest: f32)
    {
        self.show_part_from((room, WHOLE_MAP), canvas, picture, part, closest);
    }

    /// The same from as far as it takes: the whole map gets smaller than the canvas where a
    /// part as large as that has to go beside a card.
    pub(crate) fn show_all_in(&mut self, room: Rect, canvas: Rect, picture: Vec2, part: Rect, closest: f32)
    {
        self.show_part_from((room, FARTHEST), canvas, picture, part, closest);
    }

    fn show_part_from(&mut self, (room, farthest): (Rect, f32), canvas: Rect, picture: Vec2, part: Rect, closest: f32)
    {
        self.zoom = zoom_for((room, canvas), picture, part, PART_SHARE).min(closest).max(farthest);
        let size = self.placed(canvas, picture).size();
        let (middle, all, free) = (part.center(), canvas.center(), room.center());
        self.set_center(pos2(middle.x + (all.x - free.x) / size.x, middle.y + (all.y - free.y) / size.y));
        self.was_sent = true;
    }

    /// The view a map opens with: its land as large as the canvas has room for.
    /// Land that reaches the edges of the picture shows the whole of it.
    pub(crate) fn on_land(canvas: Rect, picture: Vec2, land: Rect) -> Self
    {
        let zoom = zoom_for((canvas, canvas), picture, land, LAND_SHARE);
        if zoom <= WHOLE_MAP || !zoom.is_finite()
        {
            return Self::default();
        }
        return Self { zoom, center: land.center().clamp(pos2(0.0, 0.0), pos2(1.0, 1.0)), ..Self::default() };
    }

    /// The same for the map with its buttons at the right side. Where the land would lie
    /// under them it moves beside them, and gets smaller for that where it has to.
    pub(crate) fn beside_buttons(canvas: Rect, picture: Vec2, land: Rect) -> Self
    {
        let whole = Self::on_land(canvas, picture, land);
        let beside = canvas.with_max_x(canvas.right() - BUTTONS_ROOM);
        let is_covered = whole.placed(canvas, picture).lerp_inside(land.max.to_vec2()).x > beside.right();
        if !is_covered || beside.width() < BUTTONS_ROOM
        {
            return whole;
        }
        let zoom = zoom_for((beside, canvas), picture, land, 1.0).min(whole.zoom).max(LEAST_ZOOM);
        let size = Self { zoom, ..whole }.placed(canvas, picture).size();
        return Self { zoom, center: pos2(land.center().x + (canvas.center().x - beside.center().x) / size.x, whole.center.y), ..whole };
    }

    /// The same view slid over the land, as far as there is some beside it: the
    /// open sea says nothing. What it showed of the land stays in sight.
    pub(crate) fn slid_over(self, canvas: Rect, picture: Vec2, land: Rect) -> Self
    {
        let whole = self.placed(canvas, picture).size();
        let along = |center: f32, seen: f32, land: Rangef| {
            let shore = seen * SHORE_SHARE;
            let (least, most) = (land.min - shore + seen / 2.0, land.max + shore - seen / 2.0);
            return if least < most { center.clamp(least, most) } else { land.center() };
        };
        let center = pos2(
            along(self.center.x, canvas.width() / whole.x, land.x_range()),
            along(self.center.y, canvas.height() / whole.y, land.y_range()),
        );
        return Self { center, ..self };
    }

    /// The middle of the canvas always stays on the picture, so the map cannot
    /// be dragged out of sight.
    fn set_center(&mut self, center: Pos2)
    {
        self.center = center.clamp(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
}

/// How fast the map goes to where it was sent: the larger, the sooner.
const GLIDE_SPEED: f32 = 11.0;

/// Nearer than this the map has arrived.
const ARRIVED: f32 = 0.0004;

/// What the canvas shows on the way to where the camera was sent. A map that is
/// moved by hand follows the hand at once.
#[derive(Debug, Default)]
pub(crate) struct Glide
{
    shown: Option<MapCamera>,
}

impl Glide
{
    /// Go on towards `wanted` for `seconds` and return what to show now.
    pub(crate) fn follow(&mut self, wanted: MapCamera, seconds: f32) -> MapCamera
    {
        let shown = match self.shown
        {
            Some(shown) if !has_arrived(shown, wanted) =>
            {
                let part = 1.0 - (-GLIDE_SPEED * seconds).exp();
                // Every doubling of the zoom takes as long as the one before.
                let zoom = shown.zoom * (wanted.zoom / shown.zoom).powf(part);
                let next = MapCamera { zoom, center: shown.center.lerp(wanted.center, part), ..wanted };
                if has_arrived(next, wanted) { wanted } else { next }
            }
            _ => wanted,
        };
        self.shown = Some(shown);
        return shown;
    }

    pub(crate) fn is_moving(&self, wanted: MapCamera) -> bool
    {
        return self.shown.is_some_and(|shown| return !has_arrived(shown, wanted));
    }

    /// Move the map by hand, from what is on the screen now.
    pub(crate) fn by_hand(&mut self, camera: &mut MapCamera, act: impl FnOnce(&mut MapCamera))
    {
        *camera = self.shown.unwrap_or(*camera);
        act(camera);
        self.shown = Some(*camera);
    }

    /// Shift what is shown and where it goes by the same way over the picture: the map
    /// goes along with something, and glides as it did.
    pub(crate) fn carry(&mut self, camera: &mut MapCamera, by: Vec2)
    {
        for moved in self.shown.iter_mut().chain(std::iter::once(camera))
        {
            moved.set_center(pos2(moved.center.x + by.x, moved.center.y + by.y));
        }
    }

    /// Be where the camera looks at once.
    pub(crate) fn arrive(&mut self)
    {
        self.shown = None;
    }
}

fn has_arrived(shown: MapCamera, wanted: MapCamera) -> bool
{
    let is_near = shown.center.distance(wanted.center) * wanted.zoom < ARRIVED;
    return is_near && (shown.zoom / wanted.zoom - 1.0).abs() < ARRIVED * 4.0;
}

/// How close a part of the picture takes `share` of a room on the canvas, on the
/// axis on which it needs more of it.
fn zoom_for((room, canvas): (Rect, Rect), picture: Vec2, part: Rect, share: f32) -> f32
{
    let whole = MapCamera::default().placed(canvas, picture).size();
    // A part without width or height sets no limit on that axis.
    let wide = room.width() * share / (part.width() * whole.x);
    let high = room.height() * share / (part.height() * whole.y);
    return wide.min(high);
}

/// Screen points per picture pixel when the whole picture just fits.
fn fit_scale(canvas: Rect, picture: Vec2) -> f32
{
    let scale = (canvas.width() / picture.x).min(canvas.height() / picture.y);
    return if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
}

#[cfg(test)]
mod tests
{
    use super::*;

    const CANVAS: Rect = Rect { min: pos2(100.0, 50.0), max: pos2(900.0, 450.0) };
    const PICTURE: Vec2 = vec2(2048.0, 3072.0);

    #[test]
    fn a_map_opens_on_its_land_and_leaves_the_empty_sea_out()
    {
        let island = Rect::from_min_max(pos2(0.4, 0.3), pos2(0.6, 0.7));
        let placed = MapCamera::on_land(CANVAS, PICTURE, island).placed(CANVAS, PICTURE);
        let shown = Rect::from_min_max(placed.lerp_inside(island.min.to_vec2()), placed.lerp_inside(island.max.to_vec2()));
        assert!(CANVAS.contains_rect(shown), "{shown:?} is all on the canvas");
        assert!(shown.height() > CANVAS.height() * 0.9, "{shown:?} fills the canvas");
        let everything = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        assert_eq!(MapCamera::on_land(CANVAS, PICTURE, everything), MapCamera::default());
        assert_eq!(MapCamera::on_land(CANVAS, PICTURE, Rect::from_min_max(MIDDLE, MIDDLE)), MapCamera::default(), "one place is no land");
    }

    #[test]
    fn land_that_fills_a_small_canvas_lies_beside_the_buttons()
    {
        let (small, square) = (Rect::from_min_size(pos2(420.0, 100.0), vec2(566.0, 558.0)), vec2(4096.0, 4096.0));
        let everything = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let camera = MapCamera::beside_buttons(small, square, everything);
        let placed = camera.placed(small, square);
        assert!(placed.right() <= small.right() - BUTTONS_ROOM + 0.5, "{placed:?} in {small:?}");
        assert!(placed.left() >= small.left() - 0.5 && placed.height() > small.height() * 0.85, "{placed:?} in {small:?}");
        let wide = Rect::from_min_size(small.min, vec2(900.0, 558.0));
        assert_eq!(MapCamera::beside_buttons(wide, square, everything), MapCamera::default(), "with room beside it the land stays in the middle");
    }

    #[test]
    fn a_part_is_shown_whole_in_the_room_beside_a_card()
    {
        let part = Rect::from_min_max(pos2(0.42, 0.40), pos2(0.50, 0.46));
        let room = Rect::from_min_max(CANVAS.min, pos2(450.0, 380.0));
        let mut camera = MapCamera::default();
        camera.show_part_in(room, CANVAS, PICTURE, part, 50.0);
        let placed = camera.placed(CANVAS, PICTURE);
        let seen = Rect::from_min_max(placed.lerp_inside(part.min.to_vec2()), placed.lerp_inside(part.max.to_vec2()));
        assert!(room.contains_rect(seen), "{seen:?} is beside the card");
        assert!(seen.width() > room.width() * 0.8 || seen.height() > room.height() * 0.8, "{seen:?} fills the room");
        assert!(seen.center().distance(room.center()) < 0.5);
    }

    fn assert_near(left: Pos2, right: Pos2)
    {
        assert!(left.distance(right) < 0.01, "{left:?} is not {right:?}");
    }

    #[test]
    fn a_view_at_the_shore_slides_over_the_land_with_its_place_still_in_sight()
    {
        let land = Rect::from_min_max(pos2(0.1, 0.1), pos2(0.9, 0.9));
        let harbour = pos2(0.88, 0.5);
        let at_harbour = MapCamera { zoom: 6.0, center: harbour, ..MapCamera::default() };
        let slid = at_harbour.slid_over(CANVAS, PICTURE, land);
        let placed = slid.placed(CANVAS, PICTURE);
        let shore = placed.lerp_inside(vec2(land.max.x, 0.5)).x;
        assert!(CANVAS.right() - shore < CANVAS.width() * 0.04, "the shore is at {shore}, next to the edge of the canvas");
        assert!(CANVAS.contains(placed.lerp_inside(harbour.to_vec2())));
        assert!((slid.zoom - at_harbour.zoom).abs() < 0.001 && (slid.center.y - 0.5).abs() < 0.001);
        let inland = MapCamera { zoom: 6.0, ..MapCamera::default() };
        assert_eq!(inland.slid_over(CANVAS, PICTURE, land), inland);
    }

    #[test]
    fn the_whole_map_fits_in_its_own_proportions()
    {
        let placed = MapCamera::default().placed(CANVAS, PICTURE);
        assert_near(placed.center(), CANVAS.center());
        assert!((placed.height() - CANVAS.height()).abs() < 0.01);
        assert!((placed.width() / placed.height() - 2.0 / 3.0).abs() < 0.001);
    }

    #[test]
    fn zooming_keeps_the_place_under_the_pointer()
    {
        let mut camera = MapCamera::default();
        let pointer = pos2(440.0, 300.0);
        let before = camera.placed(CANVAS, PICTURE);
        let held = (pointer - before.min) / before.size();
        camera.zoom_about(CANVAS, PICTURE, pointer, 3.0);
        let after = camera.placed(CANVAS, PICTURE);
        assert!((camera.zoom - 3.0).abs() < 0.001);
        assert_near(after.min + held * after.size(), pointer);
    }

    #[test]
    fn dragging_moves_the_map_with_the_pointer_and_never_out_of_sight()
    {
        let mut camera = MapCamera { zoom: 4.0, ..MapCamera::default() };
        let before = camera.placed(CANVAS, PICTURE);
        camera.drag(CANVAS, PICTURE, vec2(30.0, -20.0));
        let after = camera.placed(CANVAS, PICTURE);
        assert_near(after.min, before.min + vec2(30.0, -20.0));

        camera.drag(CANVAS, PICTURE, vec2(1.0e6, 1.0e6));
        assert!(camera.placed(CANVAS, PICTURE).contains(CANVAS.center()));
    }

    #[test]
    fn a_part_is_shown_whole_and_no_closer_than_asked()
    {
        let canvas = Rect::from_min_size(pos2(200.0, 50.0), vec2(800.0, 600.0));
        let picture = vec2(1000.0, 1000.0);
        let mut camera = MapCamera::default();
        let part = Rect::from_min_max(pos2(0.6, 0.1), pos2(0.8, 0.2));
        camera.show_part(canvas, picture, part, 50.0);
        let placed = camera.placed(canvas, picture);
        for corner in [part.min, part.max]
        {
            assert!(canvas.contains(placed.lerp_inside(corner.to_vec2())), "{corner:?} is in view");
        }
        assert!(camera.zoom > 1.0);
        // One place has no size to fill the canvas with.
        camera.show_part(canvas, picture, Rect::from_min_max(part.min, part.min), 6.0);
        assert_eq!((camera.zoom, camera.center), (6.0, part.min));
    }

    #[test]
    fn a_map_that_is_sent_somewhere_glides_there_and_the_hand_takes_over_at_once()
    {
        let mut glide = Glide::default();
        let start = MapCamera::default();
        assert_eq!(glide.follow(start, 0.016), start, "the first look needs no way");
        let mut wanted = MapCamera { zoom: 4.0, center: pos2(0.9, 0.1), ..MapCamera::default() };
        let first = glide.follow(wanted, 0.016);
        assert!(first.zoom > 1.0 && first.zoom < 2.0, "{first:?}");
        assert!(glide.is_moving(wanted));
        glide.by_hand(&mut wanted, |camera| camera.drag(CANVAS, PICTURE, vec2(5.0, 0.0)));
        assert!((wanted.zoom - first.zoom).abs() < 0.001, "it stops where it is");
        assert!(!glide.is_moving(wanted));
        let far = MapCamera { zoom: 4.0, center: pos2(0.9, 0.1), ..MapCamera::default() };
        let mut frames = 0;
        while glide.follow(far, 0.016) != far
        {
            frames += 1;
            assert!(frames < 90, "it arrives in a second or so");
        }
        assert!(frames > 10);
    }

    #[test]
    fn zoom_has_limits_and_looking_at_a_place_centres_it()
    {
        let mut camera = MapCamera::default();
        camera.zoom_about(CANVAS, PICTURE, CANVAS.center(), 1.0e9);
        let pixel = camera.placed(CANVAS, PICTURE).width() / PICTURE.x;
        assert!((pixel - CLOSEST_PIXEL).abs() < 0.01, "{pixel}");
        camera.closest_pixel = 24.0;
        camera.zoom_about(CANVAS, PICTURE, CANVAS.center(), 1.0e9);
        let pixel = camera.placed(CANVAS, PICTURE).width() / PICTURE.x;
        assert!((pixel - 24.0).abs() < 0.01, "a map of shapes is looked at from closer: {pixel}");
        camera.zoom_about(CANVAS, PICTURE, CANVAS.center(), 1.0e-9);
        assert!((camera.zoom - FARTHEST).abs() < 0.001);

        camera.look_at(pos2(0.25, 0.75), 5.0);
        let placed = camera.placed(CANVAS, PICTURE);
        assert!((camera.zoom - 5.0).abs() < 0.001);
        assert_near(placed.min + vec2(0.25, 0.75) * placed.size(), CANVAS.center());
    }
}
