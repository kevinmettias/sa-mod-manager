//! The crash that ended the last run: where it was, whether it is the same one again, and
//! what is different since the game last ran well.

use eframe::egui::{self, CornerRadius, Margin, Sense, Stroke, Vec2, vec2};
use super::super::super::window::ManagerWindow;
use super::super::cards::{CARD_GAP, overline};
use super::super::crash_words::{crash_meaning, crash_place, crash_way, is_by_compatibility_mode, files_left, how_often, open_left_file};
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::mod_tile::paint_mod_tile;
use super::super::moments::{day_named, lasting, moment_named};
use super::super::page_columns::{PageColumn, columns_from};
use super::super::page_parts::{counted, told};
use super::super::UiTab;
use crate::theme::{self, colors};
use crate::game_launch::{compatibility_modes, take_compatibility_mode_away};
use crate::window::{ConfirmAction, PendingConfirm};
use crate::workspace::{KnownCrash, ModsChanged, active_environment_root};

const SIGN_SIDE: f32 = 40.0;
const TILE_SIDE: f32 = 26.0;
const LINE_HEIGHT: f32 = 32.0;
/// The columns stand beside each other from this width on.
const LEAST_COLUMN: f32 = 380.0;
/// How many mods are named before they are only counted.
const MOST_NAMED: usize = 5;

