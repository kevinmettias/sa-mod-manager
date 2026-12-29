//! What is known about an item, as a table: when it opens, what it needs, where
//! it starts. The map's card, its hints and the checklist show the same one.

use eframe::egui::{self, Color32};
use super::hint::{Explained, Hint, Said};
use super::hints::marker_card as hints;
use super::super::theme::{self, colors};
use crate::capabilities::progress::{Availability, FactKind, ItemStanding, WhenRow};

/// The room of the words before the facts.
const LABEL_WIDTH: f32 = 82.0;
/// Between them and the facts.
const LABEL_GAP: f32 = 6.0;

const ROW_GAP: f32 = 5.0;

/// The width a hint with a table has.
pub(super) const HINT_WIDTH: f32 = 330.0;

/// The table of an item. `can_go_to` says whether a name can be clicked, and
/// the name that was clicked is returned.
pub(super) fn fact_table(ui: &mut egui::Ui, standing: &ItemStanding, can_go_to: impl Fn(&str) -> bool) -> Option<String>
{
    return table(ui, standing, can_go_to, false);
}

/// The same on a card, where the pointer can rest on a line and is told what it is about.
/// Under the pointer there is only the table itself.
pub(super) fn explained_table(ui: &mut egui::Ui, standing: &ItemStanding, can_go_to: impl Fn(&str) -> bool) -> Option<String>
{
    return table(ui, standing, can_go_to, true);
}

fn table(ui: &mut egui::Ui, standing: &ItemStanding, can_go_to: impl Fn(&str) -> bool, is_explained: bool) -> Option<String>
{
    let mut clicked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        for row in standing.when_rows()
        {
            clicked = when_row(ui, &row, &can_go_to, is_explained).or(clicked.take());
        }
        // Advice on what is missed for good helps nobody.
        if matches!(standing.availability, Availability::Missed { .. })
        {
            return;
        }
        for (kind, text) in standing.facts.rows()
        {
            let ink = if kind == FactKind::Risk { warning_ink(ui) } else { colors(ui).text };
            fact_row(ui, kind.label(), (&text, ink), is_explained);
        }
        if let Some(note) = &standing.facts.note
        {
            let ink = colors(ui).muted;
            fact_row(ui, "Details", (note, ink), is_explained);
        }
    });
    return clicked;
}

/// What is said about a line of the table, by the word that stands before it.
fn hint_of(label: &str) -> Option<&'static Hint>
{
    const WHEN: [&Hint; 8] = [
        &hints::ENDS_WITH,
        &hints::PAUSES_WITH,
        &hints::AGAIN_AFTER,
        &hints::OPENS,
        &hints::OPENS_AFTER,
        &hints::NEVER_IF,
        &hints::ENDED_WITH,
        &hints::OPEN_NOW,
    ];
    const FACTS: [&Hint; 10] = [
        &hints::SO_FAR,
        &hints::TIME,
        &hints::CALL,
        &hints::WHERE,
        &hints::NEEDS,
        &hints::COSTS,
        &hints::TRAIN_FIRST,
        &hints::REWARD,
        &hints::CAREFUL,
        &hints::DETAILS,
    ];
    return WHEN.into_iter().chain(FACTS).find(|hint| return hint.name == label);
}

/// Explain a line of the table on its word and on everything that is written behind it.
fn explain(label: &str, word: egui::Response, lines: impl IntoIterator<Item = egui::Response>)
{
    if let Some(hint) = hint_of(label)
    {
        lines.into_iter().fold(word, |one, other| return one.union(other)).explained(hint);
    }
}

fn fact_row(ui: &mut egui::Ui, label: &str, (text, ink): (&str, Color32), is_explained: bool)
{
    let (word, line) = labeled_line(ui, label, |ui| return text_line(ui, text, ink));
    if is_explained
    {
        explain(label, word, [line]);
    }
}

/// The one line of the table that is told wherever there is room for no other: what
/// to be careful of.
pub(super) fn risk_row(ui: &mut egui::Ui, standing: &ItemStanding)
{
    for (kind, text) in standing.facts.rows().into_iter().filter(|(kind, _)| return *kind == FactKind::Risk)
    {
        let ink = warning_ink(ui);
        fact_row(ui, kind.label(), (&text, ink), true);
    }
}

/// A line of a table: a quiet word, and what it says beside it.
pub(super) fn row(ui: &mut egui::Ui, label: &str, draw: impl FnOnce(&mut egui::Ui))
{
    labeled_line(ui, label, draw);
}

