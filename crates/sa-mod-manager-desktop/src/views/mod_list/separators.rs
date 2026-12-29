//! The dividers of the order list: a name over the mods below it, that can be
//! folded, renamed, moved and removed.

use eframe::egui::{self, Align, CornerRadius, Layout, Rangef, Rect, Stroke, pos2, vec2};
use super::super::hint::Explained;
use super::super::hints;
use super::super::page_parts::text_field;
use super::super::icons::{Icon, icon_button};
use super::{BTreeSet, Separator};
use crate::theme::{self, colors};

const DIVIDER_HEIGHT: f32 = 34.0;
const NAME_FIELD_WIDTH: f32 = 220.0;

/// How much of the buttons shows while the pointer is elsewhere.
const RESTING: f32 = 0.25;

/// What was asked of a divider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DividerAsk
{
    Fold,
    StartRename,
    Rename(String),
    /// Before the mod at this place, counted from 0.
    MoveTo(usize),
    Remove,
}

/// The mods between a divider and the next one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Group
{
    pub(super) all: usize,
    pub(super) on: usize,
}

pub(super) struct Divider<'a>
{
    pub(super) separator: &'a Separator,
    pub(super) group: Group,
    pub(super) is_folded: bool,
    /// How many mods the list has, so a divider does not go past them.
    pub(super) count: usize,
}

impl Divider<'_>
{
    /// Draw the divider. `renaming` holds the id of the divider that gets a new
    /// name, and the name as typed so far.
    pub(super) fn show(&self, ui: &mut egui::Ui, renaming: &mut Option<(String, String)>) -> Option<DividerAsk>
    {
        let mut ask = None;
        let place = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), DIVIDER_HEIGHT));
        let is_near = ui.rect_contains_pointer(place);
        let near = ui.ctx().animate_bool_responsive(egui::Id::new(("mod_divider", &self.separator.id)), is_near);
        ui.allocate_ui_with_layout(place.size(), Layout::left_to_right(Align::Center), |ui| {
            let (icon, hint) = if self.is_folded
            {
                (Icon::ChevronRight, &hints::mods::UNFOLD_PART)
            }
            else
            {
                (Icon::ChevronDown, &hints::mods::FOLD_PART)
            };
            if icon_button(ui, icon, hint).clicked()
            {
                ask = Some(DividerAsk::Fold);
            }
            match renaming.as_mut().filter(|(id, _)| return *id == self.separator.id)
            {
                Some((_, name)) => ask = name_field(ui, name).or(ask.take()),
                None =>
                {
                    let name = ui.label(theme::strong(ui, &self.separator.name, theme::BODY_SIZE));
                    name.explained(hints::mods::DIVIDER.named(&self.separator.name));
                    let on = format!("{} of {} on", self.group.on, self.group.all);
                    ui.label(theme::muted(ui, &on)).explained(hints::mods::PART_ON.now(&on));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Always there for the keyboard, and plain once the pointer is near.
                ui.scope(|ui| {
                    ui.multiply_opacity(egui::lerp(RESTING..=1.0, near));
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ask = self.buttons(ui).or(ask.take());
                });
                let line = ui.available_rect_before_wrap();
                let span = Rangef::new(line.left() + 4.0, line.right() - 4.0);
                if span.min < span.max
                {
                    ui.painter().hline(span, line.center().y, Stroke::new(1.0_f32, colors(ui).line));
                }
            });
        });
        return ask;
    }

    /// From right to left.
    fn buttons(&self, ui: &mut egui::Ui) -> Option<DividerAsk>
    {
        let mut ask = None;
        let position = self.separator.position;
        for (icon, hint, own) in [
            (Icon::Remove, &hints::mods::REMOVE_DIVIDER, DividerAsk::Remove),
            (Icon::ChevronDown, &hints::mods::DIVIDER_DOWN, DividerAsk::MoveTo(position.saturating_add(1).min(self.count))),
            (Icon::ChevronUp, &hints::mods::DIVIDER_UP, DividerAsk::MoveTo(position.saturating_sub(1))),
            (Icon::Edit, &hints::mods::RENAME_DIVIDER, DividerAsk::StartRename),
        ]
        {
            if icon_button(ui, icon, hint).clicked()
            {
                ask = Some(own);
            }
        }
        return ask;
    }
}

/// The name while it is typed. Enter and the tick keep it.
fn name_field(ui: &mut egui::Ui, name: &mut String) -> Option<DividerAsk>
{
    let field = ui.add(text_field(name).desired_width(NAME_FIELD_WIDTH)).explained(&hints::mods::DIVIDER_NAME);
    let is_entered = field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
    let is_kept = icon_button(ui, Icon::Check, &hints::mods::KEEP_NAME).clicked();
    let (left, right, bottom) = (field.rect.left(), field.rect.right(), field.rect.bottom());
    let under = Rect::from_min_max(pos2(left, bottom), pos2(right, bottom + 2.0));
    ui.painter().rect_filled(under, CornerRadius::same(1), colors(ui).accent);
    return (is_entered || is_kept).then(|| return DividerAsk::Rename(name.clone()));
}

/// Where the part under a divider ends: at the next divider, or with the list.
fn end_of(separators: &[Separator], separator: &Separator, count: usize) -> usize
{
    let below = separators.iter().map(|other| return other.position).filter(|position| return *position > separator.position);
    return below.min().unwrap_or(count).min(count);
}

/// How many mods lie under a divider, and how many of them are on.
pub(super) fn group_of(separators: &[Separator], separator: &Separator, enabled: &[bool]) -> Group
{
    let count = enabled.len();
    let part = enabled.get(separator.position.min(count)..end_of(separators, separator, count)).unwrap_or_default();
    return Group { all: part.len(), on: part.iter().filter(|is_on| return **is_on).count() };
}

/// The places in the order that folded dividers hide.
pub(super) fn folded_places(separators: &[Separator], folded: &BTreeSet<String>, count: usize) -> BTreeSet<usize>
{
    return separators
        .iter()
        .filter(|separator| return folded.contains(&separator.id))
        .flat_map(|separator| return separator.position.min(count)..end_of(separators, separator, count))
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn separator(id: &str, position: usize) -> Separator
    {
        return Separator { id: id.to_string(), name: id.to_string(), position };
    }

    #[test]
    fn a_folded_divider_hides_the_mods_down_to_the_next_one()
    {
        let separators = [separator("maps", 1), separator("cars", 3)];
        let folded = |id: &str| return folded_places(&separators, &BTreeSet::from([id.to_string()]), 5);
        assert_eq!(folded("maps"), BTreeSet::from([1, 2]));
        assert_eq!(folded("cars"), BTreeSet::from([3, 4]));
        assert!(folded("nothing").is_empty());
    }

    #[test]
    fn a_divider_counts_its_own_mods()
    {
        let separators = [separator("maps", 1), separator("cars", 3), separator("end", 9)];
        let enabled = [true, true, false, true, true];
        let [maps, cars, end] = &separators;
        assert_eq!(group_of(&separators, maps, &enabled), Group { all: 2, on: 1 });
        assert_eq!(group_of(&separators, cars, &enabled), Group { all: 2, on: 2 });
        assert_eq!(group_of(&separators, end, &enabled), Group { all: 0, on: 0 });
    }
}
