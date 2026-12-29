//! What a page shows when it could not read what belongs on it, and the strip that
//! says what went wrong over a page that has something to show all the same.

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use super::cards::card;
use super::hint::{Explained, Said};
use super::hints;
use super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::state::UiTab;
use super::super::theme::{self, colors, mixed};
use super::super::window::ManagerWindow;

const CARD_WIDTH: f32 = 600.0;

/// How much of the height stays free above a card that stands alone.
const ROOM_ABOVE: f32 = 0.12;

const SIGN_SIDE: f32 = 44.0;

/// A reason that is longer than this scrolls.
const REASON_HEIGHT: f32 = 220.0;

impl ManagerWindow
{
    /// Why a page that reads the save has nothing to show; or, when something of it
    /// `is_shown` all the same, why that is not of the newest save.
    pub(super) fn page_failure(&mut self, ui: &mut egui::Ui, title: &str, error: &str, is_shown: bool)
    {
        if is_shown
        {
            failure_strip(ui, error, None);
        }
        else if self.has_no_save()
        {
            if no_save_card(ui, error)
            {
                self.tab = UiTab::Saves;
            }
        }
        else
        {
            let instead = self.readable_instead();
            match failure_card(ui, title, error, instead.as_ref().map(|(_, line)| return line))
            {
                None => {}
                Some(WayOn::ReadAgain) => self.read_all_again(),
                Some(WayOn::Saves) => self.tab = UiTab::Saves,
                Some(WayOn::Instead) => self.choose_save(instead.map(|(place, _)| return place)),
            }
        }
    }
}

/// What can be done where a page has nothing to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WayOn
{
    ReadAgain,
    Saves,
    /// Show the save that can be read.
    Instead,
}

/// Say why the page has nothing to show, with the words of the error below what they
/// mean, and what can be done: `instead` is the name and the time of a save that can be read.
fn failure_card(ui: &mut egui::Ui, title: &str, reason: &str, instead: Option<&[String; 2]>) -> Option<WayOn>
{
    let danger = colors(ui).danger;
    return lone_card(ui, Icon::Warning, danger, hints::launch::PAGE_FAILED.named(title), |ui| {
        ui.add(egui::Label::new(theme::muted(ui, "Something it needs could not be read. Your saves are as they were.")).wrap());
        let ground = Frame::new().fill(colors(ui).sunken).corner_radius(CornerRadius::same(theme::CONTROL_CORNER)).inner_margin(Margin::symmetric(12, 10));
        let box_of_words = ground.stroke(Stroke::new(1.0_f32, colors(ui).line)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(REASON_HEIGHT).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(reason.trim_end()).monospace().size(theme::SMALL_SIZE)).wrap());
            });
        });
        box_of_words.response.explained(&hints::launch::FAILURE_REASON);
        if let Some([name, when]) = instead
        {
            ui.add(egui::Label::new(format!("The newest save that can be read is {name}, {when}.")).wrap());
        }
        let mut way_on = None;
        ui.horizontal_wrapped(|ui| {
            if instead.is_some() && labeled_button(ui, Icon::Saves, "Show that save", Weight::Main).explained(&hints::launch::SHOW_THAT_SAVE).clicked()
            {
                way_on = Some(WayOn::Instead);
            }
            let weight = if instead.is_some() { Weight::Plain } else { Weight::Main };
            if labeled_button(ui, Icon::Reload, "Read again", weight).explained(&hints::launch::READ_AGAIN).clicked()
            {
                way_on = Some(WayOn::ReadAgain);
            }
            if labeled_button(ui, Icon::Clock, "All saves", Weight::Plain).explained(&hints::launch::ALL_SAVES).clicked()
            {
                way_on = Some(WayOn::Saves);
            }
            if labeled_button(ui, Icon::Copy, "Copy the text", Weight::Plain).explained(&hints::launch::COPY_REASON).clicked()
            {
                ui.ctx().copy_text(reason.to_string());
            }
        });
        return way_on;
    });
}

/// Say that the game has no save yet. True when the page of the saves shall open.
fn no_save_card(ui: &mut egui::Ui, reason: &str) -> bool
{
    let accent = colors(ui).accent;
    return lone_card(ui, Icon::Saves, accent, &hints::launch::NO_SAVE, |ui| {
        ui.add(egui::Label::new("Play the game and save once. After that, what you have done shows here by itself.").wrap());
        ui.add(egui::Label::new(theme::muted(ui, reason)).wrap());
        return labeled_button(ui, Icon::Saves, "See where the saves are looked for", Weight::Plain).explained(&hints::launch::SAVE_PLACES).clicked();
    });
}

