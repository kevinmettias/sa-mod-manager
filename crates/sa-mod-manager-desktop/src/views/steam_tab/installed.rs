//! What Steam installed: the build, the branch, the extra content, and how the
//! saves stand in its cloud.

use eframe::egui;
use super::play_record::{note, play_time_in_words};
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::Icon;
use super::super::moments::{day_of, when};
use super::super::page_parts::{fact_line, fold_card, notice};
use crate::prelude::human_bytes;
use crate::theme::colors;
use crate::workspace::steam_play::{Install, SteamApp};

pub(super) fn installed_card(ui: &mut egui::Ui, app: &SteamApp)
{
    let Some(install) = &app.install else
    {
        return;
    };
    if install.is_update_waiting
    {
        notice(ui, Icon::Warning, colors(ui).warning, "Steam wants to put another build of the game in. Mods that need this build may stop working after it.")
            .explained(&hints::steam::UPDATE_WAITING);
    }
    let told = install.updated_unix.map(|unix| return format!("Last updated {}", day_of(unix))).unwrap_or_default();
    fold_card(Icon::Folder, &hints::steam::INSTALLED, &told).show(ui, |ui| {
        for (hint, value) in facts(app, install)
        {
            fact_line(ui, hint, &value);
        }
        for gap in &app.gaps
        {
            note(ui, &format!("Not known: {} ({})", gap.about, gap.reason)).explained(&hints::steam::INSTALL_GAP);
        }
    });
}

/// What is known, each with the hint that has its name.
fn facts(app: &SteamApp, install: &Install) -> Vec<(&'static Hint, String)>
{
    let mut facts = vec![(&hints::steam::INSTALL_FOLDER, install.folder.display().to_string())];
    let mut add = |hint: &'static Hint, value: Option<String>| facts.extend(value.map(|value| return (hint, value)));
    add(&hints::steam::INSTALL_BUILD, install.build_id.map(|build| return build.to_string()));
    let public = app.catalog.as_ref().and_then(|catalog| return catalog.public_build_id);
    add(&hints::steam::INSTALL_NEWEST, public.filter(|public| return Some(*public) != install.build_id).map(|build| return build.to_string()));
    add(&hints::steam::INSTALL_BRANCH, install.branch.clone());
    add(&hints::steam::INSTALL_SIZE, install.size_bytes.map(human_bytes));
    add(&hints::steam::INSTALL_LANGUAGE, install.language.clone());
    add(&hints::steam::INSTALL_UPDATES, install.updates.map(str::to_string));
    let offline = app.played.as_ref().map_or(0, |played| return played.minutes_offline);
    add(&hints::steam::INSTALL_OFFLINE, (offline > 0).then(|| return play_time_in_words(offline)));
    add(&hints::steam::INSTALL_OPTIONS, app.played.as_ref().and_then(|played| return played.launch_options.clone()));
    if !app.dlc.is_empty()
    {
        let named = app.dlc.iter().map(|dlc| {
            let name = dlc.name.clone().unwrap_or_else(|| return format!("App {}", dlc.app_id));
            let state = match (dlc.installed, dlc.owned)
            {
                (true, _) => "installed",
                (false, Some(true)) => "yours, not installed",
                (false, _) => "not installed",
            };
            return format!("{name} ({state})");
        });
        facts.push((&hints::steam::INSTALL_EXTRAS, named.collect::<Vec<String>>().join(", ")));
    }
    if let Some(cloud) = &app.cloud
    {
        let files = if cloud.files == 1 { "one file".to_string() } else { format!("{} files", cloud.files) };
        let newest = cloud.newest_unix.map(|unix| return format!(", the newest {}", when(unix))).unwrap_or_default();
        facts.push((&hints::steam::INSTALL_CLOUD, format!("{files}, {}{newest}", human_bytes(cloud.bytes))));
    }
    return facts;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::steam_play::Dlc;

    #[test]
    fn the_newest_build_is_told_when_another_one_is_installed()
    {
        let mut app = SteamApp::default();
        let install = Install { build_id: Some(5), ..Install::default() };
        let named = |app: &SteamApp, wanted: &str| return facts(app, &install).into_iter().find(|(hint, _)| return hint.name == wanted).map(|(_, value)| return value);
        assert_eq!(named(&app, "Newest build"), None);
        app.catalog = Some(crate::workspace::steam_play::CatalogEntry { public_build_id: Some(5), ..Default::default() });
        assert_eq!(named(&app, "Newest build"), None, "it is the newest");
        app.catalog = Some(crate::workspace::steam_play::CatalogEntry { public_build_id: Some(6), ..Default::default() });
        assert_eq!(named(&app, "Newest build").as_deref(), Some("6"));
        app.dlc = vec![Dlc { app_id: "9".to_string(), name: None, installed: false, owned: Some(true) }];
        assert_eq!(named(&app, "Extra content").as_deref(), Some("App 9 (yours, not installed)"));
    }
}
