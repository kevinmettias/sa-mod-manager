//! The ordered list of the profile's mods with its dividers. Drawing only
//! gathers what was asked for; it is carried out once the list is drawn.

use eframe::egui::{self, Color32};
use super::super::super::window::ManagerWindow;
use super::super::scroll_fade::show_faded;
use super::super::drag_reorder::{CarriedMod, draw_carried, landing_on, move_in_list, place_after_move};
use super::super::hint::Explained;
use super::super::hints;
use super::flags::FlagSources;
use super::row::{ModRow, ROW_GAP, RowAsk};
use super::separators::{Divider, DividerAsk, folded_places, group_of};
use super::{BTreeSet, ProfileModActivation, ProfileModEntry, Separator, meta_color};
use crate::actions::ContentFocus;
use crate::theme;

/// What was asked for in one frame.
#[derive(Default)]
pub(super) struct OrderListAsks
{
    /// Of the mod with this id.
    pub(super) row: Option<(String, RowAsk)>,
    /// The ids in their new order.
    pub(super) order: Option<Vec<String>>,
    /// Of the divider with this id.
    pub(super) divider: Option<(String, DividerAsk)>,
    pub(super) shows_all: bool,
}

impl ManagerWindow
{
    /// The mods in the order they load, those that pass the filter where one is
    /// set. `visible` is `None` without one.
    pub(super) fn mod_order_list(&mut self, ui: &mut egui::Ui, entries: &[ProfileModEntry], visible: Option<&BTreeSet<String>>)
    {
        let asks = self.draw_order_list(ui, entries, visible);
        self.carry_out(asks);
    }

