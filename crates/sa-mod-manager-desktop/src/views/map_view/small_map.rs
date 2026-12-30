//! The small map of everything in the lower left corner, for who has come so close
//! that the large one no longer says where that is. It shows which part is in sight,
//! where the player is, the route and what is looked for, and leads there: a click
//! goes to a place, and the frame can be dragged over the land.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rangef, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use super::asked_leg::AskedLeg;
use super::canvas::{PLAYER_COLOR, paint_tiles, picture_point, wheel_factor};
use super::floating_windows::WindowsOverMap;
use super::markers::look_of_marker;
use super::open_sea::draw_open_sea;
use super::route_line::{LINE_COLOR, points_of};
use super::view_controls::OVERLAY_MARGIN;
use super::super::hint::Explained;
use super::super::hints;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapLook, MapPanelState, News, ShownMap};
use crate::capabilities::search_words::SearchWords;

/// It comes when less than this share of the land is in sight.
const LITTLE: f32 = 0.45;

/// A square one is so wide; one of other proportions covers as much.
const SIDE: f32 = 160.0;

/// No more than these shares of the width and the height of the canvas, and nothing
/// where that leaves too little to see.
const MOST_OF_CANVAS: Vec2 = vec2(0.24, 0.34);
const LEAST_SIDE: f32 = 100.0;

/// Between the picture and the edge of its plate.
const PADDING: f32 = 4.0;

/// The frame around what is in sight stays large enough to be taken hold of.
const LEAST_FRAME: f32 = 12.0;

/// What a camera that leans sees is held by its middle, and shines a little.
const HELD: f32 = 30.0;
const IN_VIEW: Color32 = Color32::from_rgba_premultiplied(46, 46, 46, 46);

const FRAME_INK: Color32 = Color32::WHITE;
const FRAME_EDGE: Color32 = Color32::from_black_alpha(150);
/// What is not in sight is darker, and less so on a map that is dark itself: one whose
/// sea is no lighter than this.
const OUT_OF_SIGHT: Color32 = Color32::from_black_alpha(96);
const OUT_OF_SIGHT_ON_DARK: Color32 = Color32::from_black_alpha(36);
const DARK_SEA: u8 = 48;

/// What is looked for is there in dots, unless it is nearly everything.
const MOST_DOTS: usize = 120;
const DOT: f32 = 1.8;
const LARGE_DOT: f32 = 3.8;

/// How far it is moved while it comes.
const RISE: f32 = 8.0;

/// How much of the land is in sight. Both are parts of the picture.
fn share_in_sight(seen: Rect, land: Rect) -> f32
{
    let both = seen.intersect(land);
    if !both.is_positive() || !land.is_positive()
    {
        return 0.0;
    }
    return both.area() / land.area();
}

/// How large it is for land of these proportions, its width by its height.
fn size_on(canvas: Vec2, proportions: f32) -> Option<Vec2>
{
    let stretch = proportions.clamp(0.4, 2.5).sqrt();
    let whole = vec2(SIDE * stretch, SIDE / stretch);
    let share = (canvas.x * MOST_OF_CANVAS.x / whole.x).min(canvas.y * MOST_OF_CANVAS.y / whole.y).min(1.0);
    return (SIDE * share >= LEAST_SIDE).then(|| return vec2(whole.x * share, whole.y * share));
}

pub(super) struct SmallMap
{
    /// The plate that it lies on, and the picture on that.
    plate: Rect,
    area: Rect,
    /// Where the whole picture of the game would lie, of which this is the land.
    placed: Rect,
    /// Around what is in sight on the large map, or around the middle of that.
    frame: Rect,
    /// The corners of the ground that a camera over the world sees, one after the other.
    in_view: Option<[Pos2; 4]>,
    /// How far it has come in.
    presence: f32,
}

impl SmallMap
{
    /// None while enough of the land is in sight, where a window lies over its place,
    /// and when the user does not want it. The large map lies at `placed`.
    pub(super) fn of(ui: &egui::Ui, panel: &MapPanelState, map: &ShownMap, (canvas, placed): (Rect, Rect), windows: &WindowsOverMap) -> Option<Self>
    {
        let seen = Rect::from_min_max(picture_point(placed, canvas.min), picture_point(placed, canvas.max));
        let small = Self::beside(ui, panel, map, (canvas, share_in_sight(seen, map.land()) < LITTLE), windows)?;
        let on_it = |point: Pos2| return small.placed.lerp_inside(point.to_vec2());
        let frame = Rect::from_min_max(on_it(seen.min), on_it(seen.max)).intersect(small.area);
        let frame = Rect::from_center_size(frame.center(), vec2(frame.width().max(LEAST_FRAME), frame.height().max(LEAST_FRAME)));
        return Some(Self { frame, ..small });
    }

