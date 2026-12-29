//! The card of the save sets, drawn without a window.

use super::set_line;
use crate::prelude::SaveSetSummary;
use crate::views::shown_words::shown_words;

#[test]
fn the_set_of_the_profile_has_no_button_to_play_on_it()
{
    let set = SaveSetSummary { name: "july".to_string(), description: None, revisions: 5, active: None, updated_unix: 0 };
    let words = |is_own: bool| {
        return shown_words(|context| {
            eframe::egui::CentralPanel::default().show(context, |ui| set_line(ui, &set, [is_own, false], &mut None));
        });
    };
    assert!(words(true).contains("This profile's") && !words(true).contains("Play on it"));
    assert!(words(false).contains("Play on it") && words(false).contains("5 kept states"));
}
