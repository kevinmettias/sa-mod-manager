//! The Overview of a mod: what it is, what is known of its updates and of the
//! game it is made for, where it is kept, and the texts the user gives it.

use eframe::egui::{self, Align, Layout, Rect, Sense, vec2};
use super::super::super::window::{ManagerWindow, UiUpdateBadge};
use super::super::cards::card;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::mod_tile::paint_mod_tile;
use super::super::page_parts::{ListLine, fold_card, list_lines, text_field, titled_card, told};
use super::super::paths::path_line;
use super::{EffectiveDisplay, ShownMod};
use crate::prelude::{GameVersionRange, ModConfigJson, ModGameCompatibility};
use crate::theme::{self, colors};

const PICTURE: egui::Vec2 = vec2(220.0, 150.0);

const DESCRIPTION_ROWS: usize = 6;

/// What a line about the mod asks for when its button is clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask
{
    FindSource,
    ConfirmSource,
    FindGameVersions,
    ForgetGameVersions,
}

impl ManagerWindow
{
    pub(super) fn mod_details_overview_tab(&mut self, ui: &mut egui::Ui, shown: &ShownMod)
    {
        let update = self.content.updates.as_ref().and_then(|updates| return updates.get(shown.id())).cloned();
        if let Some(update) = update.filter(|update| return update.own || !update.dependencies.is_empty())
        {
            self.update_card(ui, shown.id(), &update);
        }
        self.about_card(ui, shown);
        self.brought_card(ui);
        self.standing_card(ui, shown);
        titled_card(ui, Icon::Folder, &hints::mods::WHERE_KEPT, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            path_line(ui, &hints::mods::KEPT_PACKAGE, &shown.item.config.package);
            if let Some(files) = &shown.item.config.source_root
            {
                path_line(ui, &hints::mods::KEPT_FILES, files);
            }
            path_line(ui, &hints::mods::KEPT_SETTINGS, &shown.item.path);
        });
        self.own_texts(ui, shown.id());
    }

    fn update_card(&mut self, ui: &mut egui::Ui, id: &str, update: &UiUpdateBadge)
    {
        let title = match (&update.latest, update.own)
        {
            (Some(latest), true) => format!("Version {latest} is out"),
            (None, true) => "A new version is out".to_string(),
            (_, false) => "Mods it needs have updates".to_string(),
        };
        let needed = match (update.dependencies.is_empty(), update.own)
        {
            (true, _) => "You see what it changes before anything is replaced".to_string(),
            (false, true) => format!("Mods it needs have updates too: {}", update.dependencies.join(", ")),
            (false, false) => update.dependencies.join(", "),
        };
        let mut is_wanted = false;
        card(ui, |ui| {
            let color = colors(ui).accent;
            let line = ListLine { icon: Icon::Import, color, title: &title, told: &needed, is_chosen: false };
            let line = line.show(ui, |ui| {
                is_wanted = update.own && labeled_button(ui, Icon::Import, "Update…", Weight::Main).explained(&hints::mods::UPDATE_MOD).clicked();
            });
            line.explained(hints::mods::UPDATE_KNOWN.named(&title).now(&needed));
        });
        if is_wanted
        {
            self.plan_update_mod(id);
        }
    }

    fn about_card(&mut self, ui: &mut egui::Ui, shown: &ShownMod)
    {
        let display = &shown.display;
        let (lead, text) = texts_of(display);
        let mut is_read_again = false;
        card(ui, |ui| {
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                if shown.picture.is_some()
                {
                    let (place, picture) = ui.allocate_exact_size(PICTURE, Sense::hover());
                    picture.explained(&hints::mods::MOD_PICTURE);
                    paint_mod_tile(ui, Rect::from_min_size(place.min, PICTURE), [shown.id(), &display.title], shown.picture, 1.0);
                    ui.add_space(8.0);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if let Some(lead) = lead
                    {
                        ui.add(egui::Label::new(theme::strong(ui, lead, theme::BODY_SIZE)).wrap());
                    }
                    match text
                    {
                        Some(text) =>
                        {
                            ui.add(egui::Label::new(text).wrap());
                        }
                        None if lead.is_none() => told(ui, "This mod does not say what it does. Read its texts again, or write something about it below."),
                        None =>
                        {}
                    }
                    ui.horizontal_wrapped(|ui| {
                        is_read_again = labeled_button(ui, Icon::Reload, "Read again", Weight::Plain).explained(&hints::mods::READ_AGAIN).clicked();
                        ui.label(theme::muted(ui, name_origin(&display.title_source))).explained(&hints::mods::NAME_ORIGIN);
                        Self::mod_details_screenshots(ui, &shown.item);
                    });
                });
            });
        });
        if is_read_again
        {
            self.refresh_mod_metadata(ui.ctx(), shown.id());
        }
    }

    /// Where its new versions come from, and which versions of the game it is for.
    fn standing_card(&mut self, ui: &mut egui::Ui, shown: &ShownMod)
    {
        let config = &shown.item.config;
        let mut asked = None;
        titled_card(ui, Icon::Clock, &hints::mods::ITS_VERSIONS, |ui| list_lines(ui, |ui| {
            let (words, button) = update_words(config);
            let color = colors(ui).muted;
            let line = ListLine { icon: Icon::Reload, color, title: "Updates", told: &words, is_chosen: false };
            let response = line.show(ui, |ui| {
                if let Some((icon, hint, ask)) = button
                    && labeled_button(ui, icon, hint.name, Weight::Plain).explained(hint).clicked()
                {
                    asked = Some(ask);
                }
                if let Some(page) = &shown.page
                    && icon_button(ui, Icon::Copy, hints::mods::COPY_PAGE.now(page)).clicked()
                {
                    ui.ctx().copy_text(page.clone());
                }
            });
            response.explained(hints::mods::UPDATES_FROM.now(&words));
            let words = config.game_compatibility.as_ref().map_or_else(
                || return "No version of the game is named".to_string(),
                game_version_words,
            );
            let line = ListLine { icon: Icon::Game, color, title: "Made for", told: &words, is_chosen: false };
            let response = line.show(ui, |ui| {
                let (icon, hint, ask) = match config.game_compatibility
                {
                    None => (Icon::Search, &hints::mods::FIND_GAME_VERSIONS, Ask::FindGameVersions),
                    Some(_) => (Icon::Remove, &hints::mods::FORGET_GAME_VERSIONS, Ask::ForgetGameVersions),
                };
                if labeled_button(ui, icon, hint.name, Weight::Plain).explained(hint).clicked()
                {
                    asked = Some(ask);
                }
            });
            let evidence = config.game_compatibility.as_ref().and_then(|versions| return versions.evidence.as_deref());
            response.explained(hints::mods::MADE_FOR.now(evidence.unwrap_or(&words)));
        }));
        match asked
        {
            Some(Ask::FindSource) => self.detect_update_source_now(shown.id()),
            Some(Ask::ConfirmSource) => self.confirm_source_for_mod(shown.id()),
            Some(Ask::FindGameVersions) => self.detect_mod_compat(shown.id()),
            Some(Ask::ForgetGameVersions) => self.clear_mod_compat(shown.id()),
            None =>
            {}
        }
    }

    /// The name and the texts the user gives the mod.
    fn own_texts(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(edits) = self.mod_info.as_mut().map(|details| return &mut details.edits) else
        {
            return;
        };
        let mut is_saved = false;
        fold_card(Icon::Edit, &hints::mods::OWN_TEXTS, "What you write here is shown in place of what was read").show(ui, |ui| {
            ui.label(theme::muted(ui, "Name")).explained(&hints::mods::OWN_NAME);
            ui.add(text_field(&mut edits.display_name).desired_width(f32::INFINITY)).explained(&hints::mods::OWN_NAME);
            ui.label(theme::muted(ui, "In one line")).explained(&hints::mods::OWN_LINE);
            ui.add(text_field(&mut edits.summary).desired_width(f32::INFINITY)).explained(&hints::mods::OWN_LINE);
            ui.label(theme::muted(ui, "Description")).explained(&hints::mods::OWN_DESCRIPTION);
            let field = egui::TextEdit::multiline(&mut edits.description).margin(egui::Margin::symmetric(9, 7));
            ui.add(field.desired_rows(DESCRIPTION_ROWS).desired_width(f32::INFINITY)).explained(&hints::mods::OWN_DESCRIPTION);
            ui.horizontal(|ui| {
                is_saved = labeled_button(ui, Icon::Check, "Save", Weight::Main).explained(&hints::mods::SAVE_TEXTS).clicked();
                ui.label(theme::muted(ui, "A field left empty shows what was read"));
            });
        });
        if is_saved
        {
            let (name, summary, description) = (edits.display_name.clone(), edits.summary.clone(), edits.description.clone());
            self.set_mod_presentation(id, name, summary, description);
        }
    }
}