    /// The one for a camera over the world, which sees the ground between these corners of the
    /// map. It is always there: a world that can be turned leaves nobody a sense of north.
    pub(super) fn over_ground(ui: &egui::Ui, panel: &MapPanelState, map: &ShownMap, (canvas, corners): (Rect, [Pos2; 4]), windows: &WindowsOverMap) -> Option<Self>
    {
        let small = Self::beside(ui, panel, map, (canvas, true), windows)?;
        let on_it = |point: Pos2| return small.placed.lerp_inside(point.to_vec2());
        let frame = Rect::from_center_size(on_it(panel.camera.center), Vec2::splat(HELD));
        return Some(Self { frame, in_view: Some(corners.map(on_it)), ..small });
    }

    /// Where it lies, with nothing in sight on it yet.
    fn beside(ui: &egui::Ui, panel: &MapPanelState, map: &ShownMap, (canvas, is_useful): (Rect, bool), windows: &WindowsOverMap) -> Option<Self>
    {
        let picture = map.picture_size()?;
        let land = map.land();
        let inner = size_on(canvas.size(), land.width() * picture.x / (land.height() * picture.y).max(1.0))?;
        let size = vec2(inner.x + 2.0 * PADDING, inner.y + 2.0 * PADDING);
        let standing_on = |floor: f32| return Rect::from_min_size(pos2(canvas.left() + OVERLAY_MARGIN, floor - OVERLAY_MARGIN - size.y), size);
        let is_covered = |plate: Rect| return windows.all().any(|window| return window.expand(PADDING).intersects(plate));
        // In the corner, or on the bar of a route that reaches as far as that.
        let in_corner = standing_on(canvas.bottom());
        let plate = if is_covered(in_corner) { standing_on(windows.top_of_bar(canvas)) } else { in_corner };
        let is_free = !is_covered(plate);
        let is_wanted = !panel.small_map_hidden && is_free && is_useful;
        let presence = ui.ctx().animate_bool(ui.id().with("small_map"), is_wanted);
        if presence <= 0.0
        {
            return None;
        }
        let plate = plate.translate(vec2(0.0, RISE * (1.0 - presence)));
        let area = plate.shrink(PADDING);
        let small = map.view_around(area, None, 1.0)?.placed(area, picture);
        return Some(Self { plate, area, placed: small, frame: area, in_view: None, presence });
    }

    pub(super) fn plate(&self) -> Rect
    {
        return self.plate;
    }

    /// The part of a strip at that height that it leaves free.
    pub(super) fn seen_beside(small: Option<&Self>, strip: Rangef, height: Rangef) -> Rangef
    {
        let beside = small.filter(|small| return small.plate.bottom() > height.min && small.plate.top() < height.max);
        return Rangef::new(beside.map_or(strip.min, |small| return strip.min.max(small.plate.right() + OVERLAY_MARGIN)), strip.max);
    }