    pub(super) fn draw_order_list(
        &mut self,
        ui: &mut egui::Ui,
        entries: &[ProfileModEntry],
        visible: Option<&BTreeSet<String>>,
    ) -> OrderListAsks
    {
        let mut asks = OrderListAsks::default();
        if visible.is_some_and(BTreeSet::is_empty)
        {
            asks.shows_all = no_match(ui);
            return asks;
        }
        // With a filter set, a gap between two rows is no place in the order.
        let can_move = visible.is_none();
        let folded = {
            let separators: &[Separator] = if can_move { &self.separators } else { &[] };
            folded_places(separators, &self.collapsed_separators, entries.len())
        };
        // The pictures need all of `self`, the scans below only a look at it.
        let presentations = self.mod_row_presentations(ui.ctx(), entries, visible, &folded);
        let separators: &[Separator] = if can_move { &self.separators } else { &[] };
        let flags = FlagSources {
            overwrite: self.content.overwrite.as_ref(),
            content: self.content.flags.as_ref(),
            compatibility: self.content.game_compat.as_ref(),
            updates: self.content.updates.as_ref(),
        };
        let enabled: Vec<bool> = if separators.is_empty() { Vec::new() } else { entries.iter().map(|entry| return entry.enabled).collect() };
        let mut renaming = self.separator_edit.clone();
        let mut landed = None;
        show_faded(ui, egui::ScrollArea::vertical().id_salt("mod_order").auto_shrink([false, false]), |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            let list_top = ui.cursor().top();
            let mut dividers_at = |ui: &mut egui::Ui, asks: &mut OrderListAsks, is_here: &dyn Fn(usize) -> bool| {
                for separator in separators.iter().filter(|separator| return is_here(separator.position))
                {
                    let divider = Divider {
                        separator,
                        group: group_of(separators, separator, &enabled),
                        is_folded: self.collapsed_separators.contains(&separator.id),
                        count: entries.len(),
                    };
                    if let Some(ask) = divider.show(ui, &mut renaming)
                    {
                        asks.divider = Some((separator.id.clone(), ask));
                    }
                }
            };
            for (rank, entry) in entries.iter().enumerate()
            {
                dividers_at(ui, &mut asks, &|position| return position == rank);
                let Some((display, picture, _)) = presentations.get(rank).and_then(Option::as_ref) else
                {
                    continue;
                };
                let (label, has_note) = self.mod_meta.get(&entry.id).map(|meta| return (meta.color.as_deref().and_then(meta_color), !meta.note.trim().is_empty())).unwrap_or_default();
                let row = ModRow { entry, display, picture: *picture, label, has_note, flags, rank, count: entries.len(), can_move };
                let (response, ask) = row.show(ui, list_top);
                if let Some(ask) = ask
                {
                    asks.row = Some((entry.id.clone(), ask));
                }
                landed = landing_on(ui, &response, rank).or(landed);
            }
            dividers_at(ui, &mut asks, &|position| return position >= entries.len());
            if let Some(carried) = egui::DragAndDrop::payload::<CarriedMod>(ui.ctx())
                && let Some((display, _, _)) = presentations.get(carried.0).and_then(Option::as_ref)
            {
                draw_carried(ui, &display.title);
            }
        });
        // The ids are only wanted when a row was moved; every frame copies none.
        if landed.is_some() || matches!(&asks.row, Some((_, RowAsk::MoveTo(_))))
        {
            let ids: Vec<String> = entries.iter().map(|entry| return entry.id.clone()).collect();
            if let Some((from, gap)) = landed
            {
                asks.order = place_after_move(from, gap).map(|to| return move_in_list(&ids, from, to));
            }
            if let Some((id, RowAsk::MoveTo(target))) = &asks.row
                && let Some(from) = ids.iter().position(|other| return other == id)
            {
                asks.order = Some(move_in_list(&ids, from, *target));
            }
        }
        self.separator_edit = renaming;
        return asks;
    }

    fn carry_out(&mut self, asks: OrderListAsks)
    {
        if asks.shows_all
        {
            self.show_all_mods();
        }
        if let Some(order) = asks.order
        {
            self.reorder_profile_mods(order);
        }
        match asks.row
        {
            Some((id, RowAsk::Enable(is_on))) =>
            {
                self.set_mod_activation(&id, if is_on { ProfileModActivation::Enabled } else { ProfileModActivation::Disabled });
            }
            Some((id, RowAsk::Details)) => self.open_mod_details(&id),
            Some((id, RowAsk::Files)) => self.focus_mod_in_content(&id, ContentFocus::AllFiles),
            Some((id, RowAsk::Conflicts)) => self.focus_mod_in_content(&id, ContentFocus::ConflictsOnly),
            Some((id, RowAsk::Remove)) => self.request_remove_mod(&id),
            // The new order is written above.
            Some((_, RowAsk::MoveTo(_))) | None => {}
        }
        match asks.divider
        {
            Some((id, DividerAsk::Fold)) => self.toggle_separator_collapsed(&id),
            Some((id, DividerAsk::StartRename)) =>
            {
                let separator = self.separators.iter().find(|separator| return separator.id == id);
                self.separator_edit = separator.map(|separator| return (id, separator.name.clone()));
            }
            Some((id, DividerAsk::Rename(name))) => self.rename_separator(&id, name),
            Some((id, DividerAsk::MoveTo(position))) => self.move_separator(&id, position),
            Some((id, DividerAsk::Remove)) => self.remove_separator(&id),
            None => {}
        }
    }
}

/// Said in place of an empty list. Returns whether to show every mod again.
fn no_match(ui: &mut egui::Ui) -> bool
{
    ui.add_space(48.0);
    return ui
        .vertical_centered(|ui| {
            ui.label(theme::strong(ui, "No mod matches", theme::SUBTITLE_SIZE));
            ui.label(theme::muted(ui, "Nothing in this profile fits the search and the filters."));
            ui.add_space(6.0);
            return ui.button("Show all mods").explained(&hints::mods::SHOW_ALL_MODS).clicked();
        })
        .inner;
}

#[cfg(test)]
mod tests;