/// The line that leads, and the text below it. A line that is only the start of
/// the text is left out.
fn texts_of(display: &EffectiveDisplay) -> (Option<&str>, Option<&str>)
{
    let filled = |text: &'_ Option<String>| return text.as_deref().map(str::trim).is_some_and(|text| return !text.is_empty());
    let text = display.description.as_deref().filter(|_| return filled(&display.description)).map(str::trim);
    let lead = display.summary.as_deref().filter(|_| return filled(&display.summary)).map(str::trim);
    let lead = lead.filter(|lead| {
        let start = lead.trim_end_matches(['.', '…']);
        return !text.is_some_and(|text| return text.starts_with(start));
    });
    return (lead, text);
}

fn name_origin(source: &str) -> &'static str
{
    return match source
    {
        "manual" => "You gave it its name",
        "nexus" | "github" => "Its name is from its page",
        "package" => "Its name is from its package",
        "readme" => "Its name is from its texts",
        "config" => "Its name is from the import",
        _ => "Its name is made from its folder",
    };
}

/// What is known of where new versions come out, and what can be done about it.
fn update_words(config: &ModConfigJson) -> (String, Option<(Icon, &'static Hint, Ask)>)
{
    let Some(source) = &config.update_source else
    {
        return ("It is not known where new versions come out".to_string(), Some((Icon::Search, &hints::mods::FIND_SOURCE, Ask::FindSource)));
    };
    let place = match source.kind.id()
    {
        "nexus" => "Nexus Mods",
        "github" => "GitHub",
        "page" => "Its page",
        _ => return ("You look after them yourself".to_string(), None),
    };
    if source.confirmed
    {
        return (format!("{place} is asked for new versions"), None);
    }
    return (format!("{place} was found in its texts. It is asked once you say that it is right"), Some((Icon::Check, &hints::mods::CONFIRM_SOURCE, Ask::ConfirmSource)));
}

fn game_version_words(versions: &ModGameCompatibility) -> String
{
    let listed = |ranges: &[GameVersionRange]| return ranges.iter().map(range_words).collect::<Vec<_>>().join(", ");
    let words = match (versions.supported.is_empty(), versions.unsupported.is_empty())
    {
        (true, true) => return "No version of the game is named".to_string(),
        (false, true) => listed(&versions.supported),
        (true, false) => format!("Not for {}", listed(&versions.unsupported)),
        (false, false) => format!("{}, not for {}", listed(&versions.supported), listed(&versions.unsupported)),
    };
    return if versions.confirmed { words } else { format!("{words}. Read from its texts, so it only warns") };
}

fn range_words(range: &GameVersionRange) -> String
{
    if let Some(label) = &range.label
    {
        return label.clone();
    }
    if !range.variants.is_empty()
    {
        return range.variants.join(" or ");
    }
    return match (range.min_build, range.max_build)
    {
        (Some(first), Some(last)) if first == last => format!("build {first}"),
        (Some(first), Some(last)) => format!("builds {first} to {last}"),
        (Some(first), None) => format!("build {first} and later"),
        (None, Some(last)) => format!("builds up to {last}"),
        (None, None) => range.predicate.clone().unwrap_or_else(|| return "every version".to_string()),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn display(summary: &str, description: &str) -> EffectiveDisplay
    {
        let filled = |text: &str| return (!text.is_empty()).then(|| return text.to_string());
        return EffectiveDisplay { summary: filled(summary), description: filled(description), ..EffectiveDisplay::default() };
    }

    #[test]
    fn a_text_is_not_told_twice()
    {
        assert_eq!(texts_of(&display("Rain that stays…", "Rain that stays on the road.")), (None, Some("Rain that stays on the road.")));
        assert_eq!(texts_of(&display("Wet roads.", "Rain that stays.")), (Some("Wet roads."), Some("Rain that stays.")));
        assert_eq!(texts_of(&display("Wet roads.", " ")), (Some("Wet roads."), None));
        assert_eq!(texts_of(&display("", "")), (None, None));
    }

    #[test]
    fn the_versions_of_the_game_are_told_in_words()
    {
        let builds = |first: Option<u64>, last: Option<u64>| {
            return GameVersionRange { min_build: first, max_build: last, ..GameVersionRange::default() };
        };
        let known = ModGameCompatibility { supported: vec![builds(Some(3), None)], confirmed: true, ..ModGameCompatibility::default() };
        assert_eq!(game_version_words(&known), "build 3 and later");
        let guessed = ModGameCompatibility { unsupported: vec![builds(None, Some(2))], ..ModGameCompatibility::default() };
        assert_eq!(game_version_words(&guessed), "Not for builds up to 2. Read from its texts, so it only warns");
        assert_eq!(game_version_words(&ModGameCompatibility::default()), "No version of the game is named");
    }
}
