//! The floating Save Editor window: browse a save's typed fields by block, search them, stage edits, compare with another save, and write.

use eframe::egui;
use super::super::window::ManagerWindow;
use super::super::window::{
    ComparedSave, FieldDifference, RawTreeLine, ReviewFrom, SaveEditorLoaded, SaveEditorRow, SaveEditorTab, SavePlace, WaitingSave,
};
use super::{BTreeMap, FieldKind, PathBuf, resolve, fit_codec_preset, AppError, enumerate};
use crate::prelude::{PluginSave, SaveCodec, unix_now};
use crate::capabilities::raw_view::{RawFieldNode, RawView};
use std::path::Path;
use crate::workspace::save_editing::taking_back::last_edit;
use crate::capabilities::save_layout::{Transfer, UNPROVEN};
use crate::capabilities::save_sheet::SaveSheet;
use crate::capabilities::save_layout::annotated::{AnnotatedField, Confidence, FieldType};

mod window_frame;
mod save_bar;
mod edit_controls;
mod field_rows;
mod compare_tab;
mod item_rows;
mod named_values;
mod newer_save;
mod on_checklist;
mod raw_tab;
mod staging;
mod tab_search;
mod value_check;
mod writing;

pub(super) use self::save_bar::changes;
use self::window_frame::Beside;
pub(crate) use self::tab_search::take_find_key;
pub(super) use self::window_frame::save_editor_draw_window;
pub(super) use self::raw_tab::save_editor_raw_tab;
pub(super) use self::edit_controls::save_editor_controls;
pub(super) use self::edit_controls::save_editor_new_address;
pub(super) use self::edit_controls::save_editor_preset;
pub(super) use self::field_rows::save_editor_rows;
pub(super) use self::item_rows::WantedItem;

/// The room for the name of a set of edits.
pub(super) const SAVE_EDITOR_PRESET_WIDTH: f32 = 360.0;

pub(super) const SAVE_EDITOR_VALUE_WIDTH: f32 = 170.0;

pub(super) const SAVE_EDITOR_ADDRESS_WIDTH: f32 = 300.0;

/// A field that is typed into fits in it.
pub(super) const SAVE_EDITOR_ROW_HEIGHT: f32 = 30.0;

/// The lists fill the window, and never get shorter than this.
pub(super) const SAVE_EDITOR_LIST_HEIGHT: f32 = 200.0;

/// One deferred Save Editor action, handled after the window closure so the
/// editor state is not borrowed by both the widgets and the edit engine.
pub(super) enum SaveEditorAction
{
    Open(PathBuf),
    /// Open the save that was asked for, and drop the staged edits.
    OpenWaiting,
    Apply,
    SaveAs(PathBuf),
    /// Open the file on the Bytes page.
    ShowBytes(PathBuf),
    /// Open the checklist of the same save, at a category and with these words.
    ShowOnChecklist { category: String, words: String },
    /// Make the save what it was before the last edit that was written.
    TakeBack,
    /// Say whether the open save may be changed.
    TurnProtection,
    Undo,
    Redo,
    Discard,
    StageAddress { address: String, value: String },
    /// By its place among the loaded save's presets.
    StagePreset(usize),
    CompareWith(SavePlace, PathBuf),
    /// Stage the other save's values.
    Take(Vec<FieldDifference>),
}

impl ManagerWindow
{
    /// Open the Save Editor on one save and load it immediately. `shown` is the
    /// path that names it.
    pub(crate) fn open_save_editor_for(&mut self, place: &SavePlace, shown: &Path)
    {
        self.save_editor.open = true;
        let editor = &self.save_editor;
        let goes_on = editor.loaded.as_ref().is_some_and(|loaded| return loaded.place == *place);
        if goes_on && !editor.edits.is_empty()
        {
            return;
        }
        self.save_editor_open(place.clone(), shown.to_path_buf());
    }

    /// Open the Save Editor again: on the save that was open, as it is now, or
    /// else on the save the other panels follow. Edits that are not saved are
    /// gone on with, whatever was opened since.
    pub(in crate::views) fn reopen_save_editor(&mut self)
    {
        self.save_editor.open = true;
        if !self.save_editor.edits.is_empty()
        {
            return;
        }
        let before = self.save_editor.loaded.as_ref().map(|loaded| return (loaded.place.clone(), loaded.path.clone()));
        let is_read = before.is_some_and(|(place, shown)| return self.save_editor_load(place, shown));
        if is_read
        {
            return;
        }
        self.save_editor.loaded = None;
        self.save_editor.error = None;
        if let Some(Ok(newest)) = self.save_panel.newest.clone()
        {
            let _ = self.save_editor_load(newest.place, newest.path);
        }
    }

    /// Whether the save at `place` is the one shown now. It is not while it waits
    /// for a word about edits that are not saved, nor when it cannot be read.
    fn is_shown_in_editor(&self, place: &SavePlace) -> bool
    {
        let editor = &self.save_editor;
        return editor.waiting.is_none() && editor.loaded.as_ref().is_some_and(|loaded| return loaded.place == *place);
    }

