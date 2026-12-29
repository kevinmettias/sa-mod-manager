//! Where the files of a mod go: from which of its folders, to which place in
//! the game, and as what kind. A change is kept once it is saved.

use eframe::egui::{self, CornerRadius, FontId, Margin, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use crate::views::switch::switch_line;
use super::super::page_parts::{text_field, picker};
use std::path::Path;
use super::super::super::state::ModConfigItem;
use super::super::super::window::ManagerWindow;
use super::super::cards::paint_fold_mark;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{ICON_SIDE, Icon, Weight, labeled_button};
use super::super::mod_tile::cut;
use super::super::switch::switch;
use super::{ModInstallRootJson, PROFILE_COMBO_WIDTH};
use crate::theme::{self, colors};

const LINE_HEIGHT: f32 = 38.0;
const SWITCH_ROOM: f32 = 40.0;

/// The room between the edge of a place and what stands in it.
const INSET: f32 = 10.0;

/// A path field is not narrower than this.
const NARROWEST_FIELD: f32 = 110.0;

impl ManagerWindow
{
    pub(in crate::views) fn install_locations(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        if item.config.install_roots.is_empty()
        {
            let words = "Nothing was recognized in this package, so nothing of it would reach the game.";
            ui.colored_label(colors(ui).warning, words).explained(&hints::mods::NOTHING_RECOGNIZED);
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
                Some(LocationAsk::Switch) =>
                {
                    // At once, and without what else is typed and not saved yet.
                    let wanted = ModInstallRootJson { enabled: !saved.enabled, ..saved.clone() };
                    let is_on = wanted.enabled;
                    if self.should_save_mod_install_root(&item.path, index, wanted)
                        && let Some(edit) = self.mod_root_edits.get_mut(&key)
                    {
                        edit.enabled = is_on;
                    }
                }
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
    Switch,
    Save,
    Undo,
}

fn is_changed(edit: &ModInstallRootJson, saved: &ModInstallRootJson) -> bool
{
    return (&edit.source, &edit.target, &edit.kind) != (&saved.source, &saved.target, &saved.kind)
        || (edit.enabled, edit.optional) != (saved.enabled, saved.optional);
}

/// One place: a line that says what goes where, and below it, once it is
/// opened, the fields to change it.
fn location_card(ui: &mut egui::Ui, key: &str, edit: &mut ModInstallRootJson, saved: &ModInstallRootJson, kinds: &[String]) -> Option<LocationAsk>
{
    let frame = egui::Frame::new().fill(colors(ui).raised).corner_radius(CornerRadius::same(theme::CONTROL_CORNER));
    let shown = frame.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
        let open_id = egui::Id::new(("location_open", key));
        let was_open = ui.data(|data| return data.get_temp::<bool>(open_id)).unwrap_or(false);
        // What is typed and not saved yet stays in sight.
        let is_pinned = is_changed(edit, saved);
        let openness = ui.ctx().animate_bool_responsive(open_id, was_open || is_pinned);
        let line = location_line(ui, saved, key, openness);
        if line.is_opened
        {
            ui.data_mut(|data| data.insert_temp(open_id, !was_open));
        }
        let asked = if was_open || is_pinned { location_fields(ui, key, edit, saved, kinds) } else { None };
        return if line.is_switched { Some(LocationAsk::Switch) } else { asked };
    });
    return shown.inner;
}

/// What was clicked of a line.
struct LineClicks
{
    is_opened: bool,
    is_switched: bool,
}

fn location_line(ui: &mut egui::Ui, saved: &ModInstallRootJson, key: &str, openness: f32) -> LineClicks
{
    let (area, line) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::click());
    let place = place_words(&saved.target);
    let spoken = format!("{} goes to {place}", saved.source);
    line.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::CollapsingHeader, true, openness > 0.5, &spoken));
    let colors = colors(ui);
    let is_near = line.hovered() || line.has_focus();
    if is_near
    {
        ui.painter().rect_filled(area, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.raised, colors.hovered, 0.7));
    }
    if line.has_focus()
    {
        ui.painter().rect_stroke(area, CornerRadius::same(theme::CONTROL_CORNER), Stroke::new(1.5_f32, colors.accent), StrokeKind::Inside);
    }
    let middle = area.center().y;
    let left = area.left() + INSET;
    let switch_area = Rect::from_min_max(pos2(left, area.top()), pos2(left + SWITCH_ROOM, area.bottom()));
    let name = format!("Install {}", saved.source);
    let id = egui::Id::new(("location_switch", key));
    let now = if saved.enabled { "On: they go into the game" } else { "Off: they are left out" };
    let switched = switch(ui, switch_area, id, saved.enabled, &name).explained(hints::mods::PLACE_SWITCH.now(now));

    let end = area.right() - INSET;
    paint_fold_mark(ui.painter(), pos2(end - 6.0, middle), openness, if is_near { colors.text } else { colors.muted });
    let small = FontId::proportional(theme::SMALL_SIZE);
    let kind = cut(ui, &kind_words(&saved.kind), small.clone(), colors.faint, 160.0);
    let kind_at = end - 22.0 - kind.size().x;
    ui.painter().galley(pos2(kind_at, middle - kind.size().y / 2.0), kind, colors.faint);

    let from = switch_area.right() + 8.0;
    let room = (kind_at - 16.0 - from - ICON_SIDE - 12.0).max(0.0);
    let (ink, quiet) = if saved.enabled { (colors.text, colors.muted) } else { (colors.faint, colors.faint) };
    let source = cut(ui, &saved.source, FontId::proportional(theme::BODY_SIZE), ink, room * 0.55);
    let arrow_at = from + source.size().x + 6.0 + ICON_SIDE / 2.0;
    let target_at = arrow_at + ICON_SIDE / 2.0 + 6.0;
    let target = cut(ui, place, small, quiet, kind_at - 16.0 - target_at);
    ui.painter().galley(pos2(from, middle - source.size().y / 2.0), source, ink);
    Icon::ChevronRight.paint(ui.painter(), pos2(arrow_at, middle), ICON_SIDE * 0.8, colors.faint);
    ui.painter().galley(pos2(target_at, middle - target.size().y / 2.0), target, quiet);
    let is_switched = switched.clicked();
    let line = line.on_hover_cursor(egui::CursorIcon::PointingHand).explained(hints::mods::PLACE_LINE.now(&spoken));
    let is_opened = line.clicked();
    return LineClicks { is_opened, is_switched };
}

