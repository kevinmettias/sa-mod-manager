//! The game's own percentage as a bar of parts: each category is as wide as what it
//! adds, and filled as far as the save has it. So it shows where the rest is.

use eframe::egui::{self, CornerRadius, Rect, Stroke, pos2, vec2};
use super::region_table::WantedList;
use super::super::compact_text::as_sentence;
use super::super::super::theme::{self, colors};
use super::super::super::window::Checklist;
use crate::capabilities::progress::GameGain;

const HEIGHT: f32 = 10.0;
const GAP: f32 = 2.0;
/// A category that adds little is still seen, and can still be hit.
const LEAST_WIDTH: f32 = 3.0;
/// How far above and below the bar a pointer still hits it.
const REACH: f32 = 4.0;

/// One category of the bar.
struct GainPart<'a>
{
    category: &'a str,
    name: &'a str,
    gain: GameGain,
}

/// The categories that add something, where all of them together are the whole.
fn parts_of(checklist: &Checklist) -> Option<Vec<GainPart<'_>>>
{
    let gains = checklist.data.progress.whole_of_gains(&checklist.report)?;
    let parts = checklist.report.categories.iter().zip(gains).filter_map(|(category, gain)| {
        return Some(GainPart { category: &category.id, name: &category.name, gain: gain? });
    });
    return Some(parts.collect());
}

/// Where parts that add so much stand between `left` and `right`, each as its two sides.
fn sides_of(percents: &[f64], [left, right]: [f32; 2]) -> Vec<[f32; 2]>
{
    let whole: f64 = percents.iter().sum();
    // cast: allow a bar has a handful of parts, and a share needs no more precision than f32
    let (gaps, whole) = (GAP * percents.len().saturating_sub(1) as f32, whole.max(f64::MIN_POSITIVE) as f32);
    let room = (right - left - gaps).max(0.0);
    // cast: allow as above
    let wanted: Vec<f32> = percents.iter().map(|percent| return (room * *percent as f32 / whole).max(LEAST_WIDTH)).collect();
    let fitted = room / wanted.iter().sum::<f32>().max(f32::MIN_POSITIVE);
    let mut at = left;
    return wanted
        .into_iter()
        .map(|width| {
            let sides = [at, at + width * fitted];
            at = sides[1] + GAP;
            return sides;
        })
        .collect();
}

/// The bar, where the package knows what every category adds; `None` where not. A
/// click on a part asks for its list.
pub(super) fn gain_bar(ui: &mut egui::Ui, checklist: &Checklist) -> Option<Option<WantedList>>
{
    let parts = parts_of(checklist)?;
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), egui::Sense::hover());
    let response = ui.interact(bar.expand2(vec2(0.0, REACH)), ui.id().with("gain_bar"), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, "The game's percentage by category"));
    let percents: Vec<f64> = parts.iter().map(|part| return part.gain.percent).collect();
    let sides = sides_of(&percents, [bar.left(), bar.right()]);
    let pointer = response.hover_pos().map(|pointer| return pointer.x);
    let mut pointed = None;
    let colors = colors(ui);
    for (part, [left, right]) in parts.iter().zip(sides)
    {
        let is_pointed = pointer.is_some_and(|x| return x >= left - GAP * 0.5 && x < right + GAP * 0.5);
        let area = Rect::from_min_max(pos2(left, bar.top()), pos2(right, bar.bottom()));
        let corner = CornerRadius::same(2);
        ui.painter().rect_filled(area, corner, if is_pointed { colors.pressed } else { colors.line });
        // cast: allow a share needs no more precision than f32
        let share = (part.gain.reached / part.gain.percent.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0) as f32;
        if share > 0.0
        {
            let filled = Rect::from_min_max(area.min, pos2(left + (right - left) * share, bar.bottom()));
            ui.painter().rect_filled(filled, corner, colors.done);
        }
        if is_pointed
        {
            ui.painter().rect_stroke(area.expand(1.5), CornerRadius::same(3), Stroke::new(1.5_f32, colors.accent), egui::StrokeKind::Outside);
            pointed = Some(part);
        }
    }
    let Some(part) = pointed else
    {
        return Some(None);
    };
    let is_clicked = response.clicked();
    response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui_at_pointer(|ui| {
        ui.label(theme::strong(ui, part.name, theme::BODY_SIZE));
        ui.label(theme::muted(ui, as_sentence(&part.gain.in_words())));
        ui.label(theme::muted(ui, "A click lists what is left of it"));
    });
    return Some(is_clicked.then(|| return WantedList { region: None, category: Some(part.category.to_string()) }));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn each_part_is_as_wide_as_what_it_adds()
    {
        let sides = sides_of(&[50.0, 25.0, 25.0], [10.0, 214.0]);
        let widths: Vec<f32> = sides.iter().map(|[left, right]| return right - left).collect();
        assert_eq!(widths, [100.0, 50.0, 50.0]);
        assert_eq!(sides.first().map(|[left, _]| return *left), Some(10.0));
        assert_eq!(sides.last().map(|[_, right]| return *right), Some(214.0));
    }

    #[test]
    fn a_small_part_is_seen_and_all_stay_within_the_bar()
    {
        let sides = sides_of(&[98.5, 0.5, 0.5, 0.5], [0.0, 300.0]);
        assert!(sides.iter().all(|[left, right]| return right - left > 2.5), "{sides:?}");
        assert!(sides.last().is_some_and(|[_, right]| return (*right - 300.0).abs() < 0.01), "{sides:?}");
        let are_apart = sides.iter().zip(sides.iter().skip(1)).all(|([_, end], [start, _])| return start > end);
        assert!(are_apart, "{sides:?}");
        assert!(sides_of(&[], [0.0, 300.0]).is_empty());
    }
}