    /// Draw it and follow the pointer on it.
    pub(super) fn show(&self, ui: &egui::Ui, panel: &mut MapPanelState, map: &ShownMap, (look, asked): (MapLook, AskedLeg), canvas: Rect)
    {
        let (Some(picture), Some(size)) = (&map.picture, map.picture_size()) else
        {
            return;
        };
        let picture = &panel.satellite.over(picture);
        let response = ui.interact(self.plate, ui.id().with("small_map_plate"), Sense::click_and_drag());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Other, true, "Small map: click or drag to go somewhere else"));
        self.lead(ui, panel, map, &response, (canvas, size));

        let mut painter = ui.painter_at(canvas);
        painter.multiply_opacity(self.presence);
        let colors = colors(ui);
        let corner = CornerRadius::same(theme::CARD_CORNER);
        painter.add(ui.visuals().popup_shadow.as_shape(self.plate, corner));
        painter.rect(self.plate, corner, colors.surface, Stroke::new(1.0_f32, colors.line), StrokeKind::Inside);
        let inner = painter.with_clip_rect(self.area.intersect(canvas));
        draw_open_sea(&inner, picture, look, self.placed, colors.sunken);
        paint_tiles(&inner, &mut panel.textures, picture, self.placed);
        let is_dark = picture.edge().is_some_and(|sea| return sea.r().max(sea.g()).max(sea.b()) <= DARK_SEA);
        let out_of_sight = if is_dark { OUT_OF_SIGHT_ON_DARK } else { OUT_OF_SIGHT };
        match self.in_view
        {
            Some(corners) =>
            {
                inner.rect_filled(self.area, CornerRadius::ZERO, out_of_sight);
                inner.add(egui::Shape::convex_polygon(corners.to_vec(), IN_VIEW, Stroke::NONE));
            }
            None =>
            {
                for part in around(self.frame, self.area)
                {
                    inner.rect_filled(part, CornerRadius::ZERO, out_of_sight);
                }
            }
        }
        self.draw_places(ui, &inner, (panel, map), asked);
        for (width, ink) in [(3.5_f32, FRAME_EDGE), (1.5_f32, FRAME_INK)]
        {
            match self.in_view
            {
                Some(corners) => inner.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(width, ink))),
                None => inner.rect_stroke(self.frame, CornerRadius::same(2), Stroke::new(width, ink), StrokeKind::Middle),
            };
        }
        // The picture ends square; its plate covers the corners.
        painter.rect_stroke(self.area, CornerRadius::same(theme::CONTROL_CORNER), Stroke::new(PADDING - 1.0, colors.surface), StrokeKind::Outside);
    }

    /// The route, what is looked for, what is selected and where the player is. A way that
    /// is asked for is all here, however little of it the large map shows.
    fn draw_places(&self, ui: &egui::Ui, painter: &egui::Painter, (panel, map): (&MapPanelState, &ShownMap), asked: AskedLeg)
    {
        let on_it = |point: Pos2| return self.placed.lerp_inside(point.to_vec2());
        // A route through a whole city would hide it here: one way is bright, the one to the
        // next stop or the one that is asked for.
        let ahead = panel.route.as_ref().map(|route| return route.ahead()).unwrap_or_default();
        let (bright, presence) = asked.now().filter(|(index, _)| return *index < ahead.len()).unwrap_or((0, 1.0));
        let faint = LINE_COLOR.gamma_multiply(0.45 * (1.0 - 0.5 * asked.now().map_or(0.0, |(_, presence)| return presence)));
        for (index, leg) in ahead.iter().enumerate().filter(|(index, _)| return *index != bright)
        {
            // The way to the next stop gives its brightness to the other one.
            let color = if index == 0 { LINE_COLOR.gamma_multiply(egui::lerp(1.0..=0.45, presence)) } else { faint };
            painter.add(egui::Shape::line(points_of(map, leg, self.placed), Stroke::new(1.0_f32, color)));
        }
        if let Some(leg) = ahead.get(bright)
        {
            painter.add(egui::Shape::line(points_of(map, leg, self.placed), Stroke::new(3.5_f32, FRAME_EDGE)));
            painter.add(egui::Shape::line(points_of(map, leg, self.placed), Stroke::new(1.5_f32, LINE_COLOR)));
        }
        let search = panel.search.trim();
        let words = (!search.is_empty()).then(|| return SearchWords::new(search));
        let looked_for = map.model.markers.iter().filter(|marker| return marker.is_open() && panel.shows_with(map, marker, words.as_ref()));
        let looked_for = looked_for.filter(|marker| return panel.pins.hiding(marker).is_none());
        let mut dots: Vec<(Pos2, Color32)> = looked_for.filter_map(|marker| return Some((on_it(map.place(marker)?), look_of_marker(map, marker).color))).collect();
        if panel.session.is_some()
        {
            // The map is about what was done now, not about what is left.
            let brought = panel.changes.iter().flat_map(|changes| return changes.all());
            dots = brought.filter_map(|change| {
                let color = if change.news == News::Done { colors(ui).done } else { colors(ui).accent };
                return Some((on_it(map.place(map.model.markers.get(change.marker)?)?), color));
            }).collect();
        }
        for (at, color) in dots.iter().filter(|_| return dots.len() <= MOST_DOTS)
        {
            painter.circle_filled(*at, DOT + 1.0, FRAME_EDGE);
            painter.circle_filled(*at, DOT, *color);
        }
        let selected = panel.selected_marker(map).and_then(|marker| return Some((map.place(marker)?, look_of_marker(map, marker).color)));
        let live = panel.live.mark().map(|mark| return mark.world);
        let players = map.model.players.iter().map(|player| return live.unwrap_or(player.world));
        let players = players.filter_map(|world| return Some((map.place_of(world)?, PLAYER_COLOR)));
        let mut spots: Vec<_> = players.chain(selected).collect();
        if live.is_some()
        {
            // Close to the next stop the one who plays is still seen.
            spots.reverse();
        }
        let pointed = panel.pointed.as_ref().and_then(|key| return map.marker(key));
        spots.extend(pointed.and_then(|marker| return Some((map.place(marker)?, look_of_marker(map, marker).color))));
        for (at, color) in spots
        {
            painter.circle_filled(on_it(at), LARGE_DOT + 2.0, FRAME_EDGE);
            painter.circle(on_it(at), LARGE_DOT, color, Stroke::new(1.5_f32, Color32::WHITE));
        }
    }

    /// Go where the pointer says.
    fn lead(&self, ui: &egui::Ui, panel: &mut MapPanelState, map: &ShownMap, response: &egui::Response, (canvas, picture): (Rect, Vec2))
    {
        let land = map.land();
        let place_at = |at: Pos2| return picture_point(self.placed, at).clamp(land.min, land.max);
        let held = response.id.with("held");
        if response.drag_started()
        {
            // The frame stays under the pointer that has taken hold of it; anywhere
            // else it comes there.
            let origin = ui.input(|input| return input.pointer.press_origin()).filter(|origin| return self.frame.contains(*origin));
            let from_middle = origin.map_or(Vec2::ZERO, |origin| return vec2(self.frame.center().x - origin.x, self.frame.center().y - origin.y));
            ui.data_mut(|data| data.insert_temp(held, from_middle));
        }
        if let Some(pointer) = response.interact_pointer_pos()
        {
            if response.dragged()
            {
                let from_middle: Vec2 = ui.data(|data| return data.get_temp(held)).unwrap_or_default();
                let place = place_at(pos2(pointer.x + from_middle.x, pointer.y + from_middle.y));
                panel.glide.by_hand(&mut panel.camera, |camera| camera.look_at(place, 0.0));
            }
            else if response.clicked()
            {
                panel.camera.look_at(place_at(pointer), 0.0);
            }
        }
        let Some(pointer) = response.hover_pos() else
        {
            return;
        };
        if let Some(factor) = wheel_factor(ui)
        {
            panel.glide.by_hand(&mut panel.camera, |camera| camera.zoom_about(canvas, picture, canvas.center(), factor));
        }
        let cursor = match (response.dragged(), self.frame.contains(pointer))
        {
            (true, _) => egui::CursorIcon::Grabbing,
            (false, true) => egui::CursorIcon::Grab,
            (false, false) => egui::CursorIcon::PointingHand,
        };
        let response = response.clone().on_hover_cursor(cursor);
        if response.dragged()
        {
            return;
        }
        let world = map.world_at(place_at(pointer));
        let name = world.and_then(|world| return map.model.region_at(world).or_else(|| return map.model.district_at(world)));
        let now = name.map(|name| return format!("You point at {name}.")).unwrap_or_default();
        // Beside the small map, which has to be seen to choose a place on it.
        response.explained(hints::map::SMALL_MAP.now(now));
    }
}