/// A place in the game in words: a dot is the folder itself.
fn place_words(target: &str) -> &str
{
    return if matches!(target.trim(), "" | "." | "./") { "the game's folder" } else { target };
}

/// The kind of files in words. The kinds of a game have the names that its package
/// gives them; the others are those of the manager itself.
fn kind_words(kind: &str) -> String
{
    let own = match kind.trim().to_ascii_lowercase().as_str()
    {
        "bootstrap" => "Loaded before the game",
        "direct" | "direct-managed" | "root" => "Files of the game",
        _ => "",
    };
    if !own.is_empty()
    {
        return own.to_string();
    }
    let rules = crate::settings::content_category_rules();
    let named = rules.iter().find(|rule| return rule.match_kinds.iter().any(|known| return known.eq_ignore_ascii_case(kind)));
    return named.map_or_else(|| return kind.to_string(), |rule| return rule.label.clone());
}

/// The same in the list to choose from, where two kinds with the same words are
/// told apart by the name that the package's files use.
fn kind_choice(kind: &str) -> String
{
    let words = kind_words(kind);
    return if words.eq_ignore_ascii_case(kind) { words } else { format!("{words} ({kind})") };
}

fn location_fields(ui: &mut egui::Ui, key: &str, edit: &mut ModInstallRootJson, saved: &ModInstallRootJson, kinds: &[String]) -> Option<LocationAsk>
{
    let margin = Margin { left: 58, right: 10, top: 2, bottom: 10 };
    let shown = egui::Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
        ui.horizontal(|ui| {
            let field = ((ui.available_width() - ICON_SIDE - 16.0) / 2.0 - 10.0).max(NARROWEST_FIELD);
            let path = |text| return text_field(text).desired_width(field).margin(Margin::symmetric(8, 5));
            ui.add(path(&mut edit.source)).explained(&hints::mods::PLACE_SOURCE);
            let ink = colors(ui).faint;
            Icon::ChevronRight.show(ui, ICON_SIDE, ink);
            ui.add(path(&mut edit.target)).explained(&hints::mods::PLACE_TARGET);
        });
        return ui.horizontal_wrapped(|ui| {
            let list = picker(("location_kind", key)).selected_text(kind_choice(&edit.kind)).width(PROFILE_COMBO_WIDTH).show_ui(ui, |ui| {
                for kind in kinds
                {
                    let name = kind_choice(kind);
                    ui.selectable_value(&mut edit.kind, kind.clone(), &name).explained(hints::mods::PLACE_KIND_CHOICE.named(&name));
                }
            });
            list.response.explained(hints::mods::PLACE_KIND.now(kind_words(&edit.kind)));
            switch_line(ui, &mut edit.optional, "May be missing").explained(&hints::mods::MAY_BE_MISSING);
            if !is_changed(edit, saved)
            {
                return None;
            }
            let is_saved = labeled_button(ui, Icon::Check, "Save", Weight::Main).explained(&hints::mods::PLACE_SAVE).clicked();
            let is_undone = labeled_button(ui, Icon::Close, "Undo", Weight::Plain).explained(&hints::mods::PLACE_UNDO).clicked();
            return if is_saved { Some(LocationAsk::Save) } else { is_undone.then_some(LocationAsk::Undo) };
        });
    });
    return shown.inner.inner;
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

    #[test]
    fn a_kind_is_told_in_words()
    {
        assert_eq!(kind_words("bootstrap"), "Loaded before the game");
        assert_eq!(kind_words("something-new"), "something-new", "what nobody has words for keeps its name");
        assert_eq!(kind_choice("something-new"), "something-new");
        assert_ne!(kind_choice("direct"), kind_choice("root"), "the choices are told apart");
    }

    #[test]
    fn the_folder_of_the_game_is_called_so()
    {
        assert_eq!(place_words("."), "the game's folder");
        assert_eq!(place_words("models/cars"), "models/cars");
    }
}
