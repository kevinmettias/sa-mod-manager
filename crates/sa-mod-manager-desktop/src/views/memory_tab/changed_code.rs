//! Which mods changed the program of the running game, how often, and where.

use eframe::egui::{self, Label, RichText, Sense};
use super::super::hint::Explained;
use super::super::hints::memory as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{code_line_height, counted, notice, thousands, titled_card, told};
use super::super::super::window::{MemoryPanelState, PlaceSide};
use crate::theme::{self, colors};
use crate::workspace::game_memory::changed_code::{Author, ChangedCode};

const LIST_HEIGHT: f32 = 260.0;

pub(super) fn card(ui: &mut egui::Ui, panel: &mut MemoryPanelState, is_open: bool, title_of: &dyn Fn(&str) -> String)
{
    titled_card(ui, Icon::Library, &hints::CHANGED_CODE, |ui| {
        if panel.comparing.is_some()
        {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(theme::muted(ui, "Comparing the running game with its file"));
            });
            return;
        }
        told(ui, "Some mods bring a library of their own, which changes the code of the game while it runs. This tells which one changed what");
        let words = if panel.changed_code.is_some() { "Compare again" } else { hints::COMPARE.name };
        let why_not = if is_open { "" } else { "The game is not running." };
        ui.add_enabled_ui(is_open, |ui| {
            if labeled_button(ui, Icon::Eye, words, Weight::Plain).explained(hints::COMPARE.named(words).refused(why_not)).clicked()
            {
                panel.compare(ui.ctx());
            }
        });
        let Some(code) = panel.changed_code.take() else
        {
            return;
        };
        let goes_to = answer(ui, &code, &mut panel.chosen_author, title_of);
        panel.changed_code = Some(code);
        if let Some(place) = goes_to
        {
            panel.place = place;
            panel.place_side = PlaceSide::Code;
            panel.ask_about_place(ui.ctx(), false);
        }
    });
}

/// Who it was, for a person: the title of the mod before the name of its file.
pub(super) fn who(author: &Author, title_of: &dyn Fn(&str) -> String) -> String
{
    return match author
    {
        Author::OfGame { file, mod_id: Some(id) } => format!("{} \u{b7} {file}", title_of(id)),
        Author::OfGame { file, mod_id: None } => file.clone(),
        Author::Outside { file } => format!("{file}, which is not a file of the game"),
        Author::Memory => "Memory without a file".to_string(),
        Author::Unknown => "Not known: values, and code that leads nowhere".to_string(),
    };
}

