//! The bar at the top: which game and which profile are open, what is started,
//! and the look of the window.

use eframe::egui::{self, Margin, RichText, vec2};
use crate::views::page_parts::picker;
use super::game_facts::GameFacts;
use super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::theme::{self, colors};
use super::super::window::{GAME_MENU, ManagerWindow, ROW_HEIGHT, TypedFolder};

const BAR_HEIGHT: f32 = 52.0;
const NEW_PROFILE_FIELD_WIDTH: f32 = 170.0;
const RUN_TARGET_COMBO_WIDTH: f32 = 180.0;
const GAME_ROOT_FIELD_WIDTH: f32 = 420.0;
const GAME_MENU_WIDTH: f32 = 460.0;
const PROFILE_MENU_WIDTH: f32 = 300.0;
/// The room that is kept in the menu for what stands below the games, and the least for them.
const BELOW_GAMES: f32 = 300.0;
const LEAST_OF_GAMES: f32 = 130.0;

/// The most a name in the bar takes before it is cut off.
const NAME_WIDTH: f32 = 240.0;
/// The room left free at both sides of the search.
const ROOM_BESIDE: f32 = 18.0;

/// A window narrower than this has no room for the program's own name.
const LEAST_FOR_TITLE: f32 = 1100.0;

impl ManagerWindow
{
    pub(crate) fn toolbar(&mut self, context: &egui::Context)
    {
        let fill = theme::Colors::of(&context.style().visuals).surface;
        let frame = egui::Frame::new().fill(fill).inner_margin(Margin::symmetric(14, 0));
        egui::TopBottomPanel::top("toolbar").frame(frame).exact_height(BAR_HEIGHT).show(context, |ui| {
            ui.horizontal_centered(|ui| {
                program_mark(ui);
                self.game_menu(ui);
                self.profile_menu(ui);
                let left = ui.min_rect().right();
                let controls = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.run_controls(ui);
                    self.look_and_reload(ui);
                    self.cleanup_notice(ui);
                    return ui.min_rect().left();
                });
                self.finder_opener(ui, left + ROOM_BESIDE..controls.inner - ROOM_BESIDE);
            });
        });
    }

    /// Every game on this computer, the open one's folder and its variants.
    fn game_menu(&mut self, ui: &mut egui::Ui)
    {
        let facts = GameFacts::of(ui.ctx(), &self.inputs.game_root);
        let title = bar_title(ui, "Game", &facts.name);
        let menu = ui.menu_button(title, |ui| {
            ui.set_width(GAME_MENU_WIDTH);
            // What stands below the games has its place in a low window too.
            let room = (ui.ctx().screen_rect().height() - BELOW_GAMES).max(LEAST_OF_GAMES);
            let games = egui::ScrollArea::vertical().max_height(room);
            if games.show(ui, |ui| return self.games_menu(ui)).inner
            {
                ui.close_menu();
            }
            ui.separator();
            self.folder_field(ui);
            ui.horizontal(|ui| {
                if labeled_button(ui, Icon::Folder, "Browse\u{2026}", Weight::Plain).on_hover_text("Pick the game folder").clicked()
                {
                    self.browse_game_folder();
                    ui.close_menu();
                }
                if labeled_button(ui, Icon::Plus, "Initialize", Weight::Plain)
                    .on_hover_text("Create the .sa-mod-manager state folders in the game directory")
                    .clicked()
                {
                    self.initialize_state();
                    ui.close_menu();
                }
            });
            if !facts.variants.is_empty()
            {
                ui.separator();
                ui.label(theme::muted(ui, "Variant that is launched"));
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(self.inputs.variant.is_empty(), "The install's default").clicked()
                    {
                        self.inputs.variant.clear();
                    }
                    for (name, id) in &facts.variants
                    {
                        if ui.selectable_label(self.inputs.variant == *id, name).on_hover_text(id).clicked()
                        {
                            self.inputs.variant = id.clone();
                        }
                    }
                });
            }
        });
        ui.data_mut(|data| data.insert_temp(egui::Id::new(GAME_MENU), menu.response.rect.center()));
        if menu.inner.is_none()
        {
            self.inputs.typed_folder = TypedFolder::default();
            if menu.response.hovered()
            {
                // The games are there when the menu opens.
                let open = self.game_root();
                self.shelf.find(ui.ctx(), &open);
            }
        }
        menu.response.on_hover_text(self.inputs.game_root.trim());
    }

    /// The open game's folder, and another one when it is typed or pasted here.
    fn folder_field(&mut self, ui: &mut egui::Ui)
    {
        ui.label(theme::muted(ui, "Game folder"));
        let mut text = self.inputs.typed_folder.text.clone().unwrap_or_else(|| return self.inputs.game_root.clone());
        let field = ui.add(egui::TextEdit::singleline(&mut text).desired_width(GAME_ROOT_FIELD_WIDTH));
        if field.changed()
        {
            let is_another = text.trim() != self.inputs.game_root.trim();
            self.inputs.typed_folder = TypedFolder { text: is_another.then_some(text), refused: None };
        }
        if self.inputs.typed_folder.text.is_none()
        {
            return;
        }
        let is_entered = field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
        let button = labeled_button(ui, Icon::ChevronRight, "Open this folder", Weight::Main);
        if (button.clicked() || is_entered) && self.open_typed_folder()
        {
            ui.close_menu();
        }
        if let Some(refused) = &self.inputs.typed_folder.refused
        {
            ui.add(egui::Label::new(RichText::new(refused).color(colors(ui).warning)).wrap());
        }
    }

    fn profile_menu(&mut self, ui: &mut egui::Ui)
    {
        let title = bar_title(ui, "Profile", &self.profile_label(&self.selected_profile));
        ui.menu_button(title, |ui| {
            ui.set_width(PROFILE_MENU_WIDTH);
            for profile in self.state.profiles.clone()
            {
                let line = ui.selectable_label(self.selected_profile == profile, self.profile_choice_label(&profile));
                let line = match self.profile_description(&profile)
                {
                    Some(description) => line.on_hover_text(description),
                    None => line,
                };
                if line.clicked()
                {
                    if self.selected_profile != profile
                    {
                        self.selected_profile = profile;
                        self.refresh();
                    }
                    ui.close_menu();
                }
            }
            ui.separator();
            ui.label(theme::muted(ui, "New profile"));
            ui.horizontal(|ui| {
                let field = egui::TextEdit::singleline(&mut self.inputs.profiles.new).hint_text("Name");
                let field = ui.add_sized([NEW_PROFILE_FIELD_WIDTH, ROW_HEIGHT], field);
                let is_entered = field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
                let is_named = !self.inputs.profiles.new.trim().is_empty();
                let create = ui.add_enabled_ui(is_named, |ui| return labeled_button(ui, Icon::Plus, "Create", Weight::Plain)).inner;
                if is_named && (create.clicked() || is_entered)
                {
                    self.create_profile();
                    ui.close_menu();
                }
            });
        });
    }

    /// What is started and the button that starts it. Target 0 is the current
    /// profile; target N is executable N - 1.
    fn run_controls(&mut self, ui: &mut egui::Ui)
    {
        const PROFILE_TARGET: &str = "Current profile";
        let tool = self.selected_run_target.checked_sub(1).and_then(|index| return self.executables.get(index));
        let selected = tool.map_or_else(|| return PROFILE_TARGET.to_string(), |tool| return tool.name.clone());
        let is_profile = self.selected_run_target == 0;
        // A second start would only be refused, so the button tells why.
        let is_playing = is_profile && self.is_game_running();
        let (text, hint) = match (is_profile, self.steam_launcher())
        {
            _ if is_playing => ("Playing", ""),
            (true, Some(steam)) if steam.stays_open() => ("Play through Steam", "Make this profile active and let Steam launch it. This window stays open."),
            (true, Some(_)) => ("Play through Steam", "Make this profile active, close the manager, and let Steam launch it"),
            (true, None) => ("Play", "Start the game with this profile"),
            (false, _) => ("Run tool", "Start the chosen tool"),
        };
        let is_idle = !self.is_busy() && !is_playing;
        let why_not = if is_playing { "The game runs. It can be started again once it has closed" } else { "A background task is running" };
        let button = ui.add_enabled_ui(is_idle, |ui| return labeled_button(ui, Icon::Play, text, Weight::Main)).inner;
        if button.on_hover_text(hint).on_disabled_hover_text(why_not).clicked()
        {
            self.run_selected_target(ui.ctx());
        }
        if self.executables.is_empty()
        {
            return;
        }
        let names: Vec<String> = self.executables.iter().map(|tool| return tool.name.clone()).collect();
        picker("toolbar_run_target")
            .selected_text(selected)
            .width(RUN_TARGET_COMBO_WIDTH)
            .truncate()
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.selected_run_target, 0, PROFILE_TARGET);
                for (index, name) in names.iter().enumerate()
                {
                    ui.selectable_value(&mut self.selected_run_target, index.saturating_add(1), name);
                }
            })
            .response
            .on_hover_text("What the button beside it starts");
    }

    fn look_and_reload(&mut self, ui: &mut egui::Ui)
    {
        ui.add_space(4.0);
        if icon_button(ui, Icon::Reload, "Read the profiles, the mods and the state from disk again (Ctrl+R)").clicked()
        {
            self.refresh();
        }
        let small = "Small window beside the game, with the map around you and what is near (Ctrl+B)";
        if icon_button(ui, Icon::SmallWindow, small).clicked()
        {
            self.go_beside_game(ui.ctx());
        }
        let (icon, name) = if self.dark_mode { (Icon::Sun, "Light appearance") } else { (Icon::Moon, "Dark appearance") };
        if icon_button(ui, icon, name).clicked()
        {
            self.dark_mode = !self.dark_mode;
        }
    }

    fn cleanup_notice(&mut self, ui: &mut egui::Ui)
    {
        let Some(summary) = self.pending_cleanup_summary() else
        {
            return;
        };
        let warning = colors(ui).warning;
        if ui.button("Clean finished").on_hover_text(&summary).clicked()
        {
            self.request_cleanup_finished();
        }
        let count = self.pending_runs.len();
        let text = if count == 1 { "1 run to clean up".to_string() } else { format!("{count} runs to clean up") };
        ui.colored_label(warning, text).on_hover_text(summary);
        Icon::Warning.show(ui, 16.0, warning);
    }
}

