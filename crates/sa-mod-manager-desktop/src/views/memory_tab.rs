//! The Memory page: the values of the running game that are known, the search for one that is not, and
//! what the game does with a place.

use eframe::egui;
use super::hint::Explained;
use super::hints::{memory as hints, window};
use super::icons::{Icon, Weight, labeled_button};
use super::page_columns::{PageColumn, columns_from};
use super::page_parts::{notice, page_head};
use super::super::window::{Connection, EntryDraft, KeeperAsk, ManagerWindow};
use crate::live_memory::table::{Table, from_exchange, to_exchange};
use crate::prelude::{AppError, write_text_atomic};
use crate::theme::colors;
use crate::workspace::byte_tools::{ToolRequest, found_tools, open_in_tool};
use crate::workspace::game_memory::kept::{keep_own_table, own_table};
use crate::workspace::game_memory::program_name;

mod changed_code;
mod keys;
mod known;
mod listed_rows;
mod loaded_mods;
mod many_things;
mod one_place;
mod remembered;
mod searching;
mod speed;

/// The left column has the table, which is read the most.
const TABLE_SHARE: f32 = 1.25;
/// A name with its value, or a place with what stands there, needs no more.
const LEAST_COLUMN: f32 = 440.0;

impl ManagerWindow
{
    pub(crate) fn memory_panel(&mut self, ui: &mut egui::Ui)
    {
        let root = self.game_root();
        if let Some(problem) = self.memory.follow(ui.ctx(), &root)
        {
            self.record_error(problem);
        }
        let shown = self.memory.shown();
        let told = match &shown.connection
        {
            Connection::Open { version: Some(version), .. } => format!("The game runs, version {version}"),
            Connection::Open { version: None, .. } => "The game runs".to_string(),
            Connection::NotRunning => "Start the game, and its values appear here".to_string(),
            Connection::Refused(_) | Connection::Unknown => "The values of the running game".to_string(),
        };
        let mut done = Ok(None);
        page_head(ui, &window::PAGE_MEMORY, &told, |ui| {
            if labeled_button(ui, Icon::Plus, "Add…", Weight::Plain).explained(&hints::ADD).clicked()
            {
                self.memory.draft = Some(EntryDraft { kind: "i32".to_string(), ..EntryDraft::default() });
            }
            let more = ui.menu_button("More", |ui| {
                if ui.button("Take a table in…").explained(&hints::TAKE_IN).clicked()
                {
                    done = self.take_table_in();
                    ui.close_menu();
                }
                if ui.button("Write the table out…").explained(&hints::WRITE_OUT).clicked()
                {
                    done = self.write_table_out();
                    ui.close_menu();
                }
                for found in found_tools().unwrap_or_default().into_iter().filter(|found| return found.program.is_some() && !found.tool.table.is_empty())
                {
                    if ui.button(format!("Open in {}", found.tool.name)).explained(&hints::OPEN_TABLE_IN).clicked()
                    {
                        let request = ToolRequest { tool: Some(&found.tool.id), table: Some(&root), ..ToolRequest::default() };
                        done = open_in_tool(&request).map(|started| return Some(started.left_to_do.unwrap_or_else(|| return format!("opened in {}", started.name))));
                        ui.close_menu();
                    }
                }
            });
            more.response.explained(&hints::MORE_TABLES);
            if shown.connection == Connection::NotRunning
            {
                return;
            }
            let last = shown.last_change.clone().unwrap_or_default();
            ui.add_enabled_ui(!last.is_empty(), |ui| {
                let said = if last.is_empty() { hints::TAKE_BACK.refused("Nothing was changed in this run of the game.") } else { hints::TAKE_BACK.now(&last) };
                if labeled_button(ui, Icon::Undo, hints::TAKE_BACK.name, Weight::Plain).explained(said).clicked()
                {
                    self.memory.ask(KeeperAsk::TakeBack);
                }
            });
        });
        match done
        {
            Ok(Some(words)) => self.status = words,
            Ok(None) => {}
            Err(problem) => self.record_error(problem),
        }
        match &shown.connection
        {
            Connection::Refused(why) => drop(notice(ui, Icon::Lock, colors(ui).warning, why)),
            Connection::Open { only_looking: Some(why), .. } => drop(notice(ui, Icon::Eye, colors(ui).accent, &format!("Only looking: {why}"))),
            _ => {}
        }
        let is_open = matches!(shown.connection, Connection::Open { .. });
        let can_change = matches!(shown.connection, Connection::Open { only_looking: None, .. });
        if shown.connection == Connection::NotRunning
        {
            let has_values = !shown.rows.is_empty();
            let starts = std::cell::Cell::new(false);
            columns_from(LEAST_COLUMN, ui, self, [
                PageColumn::new(TABLE_SHARE, |window, ui| {
                    self::known::draft_card(ui, &mut window.memory);
                    let why_not = if window.is_busy() { "Something else is still being done. The line at the bottom says what" } else { "" };
                    starts.set(self::known::not_running(ui, has_values, why_not));
                    self::keys::card(ui, &mut window.memory, &shown);
                    self::known::table_cards(ui, &mut window.memory, &shown, false);
                    self::remembered::card(ui, &mut window.memory, &shown, false);
                }),
                PageColumn::new(1.0, |_, ui| self::known::while_you_play(ui)),
            ]);
            if starts.get()
            {
                self.run_selected_target(ui.ctx());
            }
            return;
        }
        columns_from(LEAST_COLUMN, ui, self, [
            PageColumn::new(TABLE_SHARE, |window, ui| {
                self::known::draft_card(ui, &mut window.memory);
                self::keys::card(ui, &mut window.memory, &shown);
                self::known::table_cards(ui, &mut window.memory, &shown, can_change);
                self::many_things::card(ui, &mut window.memory, &shown, can_change);
                self::remembered::card(ui, &mut window.memory, &shown, can_change);
                if let Some(speed) = shown.speed.filter(|_| return can_change)
                {
                    self::speed::card(ui, &window.memory, speed, shown.stands_still);
                }
            }),
            PageColumn::new(1.0, |window, ui| {
                self::searching::card(ui, &mut window.memory, &shown, is_open, can_change);
                self::one_place::card(ui, &mut window.memory, is_open, can_change);
                let mut memory = std::mem::take(&mut window.memory);
                self::loaded_mods::card(ui, &mut memory, is_open, &|id| return window.title_of_mod(id));
                self::changed_code::card(ui, &mut memory, is_open, &|id| return window.title_of_mod(id));
                window.memory = memory;
            }),
        ]);
    }