    /// Open a save, once the user has decided about edits that are not saved.
    fn save_editor_open(&mut self, place: SavePlace, shown: PathBuf)
    {
        if self.save_editor.edits.is_empty()
        {
            let _ = self.save_editor_load(place, shown);
            return;
        }
        self.save_editor.waiting = Some(WaitingSave { place, shown });
    }

    /// The Save Editor window, drawn while it is open.
    pub(crate) fn save_editor_window(&mut self, ctx: &egui::Context)
    {
        if !self.save_editor.open
        {
            return;
        }
        let mut editor = std::mem::take(&mut self.save_editor);
        let mut action: Option<SaveEditorAction> = None;
        let mut open_window = true;
        let is_changing = editor.loaded.as_ref().is_none_or(|loaded| return self.protection.may_change(&loaded.place));
        editor.edits.protect(!is_changing);
        self::save_bar::undo_keys(ctx, &mut editor);
        if let Some(loaded) = &editor.loaded
        {
            self::value_check::review_edits(&mut editor.review, loaded, &editor.edits);
            if editor.tab == SaveEditorTab::Compare
            {
                editor.comparison.follow(ctx, loaded, self.save_source.request(&self.game_root()), read_compared);
            }
        }
        if self::save_bar::is_save_asked(ctx, &editor)
        {
            action = Some(SaveEditorAction::Apply);
        }
        let title = editor.loaded.as_ref().and_then(|loaded| return self.save_titles.of(&loaded.place, loaded.read_unix));
        let saves = self.saves_to_open();
        save_editor_draw_window(ctx, &mut editor, &Beside { title, saves: &saves, titles: &self.save_titles }, &mut open_window, &mut action);
        self::tab_search::forget_find_key(ctx);
        self.save_titles.read_wanted(ctx, &self.game_root());
        self.save_editor = editor;
        if !open_window
        {
            self.close_editor();
        }
        self.save_editor_handle_action(action);
        self.ask_for_held_edits();
    }

    pub(super) fn save_editor_handle_action(&mut self, action: Option<SaveEditorAction>)
    {
        match action
        {
            None => {}
            Some(SaveEditorAction::Open(path)) => self.save_editor_open(SavePlace::File(path.clone()), path),
            Some(SaveEditorAction::OpenWaiting) =>
            {
                if let Some(waiting) = self.save_editor.waiting.take()
                {
                    let _ = self.save_editor_load(waiting.place, waiting.shown);
                }
            }
            Some(SaveEditorAction::Apply) => self.review_staged(ReviewFrom::Editor, None),
            Some(SaveEditorAction::SaveAs(path)) => self.review_staged(ReviewFrom::Editor, Some(path)),
            Some(SaveEditorAction::ShowBytes(path)) =>
            {
                // It would lie over the page.
                self.close_editor();
                self.show_bytes_of(&path);
            }
            Some(SaveEditorAction::ShowOnChecklist { category, words }) => self.show_on_checklist(category, words),
            Some(SaveEditorAction::TurnProtection) =>
            {
                let shown = self.save_editor.loaded.as_ref().map(|loaded| return (loaded.place.clone(), loaded.path.clone()));
                if let Some((place, path)) = shown
                {
                    let name = path.file_name().map(|name| return name.to_string_lossy().into_owned()).unwrap_or_default();
                    self.turn_protection(&place, &name);
                }
            }
            Some(SaveEditorAction::TakeBack) => self.save_editor_take_back(),
            Some(step @ (SaveEditorAction::Undo | SaveEditorAction::Redo | SaveEditorAction::Discard)) =>
            {
                self::save_bar::save_editor_history(&mut self.save_editor, &step);
            }
            Some(SaveEditorAction::StageAddress { address, value }) =>
            {
                self.save_editor_stage_address(&address, &value);
            }
            Some(SaveEditorAction::StagePreset(index)) => self.save_editor_stage_preset(index),
            Some(SaveEditorAction::CompareWith(place, shown)) => self.save_editor.comparison.choose(place, shown),
            Some(SaveEditorAction::Take(wanted)) => self::compare_tab::take_differences(&mut self.save_editor, &wanted),
        }
    }

    /// Read a save into the editor; returns whether it is open now. The one
    /// before it stays when it cannot be read.
    fn save_editor_load(&mut self, place: SavePlace, shown: PathBuf) -> bool
    {
        // The box holds paths of files; a save of a set has none of its own.
        self.save_editor.path_input = match &place
        {
            SavePlace::File(path) => path.display().to_string(),
            SavePlace::InSet(_) => String::new(),
        };
        let opened = format!("opened {}", place.in_short());
        match load_save_editor(place, shown, &self.game_root())
        {
            Ok(loaded) =>
            {
                self.save_editor.comparison.opened(&loaded);
                self.save_editor.last_edit = last_edit(&loaded.place).map(|(_, edit)| return edit).unwrap_or_else(|error| {
                    crate::logging::log_warn!("the edits of {} are not known: {error}", loaded.place.describe());
                    return None;
                });
                if loaded.sheet.groups.is_empty() && self.save_editor.tab == SaveEditorTab::Named
                {
                    self.save_editor.tab = SaveEditorTab::Fields;
                }
                self.save_editor.loaded = Some(loaded);
                self.save_editor.edits.reset();
                self.save_editor.waiting = None;
                self.save_editor.only_changed = false;
                self.save_editor.preset_choice = None;
                self.save_editor.filtered.clear();
                self.save_editor.filter_signature.clear();
                self.save_editor.block_filter = None;
                self.save_editor.raw_search.clear();
                self.save_editor.raw_selected_field = None;
                self.save_editor.raw_selected_byte = None;
                self.save_editor.error = None;
                self.save_editor.message = Some(opened);
                return true;
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
                return false;
            }
        }
    }
}