/// What of an area lies above, below and on both sides of a part of it.
fn around(part: Rect, area: Rect) -> [Rect; 4]
{
    let part = part.intersect(area);
    return [
        Rect::from_min_max(area.min, pos2(area.right(), part.top())),
        Rect::from_min_max(pos2(area.left(), part.bottom()), area.max),
        Rect::from_min_max(pos2(area.left(), part.top()), pos2(part.left(), part.bottom())),
        Rect::from_min_max(pos2(part.right(), part.top()), pos2(area.right(), part.bottom())),
    ];
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::canvas::map_canvas;
    use super::super::super::super::window::sample_map;

    const SCREEN: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(1200.0, 800.0) };

    fn frame(context: &egui::Context, panel: &mut MapPanelState, map: &ShownMap, events: Vec<egui::Event>)
    {
        let input = egui::RawInput { screen_rect: Some(SCREEN), events, ..Default::default() };
        let _ = context.run(input, |context| {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(context, |ui| {
                map_canvas(ui, panel, map);
            });
        });
    }

    fn press(position: Pos2, pressed: bool) -> egui::Event
    {
        return egui::Event::PointerButton { pos: position, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::default() };
    }

    #[test]
    fn it_comes_when_little_of_the_land_is_in_sight()
    {
        let land = Rect::from_min_max(pos2(0.2, 0.2), pos2(0.8, 0.8));
        assert!((share_in_sight(Rect::from_min_max(pos2(-1.0, 0.0), pos2(2.0, 1.0)), land) - 1.0).abs() < 0.001, "the sea around it does not count");
        assert!((share_in_sight(Rect::from_min_max(pos2(0.2, 0.2), pos2(0.5, 0.5)), land) - 0.25).abs() < 0.001);
        assert!(share_in_sight(Rect::from_min_max(pos2(0.9, 0.9), pos2(1.0, 1.0)), land) <= 0.0, "only the sea");
    }

    #[test]
    fn it_has_the_proportions_of_the_land_and_leaves_a_small_canvas_alone()
    {
        let tall = size_on(vec2(1200.0, 800.0), 0.5).expect("room for it");
        assert!((tall.x / tall.y - 0.5).abs() < 0.001 && (tall.x * tall.y - SIDE * SIDE).abs() < 1.0, "{tall:?}");
        let on_less = size_on(vec2(600.0, 500.0), 1.0).expect("a smaller one");
        assert!(on_less.x <= 600.0 * MOST_OF_CANVAS.x + 0.01, "{on_less:?}");
        assert_eq!(size_on(vec2(380.0, 700.0), 1.0), None);
    }

    #[test]
    fn a_click_goes_there_and_a_drag_takes_the_frame_along()
    {
        let (context, map) = (egui::Context::default(), sample_map());
        context.all_styles_mut(|style| style.animation_time = 0.0);
        let mut panel = MapPanelState::default();
        frame(&context, &mut panel, &map, Vec::new());
        let (land, home) = (map.land(), panel.camera);
        // Where the small map is, for the land of the sample is a square.
        let area = Rect::from_min_max(pos2(16.0, 800.0 - 16.0 - SIDE), pos2(16.0 + SIDE, 800.0 - 16.0));
        let at = |part: Vec2| return area.shrink(area.width() * 0.025).lerp_inside(part);
        let click = |panel: &mut MapPanelState, at: Pos2| {
            frame(&context, panel, &map, vec![egui::Event::PointerMoved(at)]);
            frame(&context, panel, &map, vec![press(at, true)]);
            frame(&context, panel, &map, vec![press(at, false)]);
        };
        click(&mut panel, at(vec2(0.25, 0.75)));
        assert_eq!(panel.camera, home, "with all of the land in sight there is none");

        panel.camera.look_at(land.center(), 14.0);
        click(&mut panel, at(vec2(0.25, 0.75)));
        let wanted = land.lerp_inside(vec2(0.25, 0.75));
        assert!(panel.camera.center.distance(wanted) < 0.01, "{:?} and not {wanted:?}", panel.camera.center);
        assert!((panel.camera.zoom - 14.0).abs() < 0.001, "as close as before");

        // The pointer takes the frame at a place beside its middle, and both move alike.
        let taken = pos2(at(vec2(0.25, 0.75)).x + 3.0, at(vec2(0.25, 0.75)).y);
        frame(&context, &mut panel, &map, vec![egui::Event::PointerMoved(taken)]);
        frame(&context, &mut panel, &map, vec![press(taken, true)]);
        for step in 1..=4_u8
        {
            frame(&context, &mut panel, &map, vec![egui::Event::PointerMoved(pos2(taken.x + 10.0 * f32::from(step), taken.y))]);
        }
        frame(&context, &mut panel, &map, vec![press(pos2(taken.x + 40.0, taken.y), false)]);
        let moved = (panel.camera.center.x - wanted.x) / land.width() * area.width() * 0.95;
        assert!((moved - 40.0).abs() < 1.5 && (panel.camera.center.y - wanted.y).abs() < 0.01, "{moved}");
    }

    #[test]
    fn who_does_not_want_it_has_none()
    {
        let (context, map) = (egui::Context::default(), sample_map());
        let mut panel = MapPanelState::default();
        panel.small_map_hidden = true;
        frame(&context, &mut panel, &map, Vec::new());
        panel.camera.look_at(map.land().center(), 14.0);
        let before = panel.camera;
        let at = pos2(40.0, 760.0);
        for event in [egui::Event::PointerMoved(at), press(at, true), press(at, false)]
        {
            frame(&context, &mut panel, &map, vec![event]);
        }
        assert_eq!(panel.camera, before);
    }
}
