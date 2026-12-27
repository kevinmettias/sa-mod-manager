//! Where the files of a mod go: from which of its folders, to which place in
//! the game, and as what kind. A change is kept once it is saved.

use eframe::egui::{self, CornerRadius, Margin, Rect, vec2};
use crate::views::switch::switch_line;
use super::super::page_parts::{text_field, picker};
use std::path::Path;
use super::super::super::state::ModConfigItem;
use super::super::super::window::ManagerWindow;
use super::super::icons::{ICON_BUTTON_SIDE, ICON_SIDE, Icon, Weight, labeled_button};
use super::super::switch::switch;
use super::{ModInstallRootJson, PROFILE_COMBO_WIDTH};
use crate::theme::{self, colors};

const SWITCH_ROOM: f32 = 40.0;

/// A path field is not narrower than this.
const NARROWEST_FIELD: f32 = 110.0;

impl ManagerWindow
{
    pub(super) fn install_locations(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        if item.config.install_roots.is_empty()
        {
            ui.colored_label(colors(ui).warning, "Nothing was recognized in this package, so nothing of it would reach the game.");
            return;
        }
        let kinds = self.install_kind_options();
        for (index, saved) in item.config.install_roots.iter().enumerate()
        {
            let key = location_key(&item.path, index);
            let edit = self.mod_root_edits.entry(key.clone()).or_insert_with(|| return saved.clone());
            let ask = location_card(ui, &key, edit, saved, &kinds);
            match ask
            {
                Some(LocationAsk::Undo) => *edit = saved.clone(),
                Some(LocationAsk::Save) =>
                {
                    // What was refused stays in the fields, to be corrected.
                    let wanted = edit.clone();
                    if self.should_save_mod_install_root(&item.path, index, wanted)
                    {
                        self.mod_root_edits.remove(&key);
                    }
                }
                None =>
                {}
            }
        }
    }

    /// The kinds that the game's package has a place for, and their other names.
    fn install_kind_options(&self) -> Vec<String>
    {
        let context = crate::game::GameContext::resolve(&self.game_root());
        let mut options = std::collections::BTreeSet::new();
        if let Some(spec) = context.placement_spec()
        {
            options.extend(spec.destinations.keys().map(|destination| return destination.as_str().to_string()));
            options.extend(spec.destination_aliases.keys().cloned());
        }
        if options.is_empty()
        {
            options.extend(crate::settings::content_category_rules().iter().flat_map(|rule| return rule.match_kinds.iter().cloned()));
        }
        return options.into_iter().collect();
    }
}

fn location_key(config: &Path, index: usize) -> String
{
    return format!("{}#{index}", config.display());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LocationAsk
{
    Save,
    Undo,
}

fn is_changed(edit: &ModInstallRootJson, saved: &ModInstallRootJson) -> bool
{
    return (&edit.source, &edit.target, &edit.kind) != (&saved.source, &saved.target, &saved.kind)
        || (edit.enabled, edit.optional) != (saved.enabled, saved.optional);
}

/// One place: its switch, the folder in the mod and the one in the game, and
/// what kind of content it is.
fn location_card(ui: &mut egui::Ui, key: &str, edit: &mut ModInstallRootJson, saved: &ModInstallRootJson, kinds: &[String]) -> Option<LocationAsk>
{
    let frame = egui::Frame::new()
        .fill(colors(ui).raised)
        .corner_radius(CornerRadius::same(theme::CONTROL_CORNER))
        .inner_margin(Margin::symmetric(10, 8));
    let shown = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        ui.horizontal(|ui| {
            let (area, _) = ui.allocate_exact_size(vec2(SWITCH_ROOM, ICON_BUTTON_SIDE), egui::Sense::hover());
            let name = format!("Install {}", edit.source);
            if location_switch(ui, area, key, edit.enabled, &name).on_hover_text("Whether these files go to the game").clicked()
            {
                edit.enabled = !edit.enabled;
            }
            let field = ((ui.available_width() - ICON_SIDE - 16.0) / 2.0 - 10.0).max(NARROWEST_FIELD);
            let path = |text| return text_field(text).desired_width(field).margin(Margin::symmetric(8, 5));
            ui.add(path(&mut edit.source)).on_hover_text("The folder or file in the mod");
            let ink = colors(ui).faint;
            Icon::ChevronRight.show(ui, ICON_SIDE, ink);
            ui.add(path(&mut edit.target)).on_hover_text("Where it goes in the game's folder. A dot is the folder itself");
        });
        return ui.horizontal_wrapped(|ui| {
            ui.add_space(SWITCH_ROOM + 8.0);
            picker(("location_kind", key)).selected_text(edit.kind.clone()).width(PROFILE_COMBO_WIDTH).show_ui(ui, |ui| {
                for kind in kinds
                {
                    ui.selectable_value(&mut edit.kind, kind.clone(), kind);
                }
            });
            switch_line(ui, &mut edit.optional, "May be missing").on_hover_text("The mod still installs when these files are not in its package");
            if !is_changed(edit, saved)
            {
                return None;
            }
            let is_saved = labeled_button(ui, Icon::Check, "Save", Weight::Main).clicked();
            let is_undone = labeled_button(ui, Icon::Close, "Undo", Weight::Plain).clicked();
            return if is_saved { Some(LocationAsk::Save) } else { is_undone.then_some(LocationAsk::Undo) };
        });
    });
    return shown.inner.inner;
}

fn location_switch(ui: &mut egui::Ui, area: Rect, key: &str, is_on: bool, name: &str) -> egui::Response
{
    return switch(ui, area, egui::Id::new(("location_switch", key)), is_on, name);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn saving_is_offered_only_for_a_change()
    {
        let saved = ModInstallRootJson {
            source: "data".to_string(),
            target: ".".to_string(),
            kind: "root".to_string(),
            enabled: true,
            optional: false,
        };
        assert!(!is_changed(&saved.clone(), &saved));
        assert!(is_changed(&ModInstallRootJson { target: "models".to_string(), ..saved.clone() }, &saved));
        assert!(is_changed(&ModInstallRootJson { enabled: false, ..saved.clone() }, &saved));
    }
}
