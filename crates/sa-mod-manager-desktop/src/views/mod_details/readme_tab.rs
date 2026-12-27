//! The texts that came with a mod, and what they say it does not go with.

use eframe::egui;
use std::collections::BTreeSet;
use super::super::super::state::ModConfigItem;
use super::super::super::window::ManagerWindow;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{ListLine, fold_card, list_lines, titled_card, told};
use crate::theme::{self, colors};

impl ManagerWindow
{
    pub(super) fn mod_details_readme_tab(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let conflicts = &item.config.readme_conflicts;
        if !conflicts.is_empty()
        {
            titled_card(ui, Icon::Warning, "What it does not go with", |ui| {
                told(ui, "These are the words of its author. Before a start you are warned when another mod that is on has such a name.");
                for conflict in conflicts
                {
                    ui.add(egui::Label::new(&conflict.text).wrap()).on_hover_text(&conflict.evidence);
                }
            });
        }
        let Some(details) = &self.mod_info else
        {
            return;
        };
        let (links, texts): (Vec<_>, Vec<_>) = details.readmes.iter().partition(|(_, text)| return address_in(text).is_some());
        match texts.as_slice()
        {
            [] if links.is_empty() =>
            {
                titled_card(ui, Icon::Text, "Texts", |ui| told(ui, "No text came with this mod."));
            }
            [(name, text)] =>
            {
                titled_card(ui, Icon::Text, name, |ui| written(ui, text));
            }
            many =>
            {
                let folders: BTreeSet<&str> = many.iter().map(|(path, _)| return folder_and_name(path).0).collect();
                for (path, text) in many
                {
                    let (folder, name) = folder_and_name(path);
                    let length = length_of(text);
                    // A folder that all of them are in tells nothing.
                    let about = if folders.len() > 1 && !folder.is_empty() { format!("{folder}  ·  {length}") } else { length };
                    fold_card(Icon::Text, name, &about).keyed(path).show(ui, |ui| written(ui, text));
                }
            }
        }
        if !links.is_empty()
        {
            titled_card(ui, Icon::Link, "Links", |ui| list_lines(ui, |ui| {
                for (path, text) in links
                {
                    link_line(ui, path, address_in(text).unwrap_or_default());
                }
            }));
        }
    }
}

fn folder_and_name(path: &str) -> (&str, &str)
{
    return path.rsplit_once('/').unwrap_or(("", path));
}

/// How much there is to read, without the empty lines.
fn length_of(text: &str) -> String
{
    return match text.lines().filter(|line| return !line.trim().is_empty()).count()
    {
        0 => "Empty".to_string(),
        1 => "1 line".to_string(),
        lines => format!("{lines} lines"),
    };
}

/// The address in a file that is a shortcut to a page.
fn address_in(text: &str) -> Option<&str>
{
    let mut lines = text.lines().map(str::trim);
    lines.find(|line| return line.eq_ignore_ascii_case("[InternetShortcut]"))?;
    let address = lines.find_map(|line| return line.split_once('=').filter(|(key, _)| return key.trim().eq_ignore_ascii_case("URL")))?.1.trim();
    return (address.starts_with("https://") || address.starts_with("http://")).then_some(address);
}

fn link_line(ui: &mut egui::Ui, path: &str, address: &str)
{
    let file = path.rsplit('/').next().unwrap_or(path);
    let name = file.rsplit_once('.').map_or(file, |(name, _)| return name);
    let line = ListLine { icon: Icon::Link, color: colors(ui).muted, title: name, told: address, is_chosen: false };
    line.show(ui, |ui| {
        if labeled_button(ui, Icon::Link, "Open", Weight::Plain).on_hover_text(address).clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(address));
        }
    });
}

/// In letters of one width: authors line their texts up with blanks.
fn written(ui: &mut egui::Ui, text: &str)
{
    ui.add(egui::Label::new(egui::RichText::new(text).monospace().size(theme::SMALL_SIZE)).wrap());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_shortcut_is_a_link_and_a_text_is_not()
    {
        assert_eq!(address_in("[InternetShortcut]\r\nIDList=\r\nURL=https://example.org/mod\r\n"), Some("https://example.org/mod"));
        assert_eq!(address_in("[InternetShortcut]\nURL=file:///C:/run.exe"), None, "only pages are opened");
        assert_eq!(address_in("Set URL=https://example.org in the settings"), None);
    }

    #[test]
    fn the_length_of_a_text_leaves_empty_lines_out()
    {
        assert_eq!(length_of("Copy it\r\n\r\n  \r\nPlay\r\n"), "2 lines");
        assert_eq!(length_of("Copy it"), "1 line");
        assert_eq!(length_of(" \n"), "Empty");
    }
}
