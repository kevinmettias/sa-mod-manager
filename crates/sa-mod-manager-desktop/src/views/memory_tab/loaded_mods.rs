//! Which plugins of the mods the running game has loaded, and why others are missing.

use eframe::egui::{self, Label, RichText};
use super::super::cards::fold;
use super::super::hint::Explained;
use super::super::hints::memory as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{code_line_height, counted, notice, titled_card, told};
use super::super::super::window::MemoryPanelState;
use super::changed_code::who;
use crate::theme::{self, colors};
use crate::workspace::game_memory::changed_code::Author;
use crate::workspace::game_memory::loaded_mods::{LoadedMods, Plugin};

const LIST_HEIGHT: f32 = 200.0;

pub(super) fn card(ui: &mut egui::Ui, panel: &mut MemoryPanelState, is_open: bool, title_of: &dyn Fn(&str) -> String)
{
    titled_card(ui, Icon::Content, &hints::LOADED_MODS, |ui| {
        if panel.asking_loaded.is_some()
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(theme::muted(ui, "Looking which files the game has loaded"));
            });
            return;
        }
        told(ui, "A plugin can be in its place and still not be loaded, and the game does not say so. This tells which one is missing, and why");
        let words = if panel.loaded_mods.is_some() { "Look again" } else { hints::LOOK_LOADED.name };
        let why_not = if is_open { "" } else { "The game is not running." };
        ui.add_enabled_ui(is_open, |ui| {
            if labeled_button(ui, Icon::Eye, words, Weight::Plain).explained(hints::LOOK_LOADED.named(words).refused(why_not)).clicked()
            {
                panel.look_loaded(ui.ctx());
            }
        });
        if let Some(found) = &panel.loaded_mods
        {
            answer(ui, found, title_of);
        }
    });
}

