//! The way to the stop that the pointer is on, in the list beside the map or on the map
//! itself: it stands out, and the rest of the route steps back.

use eframe::egui::{self, Align2, Id, Stroke, vec2};
use super::route_line::{LINE_COLOR, NUMBER_COLOR, way_in_words};
use super::super::super::theme;
use super::super::super::window::{MapRoute, MarkerKey, ShownMap, StopOnWay, StopStanding};

/// How much of its colour the rest of the route loses.
const STEPPED_BACK: f32 = 0.62;

/// The height of the plate with the number of a stop on a card.
const PLATE: f32 = 18.0;

#[derive(Clone, Copy, Default)]
pub(super) struct AskedLeg
{
    /// Which of the legs ahead it is.
    index: usize,
    /// How far it stands out, from 0 to 1.
    presence: f32,
    /// How far the rest of the route has stepped back for it, from 0 to 1.
    alone: f32,
}

impl AskedLeg
{
    /// Follow what the pointer is on. A leg that is left goes back as it came, and from
    /// one stop to another in the list the way changes at once. For one that is out of
    /// sight nothing steps back: there would be no way left to see.
    pub(super) fn follow(context: &egui::Context, id: Id, leg: Option<usize>, is_in_sight: bool) -> Self
    {
        let presence = context.animate_bool(id, leg.is_some());
        let alone = context.animate_bool(id.with("alone"), leg.is_some() && is_in_sight);
        let index = context.data_mut(|data| {
            let kept = data.get_temp_mut_or_insert_with(id.with("leg"), usize::default);
            *kept = leg.unwrap_or(*kept);
            return *kept;
        });
        return Self { index, presence, alone };
    }

    /// The leg that stands out, and how far.
    pub(super) fn now(self) -> Option<(usize, f32)>
    {
        return (self.presence > 0.0).then_some((self.index, self.presence));
    }

    /// How far a leg stands out.
    pub(super) fn raised(self, leg: usize) -> f32
    {
        return if leg == self.index { self.presence } else { 0.0 };
    }

    /// How much of its colour a leg keeps.
    pub(super) fn strength(self, leg: usize) -> f32
    {
        return if leg == self.index { 1.0 } else { 1.0 - STEPPED_BACK * self.alone };
    }
}

/// The leg that leads to where one of these items is.
pub(super) fn leg_to(route: &MapRoute, items: &[MarkerKey]) -> Option<usize>
{
    return route.leg_to(|key| return items.contains(key));
}

/// Which stop of the route a place is and how far it is to there, on the card beside it.
pub(super) fn stop_line(ui: &mut egui::Ui, map: &ShownMap, route: Option<&MapRoute>, items: &[MarkerKey])
{
    let stops = route.map(MapRoute::on_the_way).unwrap_or_default();
    let Some((index, stop)) = stops.iter().enumerate().find(|(_, stop)| return is_left_at(stop, items)) else
    {
        return;
    };
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        let number = index.saturating_add(1).to_string();
        let number = ui.painter().layout_no_wrap(number, theme::strong_font(ui.style(), theme::TINY_SIZE), NUMBER_COLOR);
        let (plate, _) = ui.allocate_exact_size(vec2((number.size().x + 9.0).max(PLATE), PLATE), egui::Sense::hover());
        ui.painter().rect(plate, PLATE / 2.0, LINE_COLOR, Stroke::NONE, egui::StrokeKind::Inside);
        let place = Align2::CENTER_CENTER.anchor_size(plate.center(), number.size());
        ui.painter().galley(place.min, number, NUMBER_COLOR);
        let name = if stop.standing == StopStanding::Next { "Next stop" } else { "Stop on the route" };
        ui.label(match way_in_words(map, stop.way)
        {
            Some(way) => format!("{name} \u{b7} {way}"),
            None => name.to_string(),
        });
    });
}

/// Whether the way still leads to this stop, and one of the items is there.
fn is_left_at(stop: &StopOnWay<'_>, items: &[MarkerKey]) -> bool
{
    let is_left = matches!(stop.standing, StopStanding::Next | StopStanding::Ahead);
    return is_left && stop.stop.holds(|key| return items.contains(key));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_way_to_a_stop_stands_out_and_goes_back_when_the_pointer_leaves()
    {
        let context = egui::Context::default();
        let mut seen = Vec::new();
        // Longer than the change takes, frame by frame.
        for (time, leg) in [(0.0, None), (0.1, Some(3)), (0.15, Some(3)), (1.0, Some(3)), (1.1, Some(1)), (1.15, None), (1.2, None), (3.0, None), (3.1, None)]
        {
            let input = egui::RawInput { time: Some(time), ..Default::default() };
            let _ = context.run(input, |context| seen.push(AskedLeg::follow(context, Id::new("leg"), leg, true)));
        }
        let now: Vec<Option<usize>> = seen.iter().map(|asked| return asked.now().map(|(index, _)| return index)).collect();
        assert_eq!(now.first(), Some(&None), "nobody asked yet");
        assert_eq!(now.get(3), Some(&Some(3)));
        assert_eq!(now.get(4), Some(&Some(1)), "the next row of the list has its way at once");
        assert_eq!(now.last(), Some(&None), "and all is as before");

        let whole = AskedLeg { index: 1, presence: 1.0, alone: 1.0 };
        assert!(whole.raised(1) > 0.99 && whole.raised(0) < 0.01);
        assert!(whole.strength(1) > 0.99 && whole.strength(0) < 0.5);
        assert!(AskedLeg::default().strength(4) > 0.99, "without a question the route is as it was");
        assert!(AskedLeg { alone: 0.0, ..whole }.strength(0) > 0.99, "for a way out of sight the rest stays");
    }
}
