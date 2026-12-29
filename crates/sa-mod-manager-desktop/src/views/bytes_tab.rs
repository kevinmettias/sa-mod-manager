//! The Bytes page: any file as bytes, to look at, search and change, with what a package knows about
//! the places of a save.

use eframe::egui;
use std::path::{Path, PathBuf};
use super::cards::card_frame;
use super::hint::Explained;
use super::hints::{bytes as hints, window};
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{nothing_here, notice, page_head, text_field};
use super::search_field::search_field;
use super::super::window::{BytesPanelState, BytesSide, ManagerWindow};
use crate::prelude::AppError;
use crate::theme::{self, colors};
use crate::workspace::byte_tools::{ToolRequest, found_tools, open_in_tool};

mod beside;
mod change_side;
mod checksum_side;
mod compared_side;
mod following_side;
mod hex_view;
mod inside_side;
mod many_list;
mod notes;
mod overview;
mod picture_side;
mod rows_side;
mod script_side;
mod template_tree;
mod typing;

/// The list beside the bytes, as wide as its longest usual line.
/// The panel beside the bytes has at least this, where the window is wide enough.
const BESIDE_WIDTH: f32 = 400.0;
const BETWEEN: f32 = 12.0;
const SEARCH_WIDTH: f32 = 220.0;
const PLACE_WIDTH: f32 = 110.0;

/// The kinds that can be searched for, and the words for them.
const SEARCHED: [(&str, &str); 9] = [
    ("hex", "Bytes"), ("text", "Text"), ("utf16", "Wide text"), ("i32", "Whole number"), ("i16", "Short number"), ("u8", "One byte"),
    ("f32", "Real number"), ("f64", "Long real number"), ("regex", "Expression"),
];

/// What the head of the page was asked for. It is done after the page is drawn.
enum Wish
{
    Open,
    Write,
    KeepInProfile,
    WriteCopy,
    TakeBack,
    Compare,
    TextTable,
    InTool(String),
    BackToWhole,
    FollowSaves(bool),
    Close,
}

/// What is looked for, and as what. Says whether Enter was pressed in it.
fn search_words(ui: &mut egui::Ui, bytes: &mut BytesPanelState) -> bool
{
    let kind = SEARCHED.iter().find(|(id, _)| return *id == bytes.search_kind).map_or("Bytes", |(_, words)| return *words);
    let kinds = egui::ComboBox::from_id_salt("bytes_search_kind").selected_text(kind).show_ui(ui, |ui| {
        for (id, words) in SEARCHED
        {
            ui.selectable_value(&mut bytes.search_kind, id.to_string(), words);
        }
    });
    kinds.response.explained(&hints::SEARCH_KIND);
    let field = search_field(ui, &mut bytes.search, SEARCH_WIDTH, &hints::SEARCH);
    if std::mem::take(&mut bytes.wants_search)
    {
        field.request_focus();
    }
    return field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
}