/// Read a save to compare with, the way the editor opens one.
fn read_compared(place: SavePlace, shown: PathBuf, game_root: &Path) -> Result<ComparedSave, String>
{
    let name = place.describe();
    return load_save_editor(place, shown, game_root)
        .map(ComparedSave::of)
        .map_err(|error| return format!("{name} cannot be compared: {error}"));
}

pub(super) fn load_save_editor(place: SavePlace, path_buf: PathBuf, game_root: &Path) -> Result<SaveEditorLoaded, AppError>
{
    let mut loaded = load_listed_save(place, path_buf, game_root)?;
    loaded.game_root = game_root.to_path_buf();
    self::item_rows::name_fields(&mut loaded);
    return Ok(loaded);
}

/// The save with all its fields, under the names their reader has for them.
fn load_listed_save(place: SavePlace, path_buf: PathBuf, game_root: &Path) -> Result<SaveEditorLoaded, AppError>
{
    let bytes = place.read()?;
    let opened = SaveToOpen { place, path: path_buf.clone(), bytes: bytes.clone() };
    // A save of the open game is read with that game's files. Any other file
    // can still be opened; the default game folder then serves its codec.
    let game = crate::workspace::save_editing::route::load_route(&path_buf, &bytes, Some(game_root))?
        .map(|_| return game_root);
    match crate::workspace::save_editing::route::resolve_save_command_route(&path_buf, &bytes, game)?
    {
        crate::workspace::save_editing::route::SaveCommandRoute::Interpreter(route) =>
        {
            return load_package_save_editor(opened, route);
        }
        crate::workspace::save_editing::route::SaveCommandRoute::PackageReader =>
        {
            let Some(route) = crate::workspace::save_editing::route::load_route(&path_buf, &bytes, game)?
            else
            {
                return Err(crate::workspace::save_editing::route::unread_save_error(&path_buf, bytes.len(), game));
            };
            // OD7: GTA SA keeps its built-in editor; every other package
            // format opens the package-driven view. The built-in reader
            // decides by the save's own structure, not by an adapter name.
            return match load_builtin_save_editor(&opened, game)
            {
                Ok(mut loaded) =>
                {
                    loaded.package_id.clone_from(&route.package.id);
                    if let Err(err) = self::item_rows::describe_rows(&mut loaded, &route, &bytes)
                    {
                        loaded.notes.push(format!("the fields are not described: {err}"));
                    }
                    Ok(loaded)
                }
                Err(error) =>
                {
                    crate::logging::log_debug!(
                        "{} opens in the package view: {error}",
                        path_buf.display()
                    );
                    let mut loaded = load_package_save_editor(opened, route)?;
                    loaded.warning = Some(format!("The editor of this game could not list the save, so it can only be read here: {error}"));
                    Ok(loaded)
                }
            };
        }
    }
}

/// What a package field is, and its unit.
fn package_note(field: &AnnotatedField) -> String
{
    return match (field.description.trim(), field.unit.trim())
    {
        (description, "" | "none") => description.to_string(),
        ("", unit) => unit.to_string(),
        (description, unit) => format!("{description} ({unit})"),
    };
}

/// How sure the package is of what a field means.
fn certainty(confidence: Confidence) -> &'static str
{
    return match confidence
    {
        Confidence::Verified => "verified",
        Confidence::Documented => UNPROVEN,
        Confidence::Inferred => "inferred",
        Confidence::Unknown => "not established",
    };
}

/// All the package says about one field. A built-in reader changes fields too of
/// which the package does not say how sure it is.
fn package_details(field: &AnnotatedField, can_be_edited: bool) -> String
{
    let is_unsure = matches!(field.confidence, Confidence::Inferred | Confidence::Unknown);
    let confidence = format!("{}{}", certainty(field.confidence), if is_unsure && !can_be_edited { ", so it cannot be edited" } else { "" });
    let bounds = field.edit.as_ref().filter(|_| return field.is_editable()).map_or_else(String::new, |edit| {
        let shown = |bound: &serde_json::Number| return field.shown_bound(bound);
        return match (edit.min.as_ref().map(shown), edit.max.as_ref().map(shown))
        {
            (Some(min), Some(max)) => format!("\ntakes {min} to {max}"),
            (Some(min), None) => format!("\ntakes {min} or more"),
            (None, Some(max)) => format!("\ntakes {max} or less"),
            (None, None) => String::new(),
        };
    });
    let closed = field.closed_by.as_ref().map_or_else(String::new, |by| return format!("\nnot to be changed in this save, because of {by}"));
    return format!(
        "{}\n{}\ntype {} at {:#x} to {:#x}\nmeaning {confidence}{bounds}{closed}\nsource: {}",
        field.path,
        package_note(field),
        field.kind.name(),
        field.offset,
        field.offset.saturating_add(field.length),
        field.source
    );
}