/// The program's sign and, where there is room, its name.
fn program_mark(ui: &mut egui::Ui)
{
    let colors = colors(ui);
    let (cell, _) = ui.allocate_exact_size(egui::Vec2::splat(sa_mod_manager_logo::SIDE), egui::Sense::hover());
    paint_program_mark(ui.painter(), cell, colors);
    if ui.ctx().screen_rect().width() >= LEAST_FOR_TITLE
    {
        ui.label(theme::strong(ui, "SA Mod Manager", theme::SUBTITLE_SIZE));
    }
    ui.add_space(10.0);
}

/// The program's sign over all of a square.
pub(crate) fn paint_program_mark(painter: &egui::Painter, cell: egui::Rect, colors: &theme::Colors)
{
    let scale = cell.width() / sa_mod_manager_logo::SIDE;
    painter.rect_filled(cell, sa_mod_manager_logo::CORNER * scale, colors.accent);
    Icon::Content.paint(painter, cell.center(), sa_mod_manager_logo::LAYERS_SIDE * scale, colors.on_accent);
}

/// A small word and the name it is about, on the button of a menu.
pub(super) fn bar_title(ui: &egui::Ui, word: &str, name: &str) -> std::sync::Arc<egui::Galley>
{
    let colors = colors(ui);
    let format = |font: egui::FontId, color: egui::Color32| {
        return egui::TextFormat { font_id: font, color, valign: egui::Align::Center, ..Default::default() };
    };
    let mut job = egui::text::LayoutJob::default();
    job.append(word, 0.0, format(egui::FontId::proportional(theme::SMALL_SIZE), colors.faint));
    job.append(name, 8.0, format(theme::strong_font(ui.style(), theme::BODY_SIZE), colors.text));
    job.append("\u{25be}", 8.0, format(egui::FontId::proportional(theme::SMALL_SIZE), colors.muted));
    job.wrap = egui::text::TextWrapping::truncate_at_width(NAME_WIDTH + vec2(60.0, 0.0).x);
    return ui.fonts(|fonts| return fonts.layout_job(job));
}