/// A line whose word says what it is about.
pub(super) fn explained_row<'a>(ui: &mut egui::Ui, said: impl Into<Said<'a>>, draw: impl FnOnce(&mut egui::Ui))
{
    let said = said.into();
    let (word, ()) = labeled_line(ui, said.name(), draw);
    word.explained(said);
}

/// The same for a line of plain text, which says it as well.
pub(super) fn explained_value<'a>(ui: &mut egui::Ui, said: impl Into<Said<'a>>, text: &str, ink: Color32)
{
    let said = said.into();
    let (word, line) = labeled_line(ui, said.name(), |ui| return text_line(ui, text, ink));
    word.union(line).explained(said);
}

/// Returns the word before the line, and what was drawn behind it.
fn labeled_line<R>(ui: &mut egui::Ui, label: &str, draw: impl FnOnce(&mut egui::Ui) -> R) -> (egui::Response, R)
{
    return ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let word = ui.allocate_ui_with_layout(egui::vec2(LABEL_WIDTH - LABEL_GAP, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            // A long one goes on below itself, and never up to the value.
            ui.set_width(LABEL_WIDTH - LABEL_GAP);
            let ink = colors(ui).faint;
            return ui.label(egui::RichText::new(label).size(theme::SMALL_SIZE).color(ink));
        });
        ui.add_space(LABEL_GAP);
        let drawn = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            return draw(ui);
        });
        return (word.inner, drawn.inner);
    }).inner;
}

/// The same for what is taller than a line of text: the label stands at the middle of it.
pub(super) fn row_of_tiles<'a>(ui: &mut egui::Ui, said: impl Into<Said<'a>>, height: f32, draw: impl FnOnce(&mut egui::Ui))
{
    let said = said.into();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (cell, word) = ui.allocate_exact_size(egui::vec2(LABEL_WIDTH, height), egui::Sense::hover());
        let font = egui::FontId::proportional(theme::SMALL_SIZE);
        ui.painter().text(cell.left_center(), egui::Align2::LEFT_CENTER, said.name(), font, colors(ui).faint);
        word.explained(said);
        draw(ui);
    });
}

pub(super) fn value(ui: &mut egui::Ui, text: &str, ink: Color32)
{
    text_line(ui, text, ink);
}

fn text_line(ui: &mut egui::Ui, text: &str, ink: Color32) -> egui::Response
{
    return ui.add(egui::Label::new(egui::RichText::new(text).size(theme::SMALL_SIZE + 0.5).color(ink)).wrap());
}

fn when_row(ui: &mut egui::Ui, when: &WhenRow, can_go_to: &impl Fn(&str) -> bool, is_explained: bool) -> Option<String>
{
    let mut clicked = None;
    let (word, lines) = labeled_line(ui, when.label, |ui| {
        let mut lines = Vec::new();
        for name in &when.names
        {
            if can_go_to(name)
            {
                let link = egui::Link::new(egui::RichText::new(name).size(theme::SMALL_SIZE + 0.5));
                if ui.add(link).explained(hints::GO_TO_NAMED.named(name)).clicked()
                {
                    clicked = Some(name.clone());
                }
                continue;
            }
            let ink = colors(ui).text;
            lines.push(text_line(ui, name, ink));
        }
        if let Some(more) = &when.more
        {
            let ink = colors(ui).muted;
            lines.push(text_line(ui, more, ink));
        }
        return lines;
    });
    if is_explained
    {
        explain(when.label, word, lines);
    }
    return clicked;
}

/// The colour of a warning, dark enough to be read on a light ground.
pub(super) fn warning_ink(ui: &egui::Ui) -> Color32
{
    let warning = colors(ui).warning;
    return if ui.visuals().dark_mode { warning } else { theme::mixed(warning, Color32::BLACK, 0.35) };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn every_line_of_the_table_says_what_it_is_about()
    {
        use FactKind::{Call, Needs, Place, Price, Reward, Risk, Steps, Training, When};
        let facts = [Steps, When, Call, Place, Needs, Price, Training, Reward, Risk].map(FactKind::label);
        let when = ["Ends with", "Pauses with", "Again after", "Opens", "Opens after", "Never if", "Ended with", "Open now", "Details"];
        for label in facts.into_iter().chain(when)
        {
            assert!(hint_of(label).is_some_and(|hint| return !hint.what.is_empty()), "nothing is said about {label:?}");
        }
        assert_eq!(hint_of("Opens on Sundays"), None);
    }
}