impl ManagerWindow
{
    /// Nothing after a run that ended well.
    pub(in crate::views) fn last_crash_card(&mut self, ui: &mut egui::Ui)
    {
        if self.is_game_running()
        {
            return;
        }
        let Some(known) = self.crash_of_last_run() else
        {
            return;
        };
        let colors = colors(ui);
        let frame = egui::Frame::new()
            .fill(theme::mixed(colors.surface, colors.danger, 0.06))
            .stroke(Stroke::new(1.0_f32, theme::mixed(colors.line, colors.danger, 0.35)))
            .corner_radius(CornerRadius::same(theme::CARD_CORNER))
            .inner_margin(Margin::same(14));
        frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            self.crash_head(ui, &known);
            ui.add_space(6.0);
            columns_from(LEAST_COLUMN, ui, self, [
                PageColumn::new(1.0, |window, ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    overline(ui, &hints::launch::CRASH_MEANING);
                    ui.add(egui::Label::new(crash_meaning(&known)).wrap());
                    if let Some(way) = crash_way(&known, &|id| return window.title_of_mod(id))
                    {
                        ui.add(egui::Label::new(way).wrap()).explained(&hints::launch::CRASH_WAY);
                    }
                    let history = window.crash_watch.shown();
                    told(ui, &how_often(&history.at_place_of(&known.crash)));
                }),
                PageColumn::new(1.0, |window, ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    window.since_the_good_run(ui, &known);
                }),
            ]);
            ui.add_space(4.0);
            self.crash_buttons(ui, &known);
        });
        ui.add_space(CARD_GAP - ui.spacing().item_spacing.y);
    }

    fn crash_head(&self, ui: &mut egui::Ui, known: &KnownCrash)
    {
        let colors = colors(ui);
        ui.horizontal(|ui| {
            let (sign, mark) = ui.allocate_exact_size(Vec2::splat(SIGN_SIDE), Sense::hover());
            mark.explained(&hints::launch::LAST_CRASH);
            ui.painter().rect_filled(sign, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, colors.danger, 0.24));
            Icon::Warning.paint(ui.painter(), sign.center(), SIGN_SIDE * 0.5, colors.danger);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let place = crash_place(known, |id| return self.title_of_mod(id));
                let title = format!("The last run crashed {place}");
                ui.add(egui::Label::new(theme::strong(ui, title.as_str(), theme::SUBTITLE_SIZE)).wrap()).explained(hints::launch::LAST_CRASH.named(title));
                let length = known.crash.ran_for_seconds.map(|seconds| return format!(", after {}", lasting(seconds))).unwrap_or_default();
                let facts = format!(
                    "{}{length}  \u{b7}  {} at {}",
                    moment_named(known.crash.at_unix),
                    known.crash.exception(),
                    known.crash.place()
                );
                ui.add(egui::Label::new(theme::muted(ui, facts)).wrap()).explained(&hints::launch::CRASH_FACTS);
            });
        });
    }

    /// Say what would be taken away, and do it when the person agrees.
    fn ask_without_compatibility_mode(&mut self)
    {
        let root = self.game_root();
        let modes = compatibility_modes(&root, &active_environment_root(&root));
        let of_windows: Vec<String> = modes.iter().filter(|mode| return mode.is_by_windows && !mode.is_for_everybody).map(|mode| return format!("{}: {}", mode.program.display(), mode.modes.join(", "))).collect();
        if of_windows.is_empty()
        {
            self.status = "Windows has chosen no compatibility mode for this game that can be taken away here".to_string();
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Run without the compatibility mode?".to_string(),
            message: format!("Windows chose this by itself:\n{}\n\nIt is kept, and `windows-mode restore` puts it back.", of_windows.join("\n")),
            confirm_label: "Take it away".to_string(),
            action: ConfirmAction::TakeCompatibilityModeAway,
        });
    }

    pub(crate) fn take_compatibility_mode_away(&mut self)
    {
        let root = self.game_root();
        for mode in compatibility_modes(&root, &active_environment_root(&root)).iter().filter(|mode| return mode.is_by_windows && !mode.is_for_everybody)
        {
            match take_compatibility_mode_away(&root, mode)
            {
                Ok(()) => self.status = format!("{} runs without the compatibility mode from now on", mode.program.display()),
                Err(why) => self.record_error(why),
            }
        }
    }

    /// The mods that came and went since the game last ran well: what is new is what to
    /// look at first.
    fn since_the_good_run(&mut self, ui: &mut egui::Ui, known: &KnownCrash)
    {
        let Some(since) = self.since_it_ran_well(known) else
        {
            overline(ui, &hints::launch::SINCE_GOOD_RUN);
            told(ui, "There is no record of a run with this profile that went well before.");
            return;
        };
        overline(ui, hints::launch::SINCE_GOOD_RUN.named(format!("Since it last ran well, {} for {}", day_named(since.ended_unix), lasting(since.lasted))));
        match since.mods
        {
            None => told(ui, "Which mods were on in that run was not noted yet, so what changed since cannot be told."),
            Some(ModsChanged { added, taken_out }) if added.is_empty() && taken_out.is_empty() => {
                told(ui, "The same mods are on as in that run. It can be a setting, a file that a mod brought anew, or the save.");
            }
            Some(ModsChanged { added, taken_out }) =>
            {
                let each: Vec<(bool, String)> = added.into_iter().map(|id| return (true, id)).chain(taken_out.into_iter().map(|id| return (false, id))).collect();
                for (is_new, id) in each.iter().take(MOST_NAMED)
                {
                    self.changed_mod(ui, *is_new, id);
                }
                let left = each.len().saturating_sub(MOST_NAMED);
                if left > 0
                {
                    told(ui, &format!("and {}", counted(left, "more mod", "more mods")));
                }
            }
        }
    }

    /// A mod that is on since, or no longer. A click opens its details.
    fn changed_mod(&mut self, ui: &mut egui::Ui, is_new: bool, id: &str)
    {
        let display = self.mod_display(id);
        let title = self.title_of_mod(id);
        let picture = display.thumbnail_path.as_deref().and_then(|path| return self.thumbnails.get_or_load(ui.ctx(), path)).map(|picture| return picture.id());
        let is_there = self.state.mods.iter().any(|item| return item.config.id == id);
        let sense = if is_there { Sense::click() } else { Sense::hover() };
        let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), sense);
        let words = if is_new { format!("{title} is on since") } else { format!("{title} is no longer on") };
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, is_there, &words));
        let colors = colors(ui);
        if response.hovered() && is_there
        {
            ui.painter().rect_filled(line, CornerRadius::same(theme::CONTROL_CORNER), theme::mixed(colors.surface, colors.text, 0.07));
        }
        let tile = egui::Rect::from_min_size(egui::pos2(line.left() + 4.0, line.center().y - TILE_SIDE / 2.0), Vec2::splat(TILE_SIDE));
        paint_mod_tile(ui, tile, [id, &title], picture, if is_new { 1.0 } else { 0.45 });
        let (mark, color, state) = if is_new { (Icon::Plus, colors.done, "new") } else { (Icon::Minus, colors.muted, "off") };
        let font = egui::FontId::proportional(theme::SMALL_SIZE);
        let state = ui.painter().layout_no_wrap(state.to_string(), font, color);
        let state_at = line.right() - state.size().x - 8.0;
        ui.painter().galley(egui::pos2(state_at, line.center().y - state.size().y / 2.0), state, color);
        mark.paint(ui.painter(), egui::pos2(state_at - 12.0, line.center().y), 12.0, color);
        let room = state_at - 26.0 - tile.right() - 10.0;
        let name = super::super::mod_tile::cut(ui, &title, egui::FontId::proportional(theme::BODY_SIZE), colors.text, room);
        ui.painter().galley(egui::pos2(tile.right() + 10.0, line.center().y - name.size().y / 2.0), name, colors.text);
        let why_not = if is_there { "" } else { "It is no longer in the library, so there are no details to open." };
        if response.explained(hints::launch::CHANGED_MOD.named(&title).now(&words).refused(why_not)).clicked()
        {
            self.open_mod_details(id);
        }
    }

    fn crash_buttons(&mut self, ui: &mut egui::Ui, known: &KnownCrash)
    {
        ui.horizontal_wrapped(|ui| {
            if let Some(id) = known.of_mod.as_deref()
                && labeled_button(ui, Icon::Edit, "Look at the mod", Weight::Plain).explained(&hints::launch::CRASH_MOD).clicked()
            {
                self.open_mod_details(id);
            }
            if is_by_compatibility_mode(known)
                && labeled_button(ui, Icon::Close, hints::launch::WITHOUT_COMPATIBILITY.name, Weight::Plain).explained(&hints::launch::WITHOUT_COMPATIBILITY).clicked()
            {
                self.ask_without_compatibility_mode();
            }
            for (hint, path) in files_left(&known.crash.files)
            {
                if labeled_button(ui, Icon::File, hint.name, Weight::Plain).explained(hint.about(path.display().to_string())).clicked()
                {
                    open_left_file(path);
                }
            }
            if labeled_button(ui, Icon::Health, "Check the health", Weight::Plain).explained(&hints::launch::CRASH_HEALTH).clicked()
            {
                self.tab = UiTab::Health;
            }
            if self.crash_watch.shown().crashes.len() > 1
                && labeled_button(ui, Icon::Telemetry, "Every crash", Weight::Plain).explained(&hints::launch::EVERY_CRASH).clicked()
            {
                self.tab = UiTab::Telemetry;
            }
        });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::game_launch::{CrashFiles, CrashedIn};
    use crate::preferences::UiPreferences;
    use crate::test_support::test_fixture_root;
    use crate::views::shown_words::{press, shown_words};
    use crate::window::PlayedRun;
    use crate::window::crash_watch::tests::crash_in;
    use crate::workspace::CrashHistory;

    const NOON: u64 = 1_790_000_000;

    /// A window whose last run lasted eight minutes, with these crashes on record.
    fn window(name: &str, crashes: Vec<KnownCrash>) -> ManagerWindow
    {
        let root = test_fixture_root(name);
        std::fs::create_dir_all(&root).expect("create the game folder");
        let mut window = ManagerWindow::new(root, UiPreferences::default());
        window.telemetry.runs = vec![PlayedRun {
            created_unix: NOON,
            profile: "Main".to_string(),
            lasted: Some(480),
            has_failed: false,
            told: "Played 8 min".to_string(),
            is_now: false,
        }];
        window.crash_watch.show(CrashHistory { crashes });
        return window;
    }

    fn shown(window: &mut ManagerWindow) -> String
    {
        return shown_words(|context| {
            egui::CentralPanel::default().show(context, |ui| window.last_crash_card(ui));
        });
    }

    #[test]
    fn a_run_that_crashed_says_where_and_whether_it_did_before()
    {
        let file = || return CrashedIn::GameFile("scripts/wings.asi".to_string());
        let mut newest = crash_in(file(), "wings.asi", NOON + 480);
        newest.crash.files = CrashFiles { report: Some("crash.txt".into()), ..CrashFiles::default() };
        let mut window = window("last-crash-told", vec![newest, crash_in(file(), "wings.asi", NOON - 90_000)]);
        let words = shown(&mut window);
        for expected in ["The last run crashed in wings.asi", "wings.asi+0x1b27", "It crashed 2 times at this place", "Its report", "Every crash"]
        {
            assert!(words.contains(expected), "{expected} is missing in {words}");
        }
        assert!(!words.contains("Memory dump"), "there is none: {words}");
        press(|context| {
            egui::CentralPanel::default().show(context, |ui| window.last_crash_card(ui));
        }, "Every crash");
        assert!(window.tab == UiTab::Telemetry);
    }

    #[test]
    fn nothing_is_told_after_a_run_that_ended_well()
    {
        let mut window = window("last-crash-none", vec![crash_in(CrashedIn::GameProgram, "Skylark.exe", NOON - 90_000)]);
        assert_eq!(shown(&mut window), "");
    }

    #[test]
    fn the_mods_that_changed_are_named()
    {
        let mut window = window("last-crash-changes", Vec::new());
        let words = shown_words(|context| {
            egui::CentralPanel::default().show(context, |ui| {
                window.changed_mod(ui, true, "wings");
                window.changed_mod(ui, false, "birds");
            });
        });
        assert!(words.contains("wings") && words.contains("new") && words.contains("birds") && words.contains("off"), "{words}");
    }
}
