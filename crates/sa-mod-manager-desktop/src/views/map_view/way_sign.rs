//! The sign on the small map that says where a planned route goes: the next stop, how
//! far it is, and what comes after it.

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Stroke, pos2, vec2};
use std::sync::Arc;
use super::lettering::{PLATE, PLATE_EDGE, PLATE_TEXT};
use super::route_line::{LINE_COLOR, NUMBER_COLOR, TOLD_SECONDS, length_in_words, time_in_words};
use super::super::compact_text::{fits_in, with_its_end};
use super::super::super::theme;
use super::super::super::window::{MapRoute, ShownMap, StopOnWay, StopStanding};

/// What is free around the sign, and inside of it around the words.
const MARGIN: f32 = 10.0;
const EDGE: egui::Vec2 = vec2(10.0, 8.0);
const GAP: f32 = 10.0;
const ROW_GAP: f32 = 3.0;

const NUMBER_SIDE: f32 = 22.0;

/// How much of the ink is left for what matters less.
const QUIET: f32 = 0.72;

type Words = Arc<egui::Galley>;

pub(super) struct WaySign
{
    /// The whole of it on the screen.
    pub(super) area: Rect,
    number: Words,
    name: Words,
    length: Option<Words>,
    time: Option<Words>,
    after: Option<Words>,
}

impl WaySign
{
    /// The sign at the lower edge of the canvas. There is none for a route that is
    /// done, or where the canvas is too narrow for it.
    pub(super) fn lay_out(painter: &egui::Painter, map: &ShownMap, route: &MapRoute, canvas: Rect) -> Option<Self>
    {
        let strong = |size: f32| return theme::strong_font(&painter.ctx().style(), size);
        let quiet = PLATE_TEXT.gamma_multiply(QUIET);
        let line = |words: String, font: FontId, ink: Color32| return painter.layout_no_wrap(words, font, ink);
        let cut = |words: &str, font: FontId, ink: Color32, room: f32| {
            let words = painter.fonts(|fonts| return with_its_end(words, fits_in(fonts, &font, room)));
            let mut job = egui::text::LayoutJob::simple_singleline(words, font, ink);
            job.wrap = egui::text::TextWrapping::truncate_at_width(room);
            return painter.layout_job(job);
        };
        let stops = route.on_the_way();
        let mut ahead = stops.iter().filter(|stop| return matches!(stop.standing, StopStanding::Next | StopStanding::Ahead));
        let next = ahead.next()?;
        let far = |stop: &StopOnWay<'_>| return stop.leg.and_then(|leg| return length_in_words(map, leg.length));
        let length = far(next).map(|length| return line(length, strong(theme::BODY_SIZE), LINE_COLOR));
        let seconds = next.leg.and_then(|leg| return leg.seconds).filter(|seconds| return *seconds >= TOLD_SECONDS);
        let time = seconds.map(|seconds| return line(time_in_words(seconds), FontId::proportional(theme::BODY_SIZE), quiet));
        let figures: f32 = length.iter().chain(&time).map(|words| return words.size().x + GAP).sum();
        let room = canvas.width() - 2.0 * (MARGIN + EDGE.x) - NUMBER_SIDE - GAP;
        if room - figures < NUMBER_SIDE
        {
            return None;
        }
        let number = line(route.next_index().saturating_add(1).to_string(), strong(theme::SMALL_SIZE), NUMBER_COLOR);
        let name = cut(name_of(map, next), strong(theme::BODY_SIZE), PLATE_TEXT, room - figures);
        let after = ahead.next().map(|stop| {
            let far = far(stop).map_or_else(String::new, |length| return format!("{length} on: "));
            return cut(&format!("Then {far}{}", name_of(map, stop)), FontId::proportional(theme::SMALL_SIZE), quiet, room);
        });
        let below = after.as_ref().map_or(egui::Vec2::ZERO, |after| return vec2(after.size().x, after.size().y + ROW_GAP));
        let words = vec2((name.size().x + figures).max(below.x), name.size().y + below.y);
        let size = vec2(words.x + NUMBER_SIDE + GAP + 2.0 * EDGE.x, words.y.max(NUMBER_SIDE) + 2.0 * EDGE.y);
        let area = Align2::LEFT_BOTTOM.anchor_size(pos2(canvas.left() + MARGIN, canvas.bottom() - MARGIN), size);
        return Some(Self { area, number, name, length, time, after });
    }

