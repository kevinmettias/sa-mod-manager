//! What the marks on the map mean: one of each kind that this map has, drawn as it
//! is there, with a few words beside it.

use eframe::egui::{self, Pos2, pos2, vec2};
use super::bubble::draw_sample_bubble;
use super::category_list::tells_when;
use super::markers::{draw_count, draw_marker, look_of_marker};
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::state_marks::{Standing, ending_ring};
use super::super::super::theme::{self, colors};
use super::super::super::window::ShownMap;
use crate::capabilities::world_map::MapMarker;

const ROW_HEIGHT: f32 = 30.0;
/// Where the words begin, beside the marks.
const WORDS_FROM: f32 = 38.0;
const MARK: f32 = 9.5;

/// One mark of the legend.
#[derive(Clone, Copy)]
enum Sample<'m>
{
    /// This item, as it would look in this state.
    Item(&'m MapMarker, Standing),
    /// This item, whose time ends.
    Ending(&'m MapMarker),
    /// A place with several items like this one.
    Shared(&'m MapMarker),
    /// Several places that would cover each other.
    Crowd,
    /// The same where nothing can be done yet.
    WaitingCrowd,
}

/// The kinds of marks this map has, and what each says: its words are the name of what
/// explains it.
fn samples(map: &ShownMap, is_grouped: bool) -> Vec<(Sample<'_>, &'static Hint)>
{
    let on_map = || return map.model.markers.iter().filter(|marker| return marker.world.is_some() && !marker.is_left_out);
    // All with the look of one item, so that only the state tells them apart. One with
    // an icon of the game is there first: most marks of this map have one then.
    let open_first = || return on_map().filter(|marker| return Standing::of(marker) == Standing::Open).chain(on_map());
    let Some(first) = open_first().find(|marker| return marker.icon.is_some()).or_else(|| return open_first().next()) else
    {
        return Vec::new();
    };
    let open = if tells_when(map) { &hints::map::MARK_OPEN } else { &hints::map::MARK_MISSING };
    let words = [
        (Standing::Open, open),
        (Standing::Later, &hints::map::MARK_LATER),
        (Standing::InVain, &hints::map::MARK_IN_VAIN),
        (Standing::Done, &hints::map::MARK_DONE),
        (Standing::Missed, &hints::map::MARK_MISSED),
        (Standing::Unknown, &hints::map::MARK_UNKNOWN),
    ];
    let has = |standing: Standing| return on_map().any(|marker| return Standing::of(marker) == standing);
    let mut samples: Vec<(Sample<'_>, &'static Hint)> =
        words.into_iter().filter(|(standing, _)| return has(*standing)).map(|(standing, word)| return (Sample::Item(first, standing), word)).collect();
    samples.extend(on_map().find(|marker| return ending_ring(marker).is_some()).map(|marker| return (Sample::Ending(marker), &hints::map::MARK_ENDING)));
    samples.push((Sample::Shared(first), &hints::map::MARK_SHARED));
    if is_grouped
    {
        samples.push((Sample::Crowd, &hints::map::MARK_CROWD));
        samples.extend((has(Standing::Later) && has(Standing::Open)).then_some((Sample::WaitingCrowd, &hints::map::MARK_WAITING)));
    }
    return samples;
}

/// The marks in two columns. Words that need more than one have a line of their own.
pub(super) fn mark_legend(ui: &mut egui::Ui, map: &ShownMap, is_grouped: bool)
{
    let whole = ui.available_width();
    let ink = colors(ui).text;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.horizontal_wrapped(|ui| {
            for (sample, hint) in samples(map, is_grouped)
            {
                let letters = ui.painter().layout_no_wrap(hint.name.to_string(), egui::FontId::proportional(theme::SMALL_SIZE), ink);
                let width = if WORDS_FROM + letters.size().x <= whole / 2.0 { whole / 2.0 } else { whole };
                // Two halves may be a little more than the whole.
                let (cell, response) = ui.allocate_exact_size(vec2(width.floor(), ROW_HEIGHT), egui::Sense::hover());
                response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Label, true, hint.name));
                let middle = cell.center().y;
                draw_sample(ui.painter(), map, sample, pos2(cell.left() + WORDS_FROM / 2.0 - 3.0, middle));
                ui.painter().galley(pos2(cell.left() + WORDS_FROM, middle - letters.size().y / 2.0), letters, ink);
                response.explained(hint);
            }
        });
    });
}

fn draw_sample(painter: &egui::Painter, map: &ShownMap, sample: Sample<'_>, at: Pos2)
{
    match sample
    {
        Sample::Item(marker, standing) => look_of_marker(map, marker).paint_marker(painter, at, MARK, standing),
        Sample::Ending(marker) => draw_marker(painter, map, marker, at, MARK),
        Sample::Shared(marker) =>
        {
            look_of_marker(map, marker).paint_marker(painter, at, MARK, Standing::Open);
            draw_count(painter, pos2(at.x + MARK * 0.8, at.y - MARK * 0.8), 3);
        }
        Sample::Crowd => draw_sample_bubble(painter, map, at, false),
        Sample::WaitingCrowd => draw_sample_bubble(painter, map, at, true),
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;
    use super::super::super::first_of_kind::tests::too_hard;
    use crate::capabilities::world_map::MarkerState;

    fn words(map: &ShownMap, is_grouped: bool) -> Vec<&'static str>
    {
        return samples(map, is_grouped).into_iter().map(|(_, hint)| return hint.name).collect();
    }

    #[test]
    fn the_legend_has_only_the_marks_that_are_on_the_map()
    {
        let mut map = sample_map();
        for marker in &mut map.model.markers
        {
            (marker.state, marker.standing, marker.is_perhaps_missing) = (MarkerState::Missing, None, false);
        }
        assert_eq!(words(&map, false), ["Missing", "Several items at one place"]);
        assert_eq!(words(&map, true).last(), Some(&"Several places close together"));
        map.model.markers.first_mut().expect("the sample has markers").state = MarkerState::Done;
        assert_eq!(words(&map, false), ["Missing", "Done", "Several items at one place"]);
        map.model.markers.first_mut().expect("the sample has markers").standing = Some(too_hard());
        assert_eq!(words(&map, false).first(), Some(&"Can be done now"), "this game tells when");
        map.model.markers.clear();
        assert!(words(&map, true).is_empty());
    }
}