impl ManagerWindow
{
    pub(crate) fn bytes_panel(&mut self, ui: &mut egui::Ui)
    {
        match self.bytes.look_for_save(ui.ctx())
        {
            Ok(true) => self.status = "the game has saved".to_string(),
            Ok(false) => {}
            Err(problem) => self.record_error(problem),
        }
        let mut wish = None;
        self.bytes_head(ui, &mut wish);
        self.unwritten_question(ui);
        if self.bytes.open.is_none()
        {
            ui.add_space(40.0);
            nothing_here(ui, "No file is open", "Open any file: a save, a program, a mod's data. Nothing is changed before you write it");
            if ui.vertical_centered(|ui| return labeled_button(ui, Icon::Folder, "Open a file…", Weight::Main).explained(hints::OPEN.named("Open a file…")).clicked()).inner
            {
                wish = Some(Wish::Open);
            }
            ui.add_space(24.0);
            self.search_without_file(ui);
        }
        else
        {
            self.bytes_tools(ui);
            ui.add_space(6.0);
            let (whole, height) = (ui.available_width(), ui.available_height());
            // The lines need no more than their width; what is beside them can use the rest.
            let most = (whole - BESIDE_WIDTH.min(whole * 0.45) - BETWEEN).max(0.0);
            let width = self::hex_view::whole_width(ui, &self.bytes).min(most);
            let column = egui::Layout::top_down(egui::Align::Min);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = BETWEEN;
                let bytes = ui.allocate_ui_with_layout(egui::vec2(width, height), column, |ui| {
                    return card_frame(ui).show(ui, |ui| return self::hex_view::show(ui, &mut self.bytes)).inner;
                });
                if let Err(problem) = bytes.inner
                {
                    self.record_error(problem);
                }
                let rest = egui::vec2(ui.available_width(), height);
                let answer = ui.allocate_ui_with_layout(rest, column, |ui| return self::beside::show(ui, &mut self.bytes)).inner;
                if let Err(problem) = answer
                {
                    self.record_error(problem);
                }
            });
        }
        if let Some(wish) = wish
        {
            self.do_with_bytes(wish);
        }
        if let Some(path) = self.bytes.wants_open.take()
        {
            self.open_or_ask(Some(path));
        }
    }

    /// Without a file the question is mostly which one has something in it.
    fn search_without_file(&mut self, ui: &mut egui::Ui)
    {
        let root = self.game_root();
        let mut done = Ok(());
        card_frame(ui).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let is_asked = search_words(ui, &mut self.bytes);
                done = self::many_list::buttons(ui, &mut self.bytes, &root);
                if is_asked && !self.bytes.search.is_empty()
                {
                    done = self.bytes.find_in_many(ui.ctx(), &root, None);
                }
            });
            match self::many_list::show(ui, &mut self.bytes)
            {
                Ok(path) => self.bytes.wants_open = path,
                Err(problem) => done = Err(problem),
            }
        });
        if let Err(problem) = done
        {
            self.record_error(problem);
        }
    }

    fn bytes_head(&mut self, ui: &mut egui::Ui, wish: &mut Option<Wish>)
    {
        let open = self.bytes.open.as_ref();
        let told = open.map_or_else(
            || return "Look into any file, and change it byte by byte".to_string(),
            |open| {
                use crate::byte_editing::source::ByteSource;
                let length = open.file.document.end();
                return match &open.from
                {
                    Some(from) if from.key.is_some() => format!("{} without its key  \u{b7}  {length} bytes", from.file.display()),
                    Some(from) => format!("What is packed at {:X} in {}  \u{b7}  {length} bytes", from.at, from.file.display()),
                    None => format!("{}  \u{b7}  {length} bytes", open.file.path().display()),
                };
            },
        );
        let is_open = open.is_some();
        let has_unwritten = self.bytes.has_unwritten();
        let root = self.game_root();
        let is_of_game = open.is_some_and(|open| return open.file.path().starts_with(&root));
        page_head(ui, &window::PAGE_BYTES, &told, |ui| {
            if open.is_some_and(|open| return open.from.is_some()) && labeled_button(ui, Icon::Undo, "Back to the whole file", Weight::Plain).explained(&hints::BACK_TO_WHOLE).clicked()
            {
                *wish = Some(Wish::BackToWhole);
            }
            if is_open && labeled_button(ui, Icon::Close, "Close", Weight::Plain).explained(&hints::CLOSE).clicked()
            {
                *wish = Some(Wish::Close);
            }
            if labeled_button(ui, Icon::Folder, "Open…", Weight::Plain).explained(&hints::OPEN).clicked()
            {
                *wish = Some(Wish::Open);
            }
            if !is_open
            {
                return;
            }
            let more = ui.menu_button("More", |ui| {
                if ui.button("Write to a new file…").explained(&hints::WRITE_COPY).clicked()
                {
                    *wish = Some(Wish::WriteCopy);
                    ui.close_menu();
                }
                let is_followed = self.bytes.saves.is_some();
                if ui.button(if is_followed { "Stop following the saves" } else { "Follow the game's saves" }).explained(&hints::FOLLOW_SAVES).clicked()
                {
                    *wish = Some(Wish::FollowSaves(!is_followed));
                    ui.close_menu();
                }
                if ui.button("Compare with another file…").explained(&hints::COMPARE).clicked()
                {
                    *wish = Some(Wish::Compare);
                    ui.close_menu();
                }
                let table = self.bytes.table.as_ref().map(|(name, _)| return name.clone());
                if ui.button("Read texts with a table…").explained(&hints::TEXT_TABLE).clicked()
                {
                    *wish = Some(Wish::TextTable);
                    ui.close_menu();
                }
                if let Some(name) = table
                    && ui.button(format!("Without the table {name}")).explained(&hints::NO_TEXT_TABLE).clicked()
                {
                    self.bytes.table = None;
                    ui.close_menu();
                }
                if ui.button("Take the last written edit back").explained(&hints::TAKE_BACK).clicked()
                {
                    *wish = Some(Wish::TakeBack);
                    ui.close_menu();
                }
                ui.separator();
                for found in found_tools().unwrap_or_default().into_iter().filter(|found| return found.program.is_some() && !found.tool.file.is_empty())
                {
                    if ui.button(format!("Open in {}", found.tool.name)).explained(&hints::OPEN_ELSEWHERE).clicked()
                    {
                        *wish = Some(Wish::InTool(found.tool.id));
                        ui.close_menu();
                    }
                }
            });
            more.response.explained(&hints::MORE);
            ui.add_enabled_ui(has_unwritten && is_of_game, |ui| {
                let why_not = match (is_of_game, has_unwritten)
                {
                    (false, _) => "This file is not in the folder of the game.",
                    (true, false) => "Nothing is changed that could be kept.",
                    (true, true) => "",
                };
                if labeled_button(ui, Icon::Pin, "Keep in the profile", Weight::Plain).explained(hints::KEEP_IN_PROFILE.refused(why_not)).clicked()
                {
                    *wish = Some(Wish::KeepInProfile);
                }
            });
            ui.add_enabled_ui(has_unwritten, |ui| {
                if labeled_button(ui, Icon::Check, "Write", Weight::Main).explained(hints::WRITE.refused(if has_unwritten { "" } else { "Nothing is changed that could be written." })).clicked()
                {
                    *wish = Some(Wish::Write);
                }
            });
        });
    }

    /// The line over the bytes: undo, how it is typed, going to a place, and the search.
    fn bytes_tools(&mut self, ui: &mut egui::Ui)
    {
        let mut problem: Option<AppError> = None;
        let root = self.game_root();
        let bytes = &mut self.bytes;
        ui.horizontal_wrapped(|ui| {
            let (undo, redo) = bytes.open.as_ref().map_or((None, None), |open| {
                let document = &open.file.document;
                return (document.undo_labels().next().map(str::to_string), document.redo_labels().next().map(str::to_string));
            });
            for (icon, hint, step, act) in [
                (Icon::Undo, &hints::UNDO, undo, BytesPanelState::undo as fn(&mut BytesPanelState)),
                (Icon::Redo, &hints::REDO, redo, BytesPanelState::redo),
            ]
            {
                let said = match &step
                {
                    Some(step) => hint.now(format!("The step is: {step}.")),
                    None => hint.refused("There is no such step."),
                };
                let button = ui.add_enabled_ui(step.is_some(), |ui| return labeled_button(ui, icon, hint.name, Weight::Plain).explained(said)).inner;
                if button.clicked()
                {
                    act(bytes);
                }
            }
            ui.checkbox(&mut bytes.is_inserting, "Put in between").explained(&hints::PUT_IN_BETWEEN);
            ui.separator();
            let place = ui.add(text_field(&mut bytes.goto).desired_width(PLACE_WIDTH).hint_text("Go to, in hex")).explained(&hints::GO_TO);
            if place.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter))
            {
                problem = bytes.go_where_asked().err();
            }
            ui.separator();
            let is_asked = search_words(ui, bytes);
            if (is_asked || labeled_button(ui, Icon::Search, "Find", Weight::Plain).explained(&hints::FIND).clicked()) && !bytes.search.is_empty()
            {
                problem = bytes.find().err();
            }
            if let Err(refused) = self::many_list::buttons(ui, bytes, &root)
            {
                problem = Some(refused);
            }
            if bytes.many.is_busy()
            {
                bytes.side = BytesSide::Found;
            }
        });
        if let Some(problem) = problem
        {
            self.record_error(problem);
        }
    }

    /// Something is not written and another file is wanted, or none: ask what becomes of it.
    fn unwritten_question(&mut self, ui: &mut egui::Ui)
    {
        let Some(next) = self.bytes.waits_with.clone() else
        {
            return;
        };
        notice(ui, Icon::Warning, colors(ui).warning, "The changes to this file are not written");
        ui.horizontal(|ui| {
            let mut is_settled = false;
            if labeled_button(ui, Icon::Check, "Write them", Weight::Main).explained(&hints::WRITE_THEM).clicked()
            {
                is_settled = self.write_bytes();
            }
            if labeled_button(ui, Icon::Remove, "Let them go", Weight::Plain).explained(&hints::LET_THEM_GO).clicked()
            {
                is_settled = true;
            }
            if labeled_button(ui, Icon::Close, "Stay here", Weight::Plain).explained(&hints::STAY).clicked()
            {
                self.bytes.waits_with = None;
            }
            if is_settled
            {
                self.go_on_with(next.as_deref());
            }
        });
        ui.add_space(6.0);
    }

    fn go_on_with(&mut self, next: Option<&Path>)
    {
        self.bytes.waits_with = None;
        match next
        {
            Some(path) => {
                let opened = self.bytes.open(path);
                self.tell_bytes(opened.map(|()| return format!("opened {}", path.display())));
            }
            None => self.bytes.close(),
        }
    }

    fn tell_bytes(&mut self, done: Result<String, AppError>)
    {
        match done
        {
            Ok(words) => {
                self.last_error = None;
                self.status = words;
            }
            Err(problem) => self.record_error(problem),
        }
    }

    /// Open a file on this page, from wherever in the window it is asked for.
    pub(crate) fn show_bytes_of(&mut self, path: &Path)
    {
        self.tab = super::super::state::UiTab::Bytes;
        self.open_or_ask(Some(path.to_path_buf()));
    }

    fn open_or_ask(&mut self, next: Option<PathBuf>)
    {
        if self.bytes.has_unwritten()
        {
            self.bytes.waits_with = Some(next);
            return;
        }
        self.go_on_with(next.as_deref());
    }

    fn write_bytes(&mut self) -> bool
    {
        let written = self.bytes.write();
        let is_written = written.is_ok();
        self.tell_bytes(written.map(|told| return told.unwrap_or_else(|| return "nothing to write".to_string())));
        return is_written;
    }

    fn do_with_bytes(&mut self, wish: Wish)
    {
        let asked = |title: &str| return rfd::FileDialog::new().set_title(title);
        match wish
        {
            Wish::Open => {
                let mut dialog = asked("Open a file as bytes");
                let beside = self.bytes.open.as_ref().and_then(|open| return open.file.path().parent().map(Path::to_path_buf));
                dialog = dialog.set_directory(beside.unwrap_or_else(|| return self.game_root()));
                if let Some(path) = dialog.pick_file()
                {
                    self.open_or_ask(Some(path));
                }
            }
            Wish::Close => self.open_or_ask(None),
            Wish::Write => drop(self.write_bytes()),
            Wish::KeepInProfile => {
                let root = self.game_root();
                let kept = self.bytes.keep_in_profile(&root);
                self.tell_bytes(kept.map(|kept| {
                    let told = kept.map(|kept| return format!("{} edits of {} are kept in the profile {}", kept.count, kept.target, kept.profile));
                    return told.unwrap_or_default();
                }));
            }
            Wish::WriteCopy => {
                if let Some(path) = asked("Write to a new file").save_file()
                    && let Some(open) = &self.bytes.open
                {
                    let done = open.file.write_copy(&path);
                    self.tell_bytes(done.map(|()| return format!("written to {}", path.display())));
                }
            }
            Wish::Compare => {
                if let Some(path) = asked("Compare with").pick_file()
                {
                    let done = self.bytes.compare_with(&path);
                    self.tell_bytes(done.map(|()| return format!("compared with {}", path.display())));
                }
            }
            Wish::TextTable => {
                if let Some(path) = asked("Read texts with a table").add_filter("Text tables", &["tbl", "txt"]).pick_file()
                {
                    let done = self.bytes.use_table(&path);
                    self.tell_bytes(done.map(|()| return format!("texts are read with {}", path.display())));
                }
            }
            Wish::FollowSaves(is_wanted) => {
                let done = self.bytes.follow_saves(is_wanted);
                let words = if is_wanted { "the next save of the game is opened by itself" } else { "the saves are not followed any more" };
                self.tell_bytes(done.map(|()| return words.to_string()));
            }
            Wish::BackToWhole => {
                let done = self.bytes.back_to_whole();
                self.tell_bytes(done.map(|()| return "the whole file is open again".to_string()));
            }
            Wish::TakeBack => {
                let done = self.bytes.take_back();
                self.tell_bytes(done.map(|what| return format!("taken back: {what}")));
            }
            Wish::InTool(tool) => {
                let marked = self.bytes.marked();
                let done = self.bytes.open.as_ref().map(|open| {
                    let fields = open.file.save_fields();
                    return open_in_tool(&ToolRequest {
                        tool: Some(&tool),
                        file: Some(open.file.path()),
                        place: Some(marked.start),
                        length: Some(marked.end.saturating_sub(marked.start)).filter(|length| return *length > 1),
                        fields: fields.as_ref(),
                        table: None,
                    });
                });
                if let Some(done) = done
                {
                    self.tell_bytes(done.map(|started| return started.left_to_do.unwrap_or_else(|| return format!("opened in {}", started.name))));
                }
            }
        }
    }
}

/// The colour of one byte: what is changed stands out, and nothing steps back.
fn ink_of(ui: &egui::Ui, byte: u8, is_changed: bool) -> egui::Color32
{
    let colors = colors(ui);
    return match (is_changed, byte)
    {
        (true, _) => theme::ink(ui, colors.warning),
        (false, 0) => colors.faint,
        (false, _) => colors.text,
    };
}
