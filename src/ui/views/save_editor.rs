//! The floating Save Editor window: browse a save's typed fields by block, search them, stage edits and apply them to a derived copy.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::super::san_andreas_mod_ui::{SaveEditorLoaded, SaveEditorRow};
use super::{preset_list, BTreeMap, FieldKind, PathBuf, edit_save, resolve, preset_edits, AppError, read_save, enumerate};

mod window_frame;
mod edit_controls;
mod field_rows;
mod raw_tab;

pub(super) use self::window_frame::save_editor_draw_window;
pub(super) use self::raw_tab::save_editor_raw_tab;
pub(super) use self::edit_controls::save_editor_controls;
pub(super) use self::edit_controls::save_editor_staged;
pub(super) use self::edit_controls::save_editor_new_address;
pub(super) use self::edit_controls::save_editor_preset;
pub(super) use self::edit_controls::save_editor_stage_value;
pub(super) use self::field_rows::save_editor_rows;

/// The floating Save Editor window: browse typed save fields by block, search,
/// stage edits with validation, preview the staged diff, and write either in
/// place (with the verified backup) or to a derived file.
pub(super) const SAVE_EDITOR_WIDTH: f32 = 900.0;

pub(super) const SAVE_EDITOR_HEIGHT: f32 = 640.0;

pub(super) const SAVE_EDITOR_PATH_WIDTH: f32 = 420.0;

pub(super) const SAVE_EDITOR_VALUE_WIDTH: f32 = 140.0;

pub(super) const SAVE_EDITOR_ADDRESS_WIDTH: f32 = 240.0;

pub(super) const SAVE_EDITOR_ROW_HEIGHT: f32 = 22.0;

pub(super) const SAVE_EDITOR_LIST_HEIGHT: f32 = 360.0;

pub(super) const SAVE_EDITOR_ERROR_RED: u8 = 200;

pub(super) const SAVE_EDITOR_OK_GREEN: u8 = 150;

pub(super) const SAVE_EDITOR_CHANNEL_MIN: u8 = 64;

/// One deferred Save Editor action, handled after the window closure so the
/// editor state is not borrowed by both the widgets and the edit engine.
pub(super) enum SaveEditorAction
{
    Open(String),
    Apply,
    SaveAs(String),
    StageAddress { address: String, value: String },
    StagePreset(String),
}

impl SanAndreasModUi
{
    /// Open the Save Editor on one save path and load it immediately.
    pub(in crate::ui) fn open_save_editor_for(&mut self, path: &str)
    {
        self.save_editor.open = true;
        self.save_editor.path_input = path.to_string();
        self.save_editor_load_path();
    }

    /// The Save Editor window, drawn while it is open.
    pub(in crate::ui) fn save_editor_window(&mut self, ctx: &egui::Context)
    {
        if !self.save_editor.open
        {
            return;
        }
        let mut editor = std::mem::take(&mut self.save_editor);
        let mut action: Option<SaveEditorAction> = None;
        let mut open_window = true;
        save_editor_draw_window(ctx, &mut editor, &mut open_window, &mut action);
        editor.open = open_window;
        self.save_editor = editor;
        self.save_editor_handle_action(action);
    }

    pub(super) fn save_editor_handle_action(&mut self, action: Option<SaveEditorAction>)
    {
        match action
        {
            None => {}
            Some(SaveEditorAction::Open(path)) =>
            {
                self.save_editor.path_input = path;
                self.save_editor_load_path();
            }
            Some(SaveEditorAction::Apply) => self.save_editor_apply(None),
            Some(SaveEditorAction::SaveAs(path)) =>
            {
                let trimmed = path.trim();
                if trimmed.is_empty()
                {
                    self.save_editor.error = Some("Save As needs an output path".to_string());
                }
                else
                {
                    let destination = PathBuf::from(trimmed);
                    self.save_editor_apply(Some(&destination));
                }
            }
            Some(SaveEditorAction::StageAddress { address, value }) =>
            {
                self.save_editor_stage_address(&address, &value);
            }
            Some(SaveEditorAction::StagePreset(name)) => self.save_editor_stage_preset(&name),
        }
    }