/// Whether a field is yes or no, so that a box to tick says it best.
fn is_flag(field: &AnnotatedField) -> bool
{
    return field.kind == FieldType::Bool8 || field.bits.is_some_and(|bits| return bits.count == 1);
}

/// The row one package field shows; `group` is its category's number.
fn package_row(field: &AnnotatedField, group: usize) -> SaveEditorRow
{
    return SaveEditorRow {
        address: field.path.clone(),
        value: field.shown(),
        block: group,
        kind: if is_flag(field) { FieldKind::Bool } else { FieldKind::Text },
        details: package_details(field, field.is_editable()),
        note: package_note(field),
        items: Vec::new(),
        editable: field.is_editable(),
        is_unproven: field.confidence == Confidence::Documented,
        text_input: !is_flag(field),
        is_number: !is_flag(field) && !matches!(field.kind, FieldType::Ascii | FieldType::Utf16le | FieldType::Bytes),
        is_whole: !is_flag(field) && field.kind.is_whole(),
        is_added: false,
        transfer: Transfer::Free,
        is_out_of_bounds: !field.is_within_bounds(),
        is_closed: field.closed_by.is_some(),
        limited: None,
    };
}

fn positions_of(rows: &[SaveEditorRow]) -> BTreeMap<String, usize>
{
    return rows.iter().enumerate().map(|(index, row)| return (row.address.clone(), index)).collect();
}

/// The raw view's field tree as lines, each deeper node after its parent.
fn raw_tree_lines(raw: &RawView) -> Vec<RawTreeLine>
{
    fn add(nodes: Vec<RawFieldNode>, depth: usize, lines: &mut Vec<RawTreeLine>)
    {
        for node in nodes
        {
            lines.push(RawTreeLine { depth, label: node.label, field: node.field_index });
            add(node.children, depth.saturating_add(1), lines);
        }
    }
    let mut lines = Vec::new();
    add(raw.field_tree(), 0, &mut lines);
    return lines;
}

/// A save that was read and is about to be shown.
struct SaveToOpen
{
    place: SavePlace,
    path: PathBuf,
    bytes: Vec<u8>,
}

fn load_package_save_editor(
    opened: SaveToOpen,
    route: crate::workspace::save_editing::route::SaveRoute,
) -> Result<SaveEditorLoaded, AppError>
{
    let SaveToOpen { place, path, bytes } = opened;
    let annotated = route.interpret(&bytes)?;
    let view_bytes = route.decode_bytes(&bytes)?;
    let mut notes = Vec::new();
    let item_fields = self::item_rows::item_fields_or_note(&route, &annotated, &mut notes);
    let mut rows = Vec::new();
    let mut categories: BTreeMap<String, usize> = BTreeMap::new();
    for (field, transfer) in annotated.fields.iter().zip(route.transfers(&annotated)?)
    {
        let next = categories.len();
        let group = *categories.entry(field.category.clone()).or_insert(next);
        let row = package_row(field, group).holding(item_fields.at(&field.path));
        rows.push(SaveEditorRow { transfer, ..row });
    }
    let groups = categories.into_iter().map(|(name, number)| return (number, name)).collect();
    let checksum = annotated.checksum.as_ref().map(|checksum| {
        return format!(
            "{} {:#010x} {}",
            checksum.algorithm,
            checksum.stored,
            if checksum.verified { "right" } else { "does not match" }
        );
    });
    let regions: Vec<String> = annotated
        .regions
        .iter()
        .map(|region| {
            return format!(
                "{} {:#x}..{:#x} — {}",
                region.path, region.from, region.to, region.description
            );
        })
        .collect();
    let package_name = annotated
        .package
        .as_ref()
        .map(|package| return format!("{} {}", package.id, package.version))
        .unwrap_or_else(|| return "unknown package".to_string());
    let summary = format!(
        "{} of {} fields can be changed; checksum {}; {} read by the package {package_name}",
        rows.iter().filter(|row| return row.editable).count(),
        rows.len(),
        checksum.as_deref().unwrap_or(if route.is_decoded() { "checked by the package" } else { "none" }),
        annotated.format
    );
    let presets = route.presets_for(&annotated).unwrap_or_else(|error| {
        notes.push(format!("the package's presets cannot be used: {error}"));
        return Vec::new();
    });
    let reader = format!("{} ({})", route.package.id, route.save_format_id());
    let package_id = route.package.id.clone();
    let raw = RawView::build(view_bytes, annotated.clone());
    let raw_tree = raw_tree_lines(&raw);
    return Ok(SaveEditorLoaded {
        game_root: PathBuf::new(),
        place,
        path,
        save: None,
        reader,
        presets,
        package: Some(super::super::window::SaveEditorPackage {
            #[cfg(test)]
            route,
            annotated,
            original: bytes,
        }),
        package_id,
        sheet: SaveSheet::default(),
        checklist: item_fields.into_checklist(),
        read_unix: unix_now(),
        positions: positions_of(&rows),
        rows,
        groups,
        raw,
        raw_tree,
        summary,
        warning: None,
        notes,
        regions,
    });
}