    fn take_table_in(&mut self) -> Result<Option<String>, AppError>
    {
        let Some(path) = rfd::FileDialog::new().set_title("Take a table in").add_filter("Tables", &["CT", "ct"]).pick_file() else
        {
            return Ok(None);
        };
        let text = std::fs::read_to_string(&path).map_err(|why| return AppError::Usage(format!("{}: {why}", path.display())))?;
        let taken = from_exchange(&text, &program_name(&self.game_root())).map_err(AppError::Usage)?;
        let root = self.game_root();
        let mut own = own_table(&root)?;
        let count = own.take_in(taken.table, taken.names)?;
        keep_own_table(&root, &own)?;
        self.memory.ask(KeeperAsk::Reload);
        let left = if taken.notes.is_empty() { String::new() } else { format!("; {}", taken.notes.join("; ")) };
        return Ok(Some(format!("{count} entries taken in{left}")));
    }

    fn write_table_out(&mut self) -> Result<Option<String>, AppError>
    {
        let Some(path) = rfd::FileDialog::new().set_title("Write the table out").set_file_name("table.CT").save_file() else
        {
            return Ok(None);
        };
        let entries = self.memory.shown().rows.into_iter().map(|row| return row.entry).collect();
        let text = to_exchange(&Table { entries }, &program_name(&self.game_root())).map_err(AppError::Usage)?;
        write_text_atomic(&path, &text)?;
        return Ok(Some(format!("written to {}", path.display())));
    }
}
