//! The kinds of values that a person chooses from, for a place in a file or in the memory of a game.

use eframe::egui;
use super::hint::{Explained, Hint};
use super::page_parts::picker;

const KINDS: [(&str, &str); 10] = [
    ("i32", "Whole number"), ("u32", "Whole number, never below 0"), ("i16", "Short number"), ("u16", "Short number, never below 0"), ("u8", "One byte"),
    ("i64", "Long number"), ("f32", "Real number"), ("f64", "Long real number"), ("text", "Text"), ("hex", "Bytes"),
];

pub(super) fn kind_picker(ui: &mut egui::Ui, id: &str, kind: &mut String, hint: &Hint)
{
    let words = KINDS.iter().find(|(own, _)| return *own == kind.as_str()).map_or(kind.as_str(), |(_, words)| return *words);
    let picker = picker(id).selected_text(words).show_ui(ui, |ui| {
        for (own, words) in KINDS
        {
            ui.selectable_value(kind, own.to_string(), words);
        }
    });
    picker.response.explained(hint);
}