fn load_builtin_save_editor(opened: &SaveToOpen, game: Option<&Path>) -> Result<SaveEditorLoaded, AppError>
{
    let save = PluginSave::parse(SaveCodec::for_save(&opened.path, game)?, opened.bytes.clone())?;
    let mut rows = Vec::new();
    for entry in enumerate(&save)?
    {
        let Ok(field) = resolve(&save, &entry.address) else {
            continue;
        };
        rows.push(SaveEditorRow::plain(entry.address, entry.value, field.block, field.kind));
    }
    // After the listing, which the reader remembers: a preset asks for many fields.
    let mut notes = save.notes.clone();
    let presets = self::staging::builtin_presets(&save, &mut notes)?;
    let read_named = |address: &str| -> String {
        return resolve(&save, address)
            .ok()
            .and_then(|field| field.read(&save.bytes))
            .unwrap_or_default();
    };
    let version = read_named("header.version");
    let save_name = read_named("header.name");
    let summary = format!(
        "{} fields in {} blocks; checksum {}; “{save_name}”, version {version}",
        rows.len(),
        save.blocks.len(),
        if save.checksum_ok() { "right" } else { "does not match" }
    );
    let groups = save
        .blocks
        .iter()
        .map(|block| return (block.number, format!("{:2} {}", block.number, block.name)))
        .collect();
    let raw = crate::capabilities::raw_view::raw_view_for_save(&opened.path, &save.bytes)?;
    let raw_tree = raw_tree_lines(&raw);
    return Ok(SaveEditorLoaded {
        game_root: PathBuf::new(),
        place: opened.place.clone(),
        path: opened.path.clone(),
        save: Some(save),
        reader: "the built-in editor".to_string(),
        presets,
        package: None,
        package_id: String::new(),
        sheet: SaveSheet::default(),
        checklist: Vec::new(),
        read_unix: unix_now(),
        positions: positions_of(&rows),
        rows,
        groups,
        raw,
        raw_tree,
        summary,
        warning: None,
        notes,
        regions: Vec::new(),
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::save_write::OpenedSave;

    pub(super) fn fixture_root(name: &str) -> PathBuf
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| return duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-save-editor-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create save editor fixture");
        return root;
    }

    /// The editor with a small San Andreas save open.
    pub(super) fn editor_on_sample(root: &Path) -> (ManagerWindow, PathBuf)
    {
        let path = root.join("GTASAsf1.b");
        std::fs::write(&path, sa_mod_manager_gta_sa_save::sample_save_for_editing()).expect("write GTA SA sample save");
        let mut ui = ManagerWindow::new(root.to_path_buf(), crate::preferences::UiPreferences::default());
        ui.open_save_editor_for(&SavePlace::File(path.clone()), &path);
        assert!(ui.save_editor.loaded.is_some(), "{:?}", ui.save_editor.error);
        // The user has said that the saves of these tests may be changed.
        for name in ["GTASAsf1.b", "GTASAsf2.b", "GTASAsf3.b"]
        {
            ui.protection.allow(SavePlace::File(root.join(name)), true);
        }
        return (ui, path);
    }

    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    pub(super) fn gta_iv_package_fixture() -> Vec<u8>
    {
        let mut bytes = vec![0u8; 0x110];
        bytes[0..4].copy_from_slice(&57u32.to_le_bytes());
        bytes[0x0c..0x10].copy_from_slice(b"SAVE");
        let mut checksum_offset = None;
        for index in 0..32
        {
            bytes.extend_from_slice(b"BLOCK");
            let block_size = if index == 13 { 0x173Cu32 } else { 0x1009u32 };
            bytes.extend_from_slice(&block_size.to_le_bytes());
            let payload_start = bytes.len();
            if index == 31
            {
                checksum_offset = Some(payload_start);
            }
            let payload_len = if index == 13 { 0x1800 } else { 0x1000 };
            bytes.resize(payload_start + payload_len, 0);
        }
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(b"END\0");
        let length = u32::try_from(bytes.len()).expect("the length fits");
        bytes[0x04..0x08].copy_from_slice(&length.to_le_bytes());
        if let Some(offset) = checksum_offset
        {
            let sum = bytes[..offset]
                .iter()
                .fold(0u32, |sum, byte| return sum.wrapping_add(u32::from(*byte)));
            bytes[offset..offset + 4].copy_from_slice(&sum.to_le_bytes());
        }
        return bytes;
    }

    #[test]
    fn save_editor_opens_non_routed_package_saves_in_the_package_view()
    {
        let root = fixture_root("gta-iv");
        let path = root.join("SGTA400");
        std::fs::write(&path, gta_iv_package_fixture())
            .expect("write GTA IV package save");
        let loaded = load_save_editor(SavePlace::File(path.clone()), path.clone(), Path::new(""))
            .expect("GTA IV package save editor loads");
        assert!(loaded.save.is_none(), "GTA IV must not use the GTA SA reader");
        let package = loaded.package.as_ref().expect("GTA IV package view");
        assert_eq!(package.route.package.id, "gta-iv");
        assert_eq!(package.annotated.format, "pc-save");
        assert!(package.annotated.checksum.is_some(), "package checksum state is shown");
        assert!(!loaded.regions.is_empty(), "package regions are shown");
        assert!(loaded.summary.contains("package gta-iv"));
        assert!(!loaded.rows.is_empty());
        assert!(
            loaded
                .rows
                .iter()
                .any(|row| return row.details.contains("source: ")),
            "package rows say where a field is and who established it"
        );
        let version = loaded
            .rows
            .iter()
            .find(|row| row.address == "header.version")
            .expect("header.version row");
        assert!(
            !version.editable,
            "a field without edit bounds is read-only in the package editor"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn annotated_field(
        confidence: crate::capabilities::save_layout::annotated::Confidence,
        bounded: bool,
    ) -> crate::capabilities::save_layout::annotated::AnnotatedField
    {
        return crate::capabilities::save_layout::annotated::AnnotatedField {
            path: "test.field".to_string(),
            offset: 0,
            length: 4,
            kind: crate::capabilities::save_layout::annotated::FieldType::U32,
            raw_bytes: vec![0; 4],
            value: serde_json::json!(0),
            scale: None,
            unit: String::new(),
            category: String::new(),
            description: String::new(),
            confidence,
            source: String::new(),
            edit: bounded.then(|| return crate::capabilities::save_layout::annotated::EditBounds {
                min: None,
                max: None,
                one_of: Vec::new(),
            }),
            closed_by: None,
            in_file_name: false,
            bits: None,
        };
    }

    #[test]
    fn save_editor_package_rows_say_what_a_field_takes_and_tick_what_is_yes_or_no()
    {
        use crate::capabilities::save_layout::annotated::{BitRange, Confidence};
        let mut field = annotated_field(Confidence::Verified, true);
        field.edit = Some(crate::capabilities::save_layout::annotated::EditBounds {
            min: Some(0.into()),
            max: Some(500.into()),
            one_of: Vec::new(),
        });
        field.scale = Some(0.5);
        let row = package_row(&field, 0);
        assert!(row.details.contains("takes 0.0 to 250.0"), "{}", row.details);
        assert!(row.text_input);

        field.confidence = Confidence::Inferred;
        assert!(!package_row(&field, 0).details.contains("takes"), "a field that cannot be edited takes nothing");

        field.kind = FieldType::Bits;
        field.bits = Some(BitRange { from: 3, count: 1 });
        let flag = package_row(&field, 0);
        assert!(flag.kind == FieldKind::Bool && !flag.text_input);
        field.bits = Some(BitRange { from: 3, count: 2 });
        assert!(package_row(&field, 0).text_input, "two bits are a number");
    }

    #[test]
    fn save_editor_package_fields_require_bounds_and_known_confidence_to_edit()
    {
        use crate::capabilities::save_layout::annotated::Confidence;
        let row = |confidence, bounded| return package_row(&annotated_field(confidence, bounded), 0);
        assert!(!row(Confidence::Verified, false).editable);
        assert!(row(Confidence::Verified, true).editable && !row(Confidence::Verified, true).is_unproven);
        assert!(row(Confidence::Documented, true).editable && row(Confidence::Documented, true).is_unproven);
        assert!(!row(Confidence::Inferred, true).editable);
        assert!(!row(Confidence::Unknown, true).editable);
    }

    #[test]
    fn save_editor_package_route_uses_the_shared_patch_path_for_edits()
    {
        let root = fixture_root("gta-iv-edit");
        let path = root.join("SGTA400");
        std::fs::write(&path, gta_iv_package_fixture())
            .expect("write GTA IV package save");
        let loaded = load_save_editor(SavePlace::File(path.clone()), path.clone(), Path::new(""))
            .expect("GTA IV package save loads");
        let package = loaded.package.as_ref().expect("package view");
        let money_row = loaded
            .rows
            .iter()
            .find(|row| row.address == "player.money")
            .expect("GTA IV player.money row");
        assert!(money_row.editable, "documented bounded field is editable");
        assert!(money_row.text_input);
        assert!(money_row.details.contains("0x"));

        let output = root.join("derived-save");
        let edits = vec![("player.money".to_string(), "123456".to_string())];
        let request = crate::workspace::save_editing::edit::LayoutPatchRequest {
            opened: OpenedSave::file(&path, &package.original),
            route: &package.route,
            edits: &edits,
            marks: &[],
            options: crate::workspace::save_editing::edit::LayoutPatchOptions {
                output: Some(output.clone()),
                ..Default::default()
            },
        };
        let report = crate::workspace::save_editing::edit::edit_layout_save(&request)
            .expect("package edit applies through layout_edit_save");
        assert!(report.checksum_ok);
        assert_eq!(PathBuf::from(&report.output), output);
        let edited = std::fs::read(&output).expect("read derived save");
        let annotated = package.route.interpret(&edited).expect("edited save interprets");
        let money = annotated
            .fields
            .iter()
            .find(|field| field.path == "player.money")
            .expect("player.money field");
        assert_eq!(money.value, serde_json::json!(123_456));

        let original = std::fs::read(&path).expect("read original save");
        let in_place = vec![("player.money".to_string(), "654321".to_string())];
        let in_place_request = crate::workspace::save_editing::edit::LayoutPatchRequest {
            opened: OpenedSave::file(&path, &package.original),
            route: &package.route,
            edits: &in_place,
            marks: &[],
            options: crate::workspace::save_editing::edit::LayoutPatchOptions {
                backup_dir: Some(root.join("backups")),
                ..Default::default()
            },
        };
        let in_place_report = crate::workspace::save_editing::edit::edit_layout_save(&in_place_request)
            .expect("in-place package edit succeeds");
        assert!(in_place_report.checksum_ok);
        let backup = in_place_report.backup.clone().expect("verified backup written");
        assert_eq!(
            std::fs::read(&backup).expect("read backup"),
            original,
            "backup is byte-identical to the original"
        );
        assert_eq!(PathBuf::from(&in_place_report.output), path);
        let updated = std::fs::read(&path).expect("read updated original");
        let updated_layout = package.route.interpret(&updated).expect("updated save interprets");
        let updated_money = updated_layout
            .fields
            .iter()
            .find(|field| field.path == "player.money")
            .expect("updated player.money field");
        assert_eq!(updated_money.value, serde_json::json!(654_321));
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn save_editor_opens_gta_v_package_saves_through_the_decode_codec()
    {
        let root = fixture_root("gta-v");
        let path = root.join("SGTA50000");
        let mut header = vec![0u8; sa_mod_manager_gta_v_codec::HEADER_SIZE];
        header[0..4].copy_from_slice(&1u32.to_be_bytes());
        let title = "Autosave) Franklin and Lamar (1.6%) - 03/12/26 23:37:34";
        for (index, unit) in title.encode_utf16().enumerate()
        {
            let start = 4 + index * 2;
            if start + 2 <= sa_mod_manager_gta_v_codec::TITLE_END
            {
                header[start..start + 2].copy_from_slice(&unit.to_le_bytes());
            }
        }
        let checksum =
            sa_mod_manager_gta_v_codec::title_checksum(&header).expect("GTA V title checksum");
        header[0x104..0x108].copy_from_slice(&checksum.to_be_bytes());
        let mut bytes = header;
        bytes.extend_from_slice(b"PSIN0123456789ab");
        std::fs::write(&path, bytes).expect("write GTA V plaintext save");
        let loaded = load_save_editor(SavePlace::File(path.clone()), path.clone(), Path::new(""))
            .expect("GTA V package save editor loads through its decode codec");
        assert!(loaded.save.is_none(), "GTA V must use the package view");
        let package = loaded.package.as_ref().expect("GTA V package view");
        assert_eq!(package.route.package.id, "gta-v");
        assert_eq!(package.annotated.format, "pc-save");
        let title_row = loaded
            .rows
            .iter()
            .find(|row| row.address == "header.title")
            .expect("GTA V header.title row");
        assert!(title_row.value.contains("Franklin and Lamar"));
        assert!(loaded.raw.annotated.fields.iter().any(|field| return field.path == "header.title"));
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn save_editor_opens_saints_row_3_package_saves_in_the_package_view()
    {
        let root = fixture_root("sr3");
        let path = root.join("sr3save_00.sr3s_pc");
        std::fs::write(&path, vec![0u8; 108_776]).expect("write SR3 sample save");
        let loaded = load_save_editor(SavePlace::File(path.clone()), path.clone(), Path::new(""))
            .expect("SR3 package save editor loads");
        assert!(loaded.save.is_none(), "SR3 must use the package view");
        let package = loaded.package.as_ref().expect("SR3 package view");
        assert_eq!(package.route.package.id, "saints-row-3-saves");
        assert_eq!(package.annotated.format, "sr3s-pc");
        assert!(!loaded.rows.is_empty());
        assert!(
            loaded
                .rows
                .iter()
                .any(|row| return row.address == "header.checksum" && !row.editable),
            "SR3 checksum field is visible and read-only"
        );
        assert!(
            package.annotated.checksum.is_some(),
            "the package view records the SR3 checksum state"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn save_editor_opens_saints_row_2_routed_saves_in_the_package_view()
    {
        let root = fixture_root("sr2");
        let path = root.join("sample.bbsave");
        let fixture = crate::test_support::repository_root()
            .join("packages")
            .join("saints-row-2")
            .join("fixtures")
            .join("sample.bbsave");
        std::fs::copy(&fixture, &path).expect("copy SR2 fixture");
        let loaded = load_save_editor(SavePlace::File(path.clone()), path.clone(), Path::new(""))
            .expect("SR2 routed save editor loads");
        assert!(loaded.save.is_none(), "SR2 must use the package view");
        let package = loaded.package.as_ref().expect("SR2 package view");
        assert_eq!(package.route.package.id, "saints-row-2");
        assert_eq!(package.annotated.format, "bbsave");
        assert!(
            package
                .annotated
                .checksum
                .as_ref()
                .is_some_and(|checksum| return checksum.verified),
            "SR2 fixture CRC verifies"
        );
        assert!(
            loaded
                .rows
                .iter()
                .any(|row| return row.address == "player.cash" && row.editable),
            "SR2 cash is editable in the package view"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn save_editor_keeps_the_builtin_editor_for_gta_sa()
    {
        let root = fixture_root("gta-sa");
        let path = root.join("GTASAsf1.b");
        std::fs::write(&path, sa_mod_manager_gta_sa_save::sample_save_for_editing())
            .expect("write GTA SA sample save");
        let loaded = load_save_editor(SavePlace::File(path.clone()), path.clone(), Path::new(""))
            .expect("GTA SA built-in save editor loads");
        assert!(loaded.save.is_some(), "GTA SA keeps the built-in editor");
        assert!(loaded.package.is_none());
        let whole = crate::capabilities::save_sheet::sheet_of_package(&loaded.package_id).expect("the names").expect("a file with names");
        let named = |sheet: &SaveSheet| return sheet.field_names().map(|(address, _)| return address.to_string()).collect::<Vec<_>>();
        // The sample holds no script numbers as far up as the game's own saves do, none of the
        // car generators that the script makes, and no car in a garage that could have a color
        // or be proof against anything.
        let mut in_the_sample = named(&whole);
        let is_missing = |address: &str| return address.starts_with("script.") || address.starts_with("car_generator.") || address.ends_with("_color") || address.ends_with(".proof");
        in_the_sample.retain(|address| return !is_missing(address));
        assert_eq!(named(&loaded.sheet), in_the_sample, "a save has every other named field");
        let shown = |address: &str| return loaded.along(address).iter().map(|row| return row.address.clone()).collect::<Vec<_>>();
        assert_eq!(shown("player_info.money"), ["player_info.money_on_screen"]);
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn the_editor_opens_on_a_value_by_what_it_is_called()
    {
        let root = fixture_root("gta-sa-on-a-value");
        let path = root.join("GTASAsf1.b");
        std::fs::write(&path, sa_mod_manager_gta_sa_save::sample_save_for_editing()).expect("write GTA SA sample save");
        let mut ui = ManagerWindow::new(root.clone(), crate::preferences::UiPreferences::default());
        ui.save_editor.tab = SaveEditorTab::Raw;
        ui.open_save_editor_on(&SavePlace::File(path.clone()), &path, "player_info.money");
        assert!(ui.save_editor.open && ui.save_editor.tab == SaveEditorTab::Named, "{:?}", ui.save_editor.error);
        assert_eq!(ui.save_editor.named_search, "Money");
        ui.open_save_editor_on(&SavePlace::File(path.clone()), &path, "no.such.field");
        assert_eq!(ui.save_editor.named_search, "", "the whole page rather than nothing");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn what_is_looked_for_in_a_save_that_cannot_be_read_is_not_shown_in_another()
    {
        let root = fixture_root("gta-sa-unreadable-other");
        let (mut ui, first) = editor_on_sample(&root);
        ui.save_editor.tab = SaveEditorTab::Raw;
        let broken = root.join("GTASAsf2.b");
        std::fs::write(&broken, b"not a save").expect("write a broken save");
        ui.open_save_editor_on(&SavePlace::File(broken.clone()), &broken, "player_info.money");
        assert!(ui.save_editor.error.is_some(), "it says that the save cannot be read");
        assert!(ui.save_editor.tab == SaveEditorTab::Raw && ui.save_editor.named_search.is_empty());
        let shown = ui.save_editor.loaded.as_ref().map(|loaded| return loaded.place.clone());
        assert_eq!(shown, Some(SavePlace::File(first)), "the save before stays open");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn the_editor_opened_again_shows_the_save_as_it_is_now()
    {
        let root = fixture_root("gta-sa-opened-again");
        let (mut ui, path) = editor_on_sample(&root);
        let money = |ui: &ManagerWindow| return ui.save_editor.loaded.as_ref().and_then(|loaded| return super::named_values::held(loaded, "player_info.money").map(str::to_string));
        ui.save_editor_stage_address("player_info.money", "7");
        ui.save_editor.open = false;
        ui.reopen_save_editor();
        assert!(ui.save_editor.open && !ui.save_editor.edits.is_empty(), "edits that are not saved are still there");
        ui.save_editor_apply(None);
        assert_eq!(money(&ui).as_deref(), Some("7"));
        std::fs::write(&path, sa_mod_manager_gta_sa_save::sample_save_for_editing()).expect("the game saves");
        ui.reopen_save_editor();
        assert_ne!(money(&ui).as_deref(), Some("7"), "it is read again");
        std::fs::remove_file(&path).expect("the save is deleted");
        ui.reopen_save_editor();
        assert!(ui.save_editor.loaded.is_none(), "a save that is gone is not shown");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn save_editor_does_not_apply_edits_to_a_save_written_after_it_was_opened()
    {
        let root = fixture_root("gta-sa-written-meanwhile");
        let path = root.join("GTASAsf1.b");
        std::fs::write(&path, sa_mod_manager_gta_sa_save::sample_save_for_editing())
            .expect("write GTA SA sample save");
        let mut ui = ManagerWindow::new(root.clone(), crate::preferences::UiPreferences::default());
        ui.open_save_editor_for(&SavePlace::File(path.clone()), &path);
        assert!(ui.save_editor.loaded.is_some(), "{:?}", ui.save_editor.error);
        ui.save_editor_stage_address("player_info.money", "7");
        assert_eq!(ui.save_editor.edits.len(), 2, "the money on the screen goes along");
        std::fs::write(&path, b"the game saved").expect("the game saves");

        ui.save_editor_apply(None);

        let error = ui.save_editor.error.clone().unwrap_or_default();
        assert!(error.contains("changed after it was opened"), "{error}");
        assert_eq!(std::fs::read(&path).expect("read"), b"the game saved");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