    pub(super) fn save_editor_load_path(&mut self)
    {
        let path = self.save_editor.path_input.trim().to_string();
        match load_save_editor(&path)
        {
            Ok(loaded) =>
            {
                self.save_editor.loaded = Some(loaded);
                self.save_editor.edits.clear();
                self.save_editor.filtered.clear();
                self.save_editor.filter_signature.clear();
                self.save_editor.block_filter = None;
                self.save_editor.raw_search.clear();
                self.save_editor.raw_selected_field = None;
                self.save_editor.raw_selected_byte = None;
                self.save_editor.error = None;
                self.save_editor.message = Some(format!("opened {path}"));
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    pub(super) fn save_editor_apply(&mut self, output: Option<&PathBuf>)
    {
        let Some(loaded) = self.save_editor.loaded.as_ref() else {
            self.save_editor.error = Some("no save is loaded".to_string());
            return;
        };
        if self.save_editor.edits.is_empty()
        {
            self.save_editor.error = Some("no edits are staged".to_string());
            return;
        }
        let source = loaded.path.clone();
        let edits: Vec<(String, String)> = self
            .save_editor
            .edits
            .iter()
            .map(|(address, value)| (address.clone(), value.clone()))
            .collect();
        let result = match output
        {
            Some(destination) => edit_save(&source, Some(destination.as_path()), None, &edits),
            None => edit_save(&source, None, None, &edits),
        };
        match result
        {
            Ok(report) =>
            {
                let summary = format!(
                    "wrote {} change(s) to {}; backup {}; checksum {}",
                    report.changes.len(),
                    report.output,
                    report.backup.as_deref().unwrap_or("(none)"),
                    if report.checksum_ok { "ok" } else { "mismatch" }
                );
                let destination = if output.is_some()
                {
                    PathBuf::from(&report.output)
                }
                else
                {
                    source
                };
                self.save_editor.path_input = destination.display().to_string();
                self.save_editor_load_path();
                self.save_editor.message = Some(summary);
                self.save_editor.raw_selected_field = None;
                self.save_editor.raw_selected_byte = None;
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    pub(super) fn save_editor_stage_address(&mut self, address: &str, value: &str)
    {
        let address = address.trim();
        if address.is_empty()
        {
            self.save_editor.error = Some("enter an address to stage".to_string());
            return;
        }
        let Some(loaded) = self.save_editor.loaded.as_ref() else {
            self.save_editor.error = Some("no save is loaded".to_string());
            return;
        };
        match resolve(&loaded.save, address)
        {
            Ok(field) =>
            {
                let current = field.read(&loaded.save.bytes).unwrap_or_default();
                if value == current
                {
                    self.save_editor.edits.remove(address);
                    self.save_editor.message = Some(format!("{address} already holds that value"));
                }
                else
                {
                    self.save_editor
                        .edits
                        .insert(address.to_string(), value.to_string());
                    self.save_editor.message = Some(format!("staged {address} = {value}"));
                }
                self.save_editor.error = None;
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    pub(super) fn save_editor_stage_preset(&mut self, name: &str)
    {
        let Some(loaded) = self.save_editor.loaded.as_ref() else {
            self.save_editor.error = Some("no save is loaded".to_string());
            return;
        };
        match preset_edits(&loaded.save, name)
        {
            Ok(preset) =>
            {
                let mut staged = 0usize;
                for (address, value) in preset
                {
                    let current = loaded.originals.get(&address).cloned().unwrap_or_default();
                    if value == current
                    {
                        self.save_editor.edits.remove(&address);
                    }
                    else
                    {
                        self.save_editor.edits.insert(address, value);
                        staged = staged.saturating_add(1);
                    }
                }
                self.save_editor.message =
                    Some(format!("staged preset {name} ({staged} write(s))"));
                self.save_editor.error = None;
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }
}

pub(super) fn load_save_editor(path: &str) -> Result<SaveEditorLoaded, AppError>
{
    let path_buf = PathBuf::from(path);
    let save = read_save(&path_buf)?;
    let mut rows = Vec::new();
    let mut originals = BTreeMap::new();
    for entry in enumerate(&save)
    {
        let Ok(field) = resolve(&save, &entry.address) else {
            continue;
        };
        originals.insert(entry.address.clone(), entry.value.clone());
        rows.push(SaveEditorRow {
            address: entry.address,
            value: entry.value,
            block: field.block,
            kind: field.kind,
        });
    }
    let read_named = |address: &str| -> String {
        return resolve(&save, address)
            .ok()
            .and_then(|field| field.read(&save.bytes))
            .unwrap_or_default();
    };
    let version = read_named("header.version");
    let save_name = read_named("header.name");
    let summary = format!(
        "{} block(s); checksum {}; version {version}; name `{save_name}`",
        save.blocks.len(),
        if save.checksum_ok() { "ok" } else { "mismatch" }
    );
    let notes = save.notes.clone();
    let raw = crate::capabilities::raw_view::raw_view_for_save(&path_buf, &save.bytes)?;
    return Ok(SaveEditorLoaded {
        path: path_buf,
        save,
        rows,
        raw,
        originals,
        summary,
        notes,
    });
}
