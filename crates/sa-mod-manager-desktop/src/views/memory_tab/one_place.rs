//! What is known about one place: the instructions that use it, what is around it, the code there, and
//! the ways to it that hold after the game is started anew.

use eframe::egui::{self, Label, RichText, Sense};
use super::super::chips::choice;
use super::super::hint::{Explained, Hint};
use super::super::hints::memory as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{code_line_height, picker, text_field, thousands, titled_card, told};
use super::super::super::window::{EntryDraft, MemoryPanelState, PlaceAnswer, PlaceSide};
use crate::live_memory::script::starting::Wish;
use crate::theme::{self, colors};

const LIST_HEIGHT: f32 = 340.0;
const OTHER_WIDTH: f32 = 150.0;
const OTHER_SIDES_WIDTH: f32 = 120.0;

/// What is asked mostly, for a person who has found a value.
const USUAL_SIDES: [(PlaceSide, &Hint); 3] = [(PlaceSide::Writers, &hints::WHAT_WRITES), (PlaceSide::Listed, &hints::LISTED), (PlaceSide::Around, &hints::AROUND)];
const OTHER_SIDES: [(PlaceSide, &Hint); 6] = [
    (PlaceSide::Readers, &hints::WHAT_USES), (PlaceSide::Ways, &hints::WAYS), (PlaceSide::WorksOn, &hints::WORKS_ON),
    (PlaceSide::Code, &hints::CODE_THERE), (PlaceSide::Named, &hints::NAMED_BY), (PlaceSide::Steps, &hints::STEPS),
];

pub(super) fn card(ui: &mut egui::Ui, panel: &mut MemoryPanelState, is_open: bool, can_change: bool)
{
    titled_card(ui, Icon::Locate, &hints::ONE_PLACE, |ui| {
        ui.add(text_field(&mut panel.place).hint_text("game.exe+7CE50, or an address").desired_width(f32::INFINITY)).explained(&hints::PLACE);
        let before = panel.place_side;
        ui.horizontal_wrapped(|ui| {
            for (side, hint) in USUAL_SIDES
            {
                choice(ui, &mut panel.place_side, side, hint.name, None).explained(hint);
            }
            // The rest is for who reads machine code.
            let other = OTHER_SIDES.iter().find(|(side, _)| return *side == panel.place_side).map(|(_, hint)| return hint.name);
            let menu = picker("memory_other_sides").selected_text(other.unwrap_or("More")).width(OTHER_SIDES_WIDTH).truncate().show_ui(ui, |ui| {
                for (side, hint) in OTHER_SIDES
                {
                    ui.selectable_value(&mut panel.place_side, side, hint.name).explained(hint);
                }
            });
            menu.response.explained(&hints::MORE_SIDES);
        });
        if panel.place_side != before
        {
            panel.answer = None;
        }
        let is_watch = panel.place_side.is_watch();
        told(ui, match panel.place_side
        {
            PlaceSide::Writers | PlaceSide::Readers => "The game is watched for up to a minute: go back to it and let the value change",
            PlaceSide::WorksOn => "The place has to be an instruction, such as one that What changes it found. The game is watched for up to a minute: let it happen to several people or cars",
            PlaceSide::Steps => "The place has to be code. As soon as the game comes there, it is followed instruction by instruction to the end of the function, which makes it stand still for a moment",
            PlaceSide::Around => "The bytes from there on, read as what they most likely are",
            PlaceSide::Listed => "People, cars and shops stand in long lists. Any place in one is enough, such as somebody's health, and all of them are a table",
            PlaceSide::Code => "The machine code around it",
            PlaceSide::Named => "All code of the game and its mods that names this place, without waiting for it to be run",
            PlaceSide::Ways => "Chains of pointers that begin at a fixed place of the program. Look again after the game was started anew: only the ones that still lead there are kept",
        });
        if let Some(job) = &panel.asking
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(theme::muted(ui, if is_watch { "Watching the game" } else { "Looking" }));
            });
            if labeled_button(ui, Icon::Close, "Stop", Weight::Plain).explained(hints::STOP_LOOKING.named("Stop")).clicked()
            {
                job.stop();
            }
            return;
        }
        let why_not = match (is_open, is_watch && !can_change, panel.place.trim().is_empty())
        {
            (false, _, _) => "The game is not running.",
            (true, true, _) => "The game may only be looked at now, and a watch does more than that.",
            (true, false, true) => "There is no place to ask about yet.",
            (true, false, false) => "",
        };
        let hint = if is_watch { &hints::WATCH } else { &hints::LOOK };
        ui.add_enabled_ui(why_not.is_empty(), |ui| {
            ui.horizontal(|ui| {
                if labeled_button(ui, Icon::Eye, hint.name, Weight::Plain).explained(hint.refused(why_not)).clicked()
                {
                    panel.ask_about_place(ui.ctx(), false);
                }
                if panel.place_side == PlaceSide::Ways && labeled_button(ui, Icon::Reload, "Look again", Weight::Plain).explained(hints::LOOK_AGAIN.refused(why_not)).clicked()
                {
                    panel.ask_about_place(ui.ctx(), true);
                }
            });
        });
        if panel.place_side == PlaceSide::Around
        {
            ui.add_enabled_ui(why_not.is_empty(), |ui| compare_row(ui, panel));
        }
        // Before anything was found the place is that of a value, and there is no instruction to speak of.
        if panel.place_side == PlaceSide::Code || panel.place_side == PlaceSide::Writers && matches!(&panel.answer, Some(PlaceAnswer::Hits(hits)) if !hits.is_empty())
        {
            ui.add_enabled_ui(is_open && !panel.place.trim().is_empty(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted(ui, "Click the instruction, then:"));
                    for (hint, wish) in [(&hints::TAKE_OUT, Wish::TakeOut), (&hints::OWN_CODE, Wish::OwnCode)]
                    {
                        if ui.button(hint.name).explained(hint).clicked()
                        {
                            panel.make_script(ui.ctx(), wish);
                        }
                    }
                });
            });
        }
        answer(ui, panel);
        if panel.place_side == PlaceSide::Listed
        {
            super::listed_rows::show(ui, panel, is_open && can_change);
        }
    });
}