/// A card in the upper middle of an empty page: a sign on a tile, the title beside
/// it, and what `draw` has to say below.
pub(super) fn lone_card<'a, Drawn>(ui: &mut egui::Ui, sign: Icon, color: Color32, title: impl Into<Said<'a>>, draw: impl FnOnce(&mut egui::Ui) -> Drawn) -> Drawn
{
    let title = title.into();
    ui.add_space(ui.available_height() * ROOM_ABOVE);
    let width = CARD_WIDTH.min(ui.available_width());
    let side = ((ui.available_width() - width) / 2.0).max(0.0);
    return ui.horizontal_top(|ui| {
        ui.add_space(side);
        return ui.vertical(|ui| {
            ui.set_width(width);
            return card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    let (tile, mark) = ui.allocate_exact_size(Vec2::splat(SIGN_SIDE), egui::Sense::hover());
                    mark.titled(title.clone());
                    ui.painter().rect_filled(tile, CornerRadius::same(theme::CONTROL_CORNER), mixed(colors(ui).surface, color, 0.2));
                    sign.paint(ui.painter(), tile.center(), SIGN_SIDE * 0.5, color);
                    ui.add(egui::Label::new(theme::strong(ui, title.name(), theme::SUBTITLE_SIZE)).wrap()).titled(title);
                });
                return draw(ui);
            });
        }).inner;
    }).inner;
}

/// A line that says what went wrong, on a ground that is seen. Its first line is
/// shown and the whole of it is the hint. True when its cross was clicked.
pub(super) fn failure_strip(ui: &mut egui::Ui, message: &str, closes: Option<&str>) -> bool
{
    let colors = colors(ui);
    let first = message.trim().lines().next().unwrap_or_default();
    let ground = Frame::new()
        .fill(mixed(colors.surface, colors.danger, 0.14))
        .stroke(Stroke::new(1.0_f32, mixed(colors.surface, colors.danger, 0.45)))
        .corner_radius(CornerRadius::same(theme::CONTROL_CORNER))
        .inner_margin(Margin::symmetric(12, 5));
    return ground.show(ui, |ui| {
        let mut is_closed = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            Icon::Warning.show(ui, 17.0, colors.danger).explained(hints::launch::MESSAGE_LINE.about(message.trim()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(hint) = closes
                {
                    is_closed = icon_button(ui, Icon::Close, hints::window::ERROR_CLOSE.named(hint)).clicked();
                }
                if icon_button(ui, Icon::Copy, &hints::launch::COPY_MESSAGE).clicked()
                {
                    ui.ctx().copy_text(message.to_string());
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(first).color(colors.text)).truncate()).explained(hints::launch::MESSAGE_LINE.about(message.trim()));
                });
            });
        });
        return is_closed;
    }).inner;
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// The words that `draw` puts on the screen.
    fn texts(draw: impl FnMut(&mut egui::Ui)) -> Vec<String>
    {
        let mut draw = draw;
        let context = egui::Context::default();
        let output = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| draw(ui));
        });
        let mut found = Vec::new();
        for shape in output.shapes
        {
            if let egui::Shape::Text(text) = shape.shape
            {
                found.push(text.galley.text().to_string());
            }
        }
        return found;
    }

    #[test]
    fn the_strip_has_one_line_and_the_card_has_all_of_the_reason()
    {
        let reason = "the list is broken\nline 9: [clock]\n";
        let strip = texts(|ui| {
            assert!(!failure_strip(ui, reason, Some("Close")));
        });
        assert!(strip.iter().any(|text| return text == "the list is broken"), "{strip:?}");
        assert!(!strip.iter().any(|text| return text.contains("line 9")), "{strip:?}");
        let card = texts(|ui| {
            assert_eq!(failure_card(ui, "The list cannot be shown", reason, None), None);
        });
        assert!(!card.iter().any(|text| return text == "Show that save"), "{card:?}");
        assert!(card.iter().any(|text| return text.contains("line 9: [clock]")), "{card:?}");
        assert!(card.iter().any(|text| return text == "Read again"), "{card:?}");
        let other = ["A Job \u{b7} 50.8%".to_string(), "24 Dec 2026, 00:38".to_string()];
        let card = texts(|ui| {
            assert_eq!(failure_card(ui, "The list cannot be shown", reason, Some(&other)), None);
        });
        assert!(card.iter().any(|text| return text.contains("is A Job \u{b7} 50.8%, 24 Dec 2026")), "{card:?}");
        assert!(card.iter().any(|text| return text == "Show that save"), "{card:?}");
    }
}