fn answer(ui: &mut egui::Ui, found: &LoadedMods, title_of: &dyn Fn(&str) -> String)
{
    let name_of = |plugin: &Plugin| return who(&Author::OfGame { file: plugin.file.clone(), mod_id: plugin.mod_id.clone() }, title_of);
    let (loaded, all) = (found.count_loaded(), found.plugins.len());
    if all == 0
    {
        told(ui, "The active profile has no plugin");
    }
    else if loaded == all
    {
        notice(ui, Icon::Check, colors(ui).done, &format!("All {} are loaded", counted(all, "plugin", "plugins")));
    }
    else if found.is_loader_missing()
    {
        notice(ui, Icon::Warning, colors(ui).warning, &format!("Not one of {} is loaded, so their loader is missing or does not work", counted(all, "plugin", "plugins")));
    }
    else
    {
        ui.label(theme::strong(ui, format!("{loaded} of {} are loaded", counted(all, "plugin", "plugins")), theme::SMALL_SIZE));
    }
    for plugin in found.plugins.iter().filter(|plugin| return !plugin.is_loaded)
    {
        let why = match plugin.reasons.as_slice()
        {
            // What is wrong is said above already, and is the same for all of them.
            [] if found.is_loader_missing() => String::new(),
            [] => ": its file says nothing against it. Its loader left it out, or it ended itself. The log of the loader may tell".to_string(),
            reasons => format!(": {}", reasons.join("; ")),
        };
        notice(ui, Icon::Warning, colors(ui).warning, &format!("{}{why}", name_of(plugin))).explained(&hints::A_MISSING_PLUGIN);
    }
    let foreign: Vec<String> = found.others.iter().filter(|other| return matches!(other.from, Author::Outside { .. })).map(|other| return other.path.clone()).collect();
    let of_game: Vec<String> = found.others.iter().filter(|other| return !matches!(other.from, Author::Outside { .. })).map(|other| return who(&other.from, title_of)).collect();
    let there: Vec<String> = found.plugins.iter().filter(|plugin| return plugin.is_loaded).map(name_of).collect();
    for (id, hint, files) in [("loaded", &hints::LOADED_PLUGINS, there), ("foreign", &hints::FOREIGN_FILES, foreign), ("of_game", &hints::FILES_OF_THE_GAME, of_game)]
    {
        if files.is_empty()
        {
            continue;
        }
        let title = RichText::new(format!("{} ({})", hint.name, files.len())).size(theme::SMALL_SIZE);
        fold(title).id_salt(("memory_loaded", id)).show(ui, |ui| {
            let height = code_line_height(ui);
            egui::ScrollArea::vertical().id_salt(("memory_loaded_list", id)).max_height(LIST_HEIGHT).min_scrolled_height(LIST_HEIGHT).auto_shrink([false, true]).show_rows(ui, height, files.len(), |ui, rows| {
                for file in files.get(rows).unwrap_or_default()
                {
                    ui.add(Label::new(RichText::new(file).size(theme::SMALL_SIZE)).truncate());
                }
            });
        }).header_response.explained(hint);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::game_memory::loaded_mods::OtherFile;

    fn texts_in(shape: &egui::Shape, texts: &mut Vec<String>)
    {
        match shape
        {
            egui::Shape::Text(text) => texts.push(text.galley.text().to_string()),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts_in(shape, texts)),
            _ => {}
        }
    }

    fn told_of(found: LoadedMods) -> Vec<String>
    {
        let context = egui::Context::default();
        let mut panel = MemoryPanelState::default();
        panel.loaded_mods = Some(found);
        let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 900.0)));
        let output = context.run(egui::RawInput { screen_rect, ..Default::default() }, |context| {
            egui::CentralPanel::default().show(context, |ui| card(ui, &mut panel, true, &|id| return format!("The {id}")));
        });
        let mut texts = Vec::new();
        output.shapes.iter().for_each(|clipped| texts_in(&clipped.shape, &mut texts));
        return texts;
    }

    fn plugin(file: &str, is_loaded: bool, reasons: &[&str]) -> Plugin
    {
        return Plugin { file: file.to_string(), mod_id: Some("one-pack".to_string()), is_loaded, reasons: reasons.iter().map(|reason| return (*reason).to_string()).collect() };
    }

    #[test]
    fn a_plugin_that_is_missing_is_told_with_its_reason()
    {
        let overlay = OtherFile { path: "elsewhere/overlay.lib".to_string(), from: Author::Outside { file: "overlay.lib".to_string() } };
        let texts = told_of(LoadedMods { plugins: vec![plugin("one.plug", false, &["it needs sound.lib"]), plugin("two.plug", false, &[]), plugin("three.plug", true, &[])], others: vec![overlay] });
        let has = |words: &str| return texts.iter().any(|text| return text.contains(words));
        assert!(has("1 of 3 plugins are loaded"), "{texts:?}");
        assert!(has("The one-pack \u{b7} one.plug: it needs sound.lib"), "{texts:?}");
        assert!(has("two.plug: its file says nothing against it"), "{texts:?}");
        assert!(has(&format!("{} (1)", hints::FOREIGN_FILES.name)) && !has(hints::FILES_OF_THE_GAME.name), "{texts:?}");
    }

    #[test]
    fn when_not_one_is_loaded_the_loader_is_named_and_not_every_plugin_blamed()
    {
        let texts = told_of(LoadedMods { plugins: vec![plugin("one.plug", false, &[]), plugin("two.plug", false, &[])], others: Vec::new() });
        assert!(texts.iter().any(|text| return text.contains("their loader is missing")), "{texts:?}");
        assert!(!texts.iter().any(|text| return text.contains("says nothing against it")), "{texts:?}");
        let texts = told_of(LoadedMods { plugins: vec![plugin("one.plug", true, &[])], others: Vec::new() });
        assert!(texts.iter().any(|text| return text.contains("All 1 plugin")), "{texts:?}");
    }
}