    /// What the canvas has above the sign.
    pub(super) fn room_above(&self, canvas: Rect) -> Rect
    {
        return Rect::from_min_max(canvas.min, pos2(canvas.right(), self.area.top()));
    }

    pub(super) fn draw(self, painter: &egui::Painter, is_pointed: bool)
    {
        let area = self.area;
        let edge = if is_pointed { LINE_COLOR } else { PLATE_EDGE };
        painter.rect(area, 8.0, PLATE, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
        let middle = pos2(area.left() + EDGE.x + NUMBER_SIDE / 2.0, area.center().y);
        painter.circle_filled(middle, NUMBER_SIDE / 2.0, LINE_COLOR);
        put(painter, Align2::CENTER_CENTER, middle, self.number);
        let left = area.left() + EDGE.x + NUMBER_SIDE + GAP;
        // One line stands beside the middle of the number, two above and below it.
        let below = self.after.as_ref().map_or(0.0, |after| return after.size().y + ROW_GAP);
        let first = area.center().y - (self.name.size().y + below) / 2.0;
        let mut right = area.right() - EDGE.x;
        for figure in [self.time, self.length].into_iter().flatten()
        {
            right = put(painter, Align2::RIGHT_TOP, pos2(right, first), figure).left() - GAP;
        }
        let name = put(painter, Align2::LEFT_TOP, pos2(left, first), self.name);
        if let Some(after) = self.after
        {
            put(painter, Align2::LEFT_TOP, pos2(left, name.bottom() + ROW_GAP), after);
        }
    }
}

/// Write the words so that they lie at this point, and return where they are.
fn put(painter: &egui::Painter, anchor: Align2, at: Pos2, words: Words) -> Rect
{
    let area = anchor.anchor_size(at, words.size());
    painter.galley(area.min, words, PLATE_TEXT);
    return area;
}

fn name_of<'m>(map: &'m ShownMap, on_way: &StopOnWay<'_>) -> &'m str
{
    let marker = on_way.stop.first_item().and_then(|key| return map.stop_marker(key));
    return marker.map_or("", |marker| return marker.item_name.as_str());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::{MapPanelState, sample_map};

    const CANVAS: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(420.0, 300.0) };

    /// The sign on a canvas this wide, with a route through two stops of the sample map.
    fn sign_on(width: f32, act: impl FnOnce(&mut MapPanelState)) -> Option<(Rect, Vec<String>)>
    {
        let mut map = sample_map();
        let quarry = map.model.markers.iter_mut().find(|marker| return marker.item_name == "Quarry");
        quarry.expect("the sample has a quarry").world = Some([-80.0, -80.0]);
        let mut panel = MapPanelState::default();
        panel.plan_route(&map, [0.0, 0.0]);
        act(&mut panel);
        let canvas = CANVAS.with_max_x(width);
        let mut laid = None;
        let _ = egui::Context::default().run(egui::RawInput { screen_rect: Some(CANVAS), ..Default::default() }, |context| {
            let painter = egui::Painter::new(context.clone(), egui::LayerId::background(), canvas);
            let sign = panel.route.as_ref().and_then(|route| return WaySign::lay_out(&painter, &map, route, canvas));
            laid = sign.map(|sign| {
                let words = [Some(&sign.number), Some(&sign.name), sign.after.as_ref()].into_iter().flatten();
                return (sign.area, words.map(|words| return words.text().to_string()).collect());
            });
        });
        return laid;
    }

    #[test]
    fn it_names_the_next_stop_and_the_one_after_it()
    {
        let (area, words) = sign_on(420.0, |_| {}).expect("a route is planned");
        assert!(CANVAS.contains_rect(area), "{area:?}");
        assert_eq!(words, ["1", "Hilltop", "Then Quarry"]);
    }

    #[test]
    fn there_is_none_without_room_or_without_a_route()
    {
        assert!(sign_on(60.0, |_| {}).is_none());
        assert!(sign_on(420.0, |panel| panel.route = None).is_none());
    }
}
