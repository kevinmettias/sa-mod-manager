//! Why a game left the screen: one that has the whole screen for itself minimizes as soon
//! as another window comes to the front, and be it this one with the map.

use eframe::egui::{self, CornerRadius, Frame, Margin, RichText, Stroke};
use super::game_facts::GameFacts;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, icon_button};
use super::super::state::UiTab;
use super::super::theme::{self, Colors, mixed};
use super::super::window::ManagerWindow;

const REASON: &str = "A game that has the whole screen for itself leaves it when another window comes to the front.";

/// What helps with a game whose package does not say it.
const ELSEWHERE: &str = "To keep it on the screen, look in its display settings for a window without a border.";

impl ManagerWindow
{
    /// A line over the pages that are looked at while playing, as long as the game is
    /// minimized, with the setting that keeps it on the screen. Once closed it stays away.
    pub(crate) fn minimized_game_notice(&self, context: &egui::Context)
    {
        let is_looked_at = self.beside_game.is_open() || matches!(self.tab, UiTab::Home | UiTab::Completion | UiTab::Map);
        let closed = egui::Id::new(("minimized_game_notice", self.inputs.game_root.trim()));
        if !is_looked_at || !self.game_watch.is_minimized() || context.data(|data| return data.get_temp(closed)).unwrap_or(false)
        {
            return;
        }
        let facts = GameFacts::of(context, &self.inputs.game_root);
        let colors = Colors::of(&context.style().visuals);
        let around = Frame::new().fill(colors.window).inner_margin(Margin::symmetric(14, 6));
        egui::TopBottomPanel::top("minimized_game").frame(around).show_separator_line(false).show(context, |ui| {
            let ground = Frame::new()
                .fill(mixed(colors.surface, colors.accent, 0.14))
                .stroke(Stroke::new(1.0_f32, mixed(colors.surface, colors.accent, 0.45)))
                .corner_radius(CornerRadius::same(theme::CONTROL_CORNER))
                .inner_margin(Margin::symmetric(12, 7));
            ground.show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 9.0;
                    Icon::SmallWindow.show(ui, 17.0, colors.accent);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if icon_button(ui, Icon::Close, &hints::map::CLOSE_MINIMIZED).clicked()
                        {
                            context.data_mut(|data| data.insert_temp(closed, true));
                        }
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let title = format!("{} is minimized", facts.name);
                            ui.add(egui::Label::new(RichText::new(title.as_str()).strong()).wrap()).explained(hints::map::MINIMIZED.named(title.as_str()));
                            ui.add(egui::Label::new(theme::muted(ui, REASON)).wrap());
                            ui.add(egui::Label::new(facts.run_in_window.as_deref().unwrap_or(ELSEWHERE)).wrap());
                        });
                    });
                });
            });
        });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::window::{GameNow, GameWatch};

    fn texts_of(window: &ManagerWindow, context: &egui::Context) -> String
    {
        // The line finds its height with the first frame, and draws all of it with the next.
        let draw = || return context.run(egui::RawInput::default(), |context| window.minimized_game_notice(context));
        let _ = draw();
        let output = draw();
        let texts = output.shapes.into_iter().filter_map(|shape| {
            return if let egui::Shape::Text(text) = shape.shape { Some(text.galley.text().to_string()) } else { None };
        });
        return texts.collect::<Vec<_>>().join("\n");
    }

    #[test]
    fn a_game_that_left_the_screen_is_named_with_what_keeps_it_there()
    {
        let root = crate::test_support::test_fixture_root("minimized-game");
        std::fs::create_dir_all(&root).expect("create the game folder");
        let mut window = ManagerWindow::new(root.clone(), crate::preferences::UiPreferences::default());
        window.tab = UiTab::Map;
        let context = egui::Context::default();
        window.game_watch = GameWatch::found(GameNow::default());
        assert_eq!(texts_of(&window, &context), "", "it is on the screen");
        window.game_watch.show_as_minimized();
        let told = texts_of(&window, &context);
        assert!(told.contains("is minimized") && told.contains(ELSEWHERE), "{told}");
        window.tab = UiTab::Import;
        assert_eq!(texts_of(&window, &context), "", "nobody looks at that page while playing");
        std::fs::remove_dir_all(&root).expect("remove the game folder");
    }
}