/// The structure at the place beside itself at another time, or beside another one.
fn compare_row(ui: &mut egui::Ui, panel: &mut MemoryPanelState)
{
    ui.horizontal_wrapped(|ui| {
        if ui.button(hints::REMEMBER.name).explained(&hints::REMEMBER).clicked()
        {
            panel.remember_structure(ui.ctx());
        }
        let is_kept = panel.remembered.is_some();
        ui.add_enabled_ui(is_kept, |ui| {
            let why_not = if is_kept { "" } else { "Nothing is remembered yet." };
            if ui.button(hints::WHAT_CHANGED.name).explained(hints::WHAT_CHANGED.refused(why_not)).clicked()
            {
                panel.compare_structure(ui.ctx(), true);
            }
        });
        ui.add(text_field(&mut panel.other_place).hint_text("another place").desired_width(OTHER_WIDTH)).explained(&hints::OTHER_PLACE);
        ui.add_enabled_ui(!panel.other_place.trim().is_empty(), |ui| {
            if ui.button(hints::COMPARE_BOTH.name).explained(&hints::COMPARE_BOTH).clicked()
            {
                panel.compare_structure(ui.ctx(), false);
            }
        });
    });
}

fn mono(text: String) -> RichText
{
    return RichText::new(text).monospace().size(theme::SMALL_SIZE);
}

fn answer(ui: &mut egui::Ui, panel: &mut MemoryPanelState)
{
    let mut goes_to: Option<String> = None;
    let mut draft = None;
    let area = egui::ScrollArea::vertical().id_salt("memory_place").max_height(LIST_HEIGHT).min_scrolled_height(LIST_HEIGHT).auto_shrink([false, true]);
    match &panel.answer
    {
        // These have a place of their own on the page.
        None | Some(PlaceAnswer::Remembered(..) | PlaceAnswer::Listed(..)) => {}
        Some(PlaceAnswer::Hits(hits)) if hits.is_empty() => told(ui, "Nothing used it in this time"),
        Some(PlaceAnswer::Hits(hits)) => {
            area.show(ui, |ui| {
                for hit in hits
                {
                    let registers: Vec<String> = hit.registers.iter().map(|(name, value)| return format!("{name} = {value:X}")).collect();
                    let line = mono(format!("{:>6}×  {}  {}", hit.count, hit.place, hit.text));
                    if ui.add(Label::new(line).truncate().sense(Sense::click())).explained(hints::A_USE.now(registers.join("\n"))).clicked()
                    {
                        goes_to = Some(hit.place.clone());
                    }
                }
            });
        }
        Some(PlaceAnswer::Lines(lines)) => {
            let height = code_line_height(ui);
            area.show_rows(ui, height, lines.len(), |ui, rows| {
                for line in lines.get(rows).unwrap_or_default()
                {
                    let text = mono(line.text.clone());
                    let text = if line.leads_to.is_some() { text.color(colors(ui).accent) } else { text };
                    let shown = ui.add(Label::new(text).truncate().sense(Sense::click())).explained(hints::A_LINE.now(&line.hint));
                    if let Some(to) = line.leads_to.filter(|_| return shown.clicked())
                    {
                        goes_to = Some(format!("{to:X}"));
                    }
                }
            });
        }
        Some(PlaceAnswer::Ways(ways)) => {
            ui.label(theme::strong(ui, format!("{} ways", thousands(ways.len())), theme::SMALL_SIZE));
            let height = code_line_height(ui);
            area.show_rows(ui, height, ways.len(), |ui, rows| {
                for way in ways.get(rows).unwrap_or_default()
                {
                    if ui.add(Label::new(mono(way.clone())).truncate().sense(Sense::click())).explained(&hints::A_WAY).clicked()
                    {
                        draft = Some(EntryDraft { at: way.clone(), kind: panel.search_kind.clone(), ..EntryDraft::default() });
                    }
                }
            });
        }
    }
    if let Some(place) = goes_to
    {
        panel.place = place;
    }
    if draft.is_some()
    {
        panel.draft = draft;
    }
}