/// Draw what was found. Returns the place that was clicked.
fn answer(ui: &mut egui::Ui, code: &ChangedCode, chosen: &mut Option<Author>, title_of: &dyn Fn(&str) -> String) -> Option<String>
{
    let mut goes_to = None;
    if code.places.is_empty()
    {
        told(ui, &format!("{} runs as its file says. No mod changed its code", code.program));
    }
    for both in &code.neighbours
    {
        let text = format!("{} and {} change the same part of the code, at {}", who(&both.first, title_of), who(&both.second, title_of), both.place);
        if notice(ui, Icon::Warning, colors(ui).warning, &text).interact(Sense::click()).explained(&hints::SIDE_BY_SIDE).clicked()
        {
            goes_to = Some(both.place.clone());
        }
    }
    if !code.packed.is_empty()
    {
        told(ui, "The file of this game is packed. Only the jumps into other files are found, and not changed values");
    }
    for (author, count) in code.authors()
    {
        let is_chosen = chosen.as_ref() == Some(author);
        let words = format!("{}   {}", counted(count, "place", "places"), who(author, title_of));
        let text = if is_chosen { theme::strong(ui, words, theme::SMALL_SIZE) } else { RichText::new(words).size(theme::SMALL_SIZE) };
        if ui.add(Label::new(text).truncate().sense(Sense::click())).explained(&hints::AN_AUTHOR).clicked()
        {
            *chosen = (!is_chosen).then(|| return author.clone());
        }
    }
    let Some(author) = chosen else
    {
        return goes_to;
    };
    let places: Vec<_> = code.places.iter().filter(|place| return place.author == *author).collect();
    ui.label(theme::muted(ui, format!("{} of {}", thousands(places.len()), who(author, title_of))));
    let area = egui::ScrollArea::vertical().id_salt("memory_changed_code").max_height(LIST_HEIGHT).min_scrolled_height(LIST_HEIGHT).auto_shrink([false, true]);
    let height = code_line_height(ui);
    area.show_rows(ui, height, places.len(), |ui, rows| {
        for place in places.get(rows).unwrap_or_default()
        {
            let bytes = |bytes: &[u8]| return crate::byte_editing::values::hex(bytes);
            let now = place.now.clone().unwrap_or_else(|| return bytes(&place.change.now));
            let before = place.before.clone().or_else(|| return place.change.before.as_deref().map(bytes));
            let was = before.map_or_else(|| return "What stood there before is not known.".to_string(), |before| return format!("It was: {before}"));
            let line = RichText::new(format!("{}  {now}", place.place)).monospace().size(theme::SMALL_SIZE);
            if ui.add(Label::new(line).truncate().sense(Sense::click())).explained(hints::A_CHANGE.now(was)).clicked()
            {
                goes_to = Some(place.place.clone());
            }
        }
    });
    return goes_to;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::live_memory::code_changes::Change;
    use crate::workspace::game_memory::changed_code::{ChangedPlace, Neighbours};

    fn author(file: &str, mod_id: Option<&str>) -> Author
    {
        return Author::OfGame { file: file.to_string(), mod_id: mod_id.map(str::to_string) };
    }

    fn place(at: u64, now: Option<&str>, author: Author) -> ChangedPlace
    {
        let change = Change { at, before: Some(vec![0x55]), now: vec![0xE9], is_code: now.is_some(), leads_to: None, module: None, texts: None };
        return ChangedPlace { change, place: format!("game.exe+0x{at:X}"), before: None, now: now.map(str::to_string), author };
    }

    fn found() -> ChangedCode
    {
        let (one, two) = (author("one.lib", Some("one-pack")), author("two.lib", None));
        return ChangedCode {
            program: "game.exe".to_string(),
            places: vec![place(0x10, Some("jmp one.lib+0x1"), one.clone()), place(0x20, Some("call one.lib+0x2"), one.clone()), place(0x18, Some("jmp two.lib+0x3"), two.clone()), place(0x90, None, Author::Unknown)],
            neighbours: vec![Neighbours { place: "game.exe+0x10".to_string(), first: one, second: two }],
            packed: Vec::new(),
        };
    }

    fn texts_in(shape: &egui::Shape, texts: &mut Vec<(String, egui::Rect)>)
    {
        match shape
        {
            egui::Shape::Text(text) => texts.push((text.galley.text().to_string(), text.visual_bounding_rect())),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| texts_in(shape, texts)),
            _ => {}
        }
    }

    #[test]
    fn a_click_on_a_mod_lists_its_places_and_one_on_a_place_asks_for_its_code()
    {
        let context = egui::Context::default();
        let mut panel = MemoryPanelState::default();
        panel.changed_code = Some(found());
        let frame = |events: Vec<egui::Event>, panel: &mut MemoryPanelState| {
            let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 900.0)));
            let output = context.run(egui::RawInput { events, screen_rect, ..Default::default() }, |context| {
                egui::CentralPanel::default().show(context, |ui| card(ui, panel, true, &|id| return format!("The {id}")));
            });
            let mut texts = Vec::new();
            output.shapes.iter().for_each(|clipped| texts_in(&clipped.shape, &mut texts));
            return texts;
        };
        let click = |words: &str, panel: &mut MemoryPanelState| {
            let texts = frame(Vec::new(), panel);
            let at = texts.iter().find(|(text, _)| return text.contains(words)).unwrap_or_else(|| panic!("no `{words}` in {texts:?}")).1.center();
            let button = |pressed: bool| return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            frame(vec![egui::Event::PointerMoved(at), button(true)], panel);
            frame(vec![button(false)], panel);
            return frame(Vec::new(), panel).into_iter().map(|(text, _)| return text).collect::<Vec<_>>();
        };
        let texts = click("The one-pack \u{b7} one.lib", &mut panel);
        // The line of the warning has the mod's name as well, and is the first one that has it.
        assert_eq!((panel.place.as_str(), panel.place_side), ("game.exe+0x10", PlaceSide::Code), "{texts:?}");

        let texts = click("2 places", &mut panel);
        assert_eq!(panel.chosen_author, Some(author("one.lib", Some("one-pack"))));
        assert!(texts.iter().any(|text| return text == "game.exe+0x20  call one.lib+0x2"), "{texts:?}");
        assert!(!texts.iter().any(|text| return text.contains("two.lib+0x3")), "{texts:?}");
        click("game.exe+0x20", &mut panel);
        assert_eq!(panel.place, "game.exe+0x20");
        // A second click on the mod puts its places away.
        click("2 places", &mut panel);
        assert_eq!(panel.chosen_author, None);
    }
}
