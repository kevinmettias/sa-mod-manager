/// The floating Save Editor window: browse typed save fields by block, search,
/// stage edits with validation, preview the staged diff, and write either in
/// place (with the verified backup) or to a derived file.
const SAVE_EDITOR_WIDTH: f32 = 900.0;
const SAVE_EDITOR_HEIGHT: f32 = 640.0;
const SAVE_EDITOR_PATH_WIDTH: f32 = 420.0;
const SAVE_EDITOR_VALUE_WIDTH: f32 = 140.0;
const SAVE_EDITOR_ADDRESS_WIDTH: f32 = 240.0;
const SAVE_EDITOR_ROW_HEIGHT: f32 = 22.0;
const SAVE_EDITOR_LIST_HEIGHT: f32 = 360.0;
const SAVE_EDITOR_ERROR_RED: u8 = 200;
const SAVE_EDITOR_OK_GREEN: u8 = 150;
const SAVE_EDITOR_CHANNEL_MIN: u8 = 64;

use super::san_andreas_mod_ui::{SaveEditorLoaded, SaveEditorRow, SaveEditorState};

/// One deferred Save Editor action, handled after the window closure so the
/// editor state is not borrowed by both the widgets and the edit engine.
enum SaveEditorAction
{
    Open(String),
    Apply,
    SaveAs(String),
    StageAddress(String, String),
    StagePreset(String),
}

impl SanAndreasModUi
{
    /// Open the Save Editor on one save path and load it immediately.
    pub(super) fn open_save_editor_for(&mut self, path: &str)
    {
        self.save_editor.open = true;
        self.save_editor.path_input = path.to_string();
        self.save_editor_load_path();
    }

    /// The Save Editor window, drawn while it is open.
    pub(super) fn save_editor_window(&mut self, ctx: &egui::Context)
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

    fn save_editor_handle_action(&mut self, action: Option<SaveEditorAction>)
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
                    self.save_editor_apply(Some(PathBuf::from(trimmed)));
                }
            }
            Some(SaveEditorAction::StageAddress(address, value)) =>
            {
                self.save_editor_stage_address(&address, &value);
            }
            Some(SaveEditorAction::StagePreset(name)) => self.save_editor_stage_preset(&name),
        }
    }

    fn save_editor_load_path(&mut self)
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

    fn save_editor_apply(&mut self, output: Option<PathBuf>)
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
        let result = match output.as_ref()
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
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    fn save_editor_stage_address(&mut self, address: &str, value: &str)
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

    fn save_editor_stage_preset(&mut self, name: &str)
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

fn load_save_editor(path: &str) -> Result<SaveEditorLoaded, AppError>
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
    return Ok(SaveEditorLoaded {
        path: path_buf,
        save,
        rows,
        originals,
        summary,
        notes,
    });
}

fn save_editor_draw_window(
    ctx: &egui::Context,
    editor: &mut SaveEditorState,
    open_window: &mut bool,
    action: &mut Option<SaveEditorAction>,
)
{
    egui::Window::new("Save Editor")
        .id(egui::Id::new("save_editor_window"))
        .open(open_window)
        .resizable(true)
        .default_size([SAVE_EDITOR_WIDTH, SAVE_EDITOR_HEIGHT])
        .show(ctx, |ui| {
            save_editor_top_bar(ui, editor, action);
            if action.is_some()
            {
                return;
            }
            save_editor_status(ui, editor);
            if editor.loaded.is_none()
            {
                ui.label("Open a save file to inspect and edit its blocks and fields.");
                return;
            }
            save_editor_controls(ui, editor, action);
            save_editor_staged(ui, editor);
            save_editor_new_address(ui, editor, action);
            save_editor_preset(ui, editor, action);
            save_editor_rows(ui, editor);
        });
}

fn save_editor_top_bar(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    ui.horizontal(|ui| {
        ui.label("Save file");
        ui.add_sized(
            [SAVE_EDITOR_PATH_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.path_input).hint_text("GTASAsf1.b"),
        );
        if ui.button("Open").clicked()
        {
            *action = Some(SaveEditorAction::Open(editor.path_input.trim().to_string()));
        }
    });
    if let Some(loaded) = editor.loaded.as_ref()
    {
        ui.monospace(&loaded.summary);
        ui.collapsing("Parser notes", |ui| {
            for note in &loaded.notes
            {
                ui.monospace(note);
            }
        });
    }
}

fn save_editor_status(ui: &mut egui::Ui, editor: &SaveEditorState)
{
    if let Some(error) = &editor.error
    {
        ui.colored_label(
            egui::Color32::from_rgb(
                SAVE_EDITOR_ERROR_RED,
                SAVE_EDITOR_CHANNEL_MIN,
                SAVE_EDITOR_CHANNEL_MIN,
            ),
            error,
        );
    }
    if let Some(message) = &editor.message
    {
        ui.colored_label(
            egui::Color32::from_rgb(
                SAVE_EDITOR_CHANNEL_MIN,
                SAVE_EDITOR_OK_GREEN,
                SAVE_EDITOR_CHANNEL_MIN,
            ),
            message,
        );
    }
}

fn save_editor_controls(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    let blocks: Vec<(usize, &'static str)> = editor
        .loaded
        .as_ref()
        .map(|loaded| {
            loaded
                .save
                .blocks
                .iter()
                .map(|block| (block.number, block.name))
                .collect()
        })
        .unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Search");
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.search).hint_text("address filter"),
        );
        let selected = match editor.block_filter
        {
            None => "All blocks".to_string(),
            Some(number) => blocks
                .iter()
                .find(|(candidate, _)| *candidate == number)
                .map(|(candidate, name)| format!("{candidate:2} {name}"))
                .unwrap_or_else(|| format!("block {number}")),
        };
        egui::ComboBox::from_id_salt("save_editor_block_filter")
            .selected_text(selected)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut editor.block_filter, None, "All blocks");
                for (number, name) in &blocks
                {
                    ui.selectable_value(
                        &mut editor.block_filter,
                        Some(*number),
                        format!("{number:2} {name}"),
                    );
                }
            });
    });
    ui.horizontal(|ui| {
        if ui.button("Apply in place (backup)").clicked()
        {
            *action = Some(SaveEditorAction::Apply);
        }
        ui.add_sized(
            [SAVE_EDITOR_PATH_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.output_input).hint_text("derived output path (Save As)"),
        );
        if ui.button("Save As").clicked()
        {
            *action = Some(SaveEditorAction::SaveAs(editor.output_input.clone()));
        }
        if ui.button("Discard edits").clicked()
        {
            editor.edits.clear();
            editor.message = None;
            editor.error = None;
        }
    });
}

fn save_editor_staged(ui: &mut egui::Ui, editor: &SaveEditorState)
{
    if editor.edits.is_empty()
    {
        ui.label("No staged edits.");
        return;
    }
    ui.collapsing(format!("Staged changes ({})", editor.edits.len()), |ui| {
        for (address, value) in &editor.edits
        {
            let old = editor
                .loaded
                .as_ref()
                .and_then(|loaded| loaded.originals.get(address))
                .map(String::as_str)
                .unwrap_or("?");
            ui.monospace(format!("{address}: {old} -> {value}"));
        }
    });
}

fn save_editor_new_address(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    ui.horizontal(|ui| {
        ui.label("Address");
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.new_address)
                .hint_text("player_info.money or block.16.u32.0x148"),
        );
        ui.label("Value");
        ui.add_sized(
            [SAVE_EDITOR_VALUE_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.new_value),
        );
        if ui.button("Stage").clicked()
        {
            *action = Some(SaveEditorAction::StageAddress(
                editor.new_address.trim().to_string(),
                editor.new_value.trim().to_string(),
            ));
        }
    });
}

fn save_editor_preset(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    let presets = preset_list();
    let last = presets.len().saturating_sub(1);
    let choice = editor.preset_choice.min(last);
    let Some(selected) = presets.get(choice) else {
        return;
    };
    let selected_name = selected.name;
    ui.horizontal(|ui| {
        ui.label("Preset");
        egui::ComboBox::from_id_salt("save_editor_preset")
            .selected_text(format!("{} — {}", selected.name, selected.description))
            .show_ui(ui, |ui| {
                for (index, preset) in presets.iter().enumerate()
                {
                    ui.selectable_value(
                        &mut editor.preset_choice,
                        index,
                        format!("{} — {}", preset.name, preset.description),
                    );
                }
            });
        if ui.button("Stage preset").clicked()
        {
            *action = Some(SaveEditorAction::StagePreset(selected_name.to_string()));
        }
    });
}

fn save_editor_rows(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let signature = format!("{:?}|{}", editor.block_filter, editor.search);
    if editor.filter_signature != signature
    {
        save_editor_refilter(editor, &signature);
    }
    let total = editor.filtered.len();
    ui.label(format!("{total} field(s)"));
    egui::ScrollArea::vertical()
        .id_salt("save_editor_rows")
        .max_height(SAVE_EDITOR_LIST_HEIGHT)
        .auto_shrink([false, false])
        .show_rows(ui, SAVE_EDITOR_ROW_HEIGHT, total, |ui, range| {
            for row_index in range
            {
                let Some(&index) = editor.filtered.get(row_index) else {
                    continue;
                };
                let row = editor
                    .loaded
                    .as_ref()
                    .and_then(|loaded| loaded.rows.get(index))
                    .cloned();
                if let Some(row) = row
                {
                    save_editor_row(ui, &row, &mut editor.edits);
                }
            }
        });
}

fn save_editor_refilter(editor: &mut SaveEditorState, signature: &str)
{
    let needle = editor.search.trim().to_lowercase();
    let block_filter = editor.block_filter;
    let mut filtered = Vec::new();
    if let Some(loaded) = editor.loaded.as_ref()
    {
        for (index, row) in loaded.rows.iter().enumerate()
        {
            if let Some(block) = block_filter
                && row.block != block
            {
                continue;
            }
            if !needle.is_empty() && !row.address.to_lowercase().contains(&needle)
            {
                continue;
            }
            filtered.push(index);
        }
    }
    editor.filtered = filtered;
    editor.filter_signature = signature.to_string();
}

fn save_editor_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
)
{
    ui.horizontal(|ui| {
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, SAVE_EDITOR_ROW_HEIGHT],
            egui::Label::new(egui::RichText::new(&row.address).monospace()).truncate(),
        );
        let effective = edits
            .get(&row.address)
            .cloned()
            .unwrap_or_else(|| row.value.clone());
        match row.kind
        {
            FieldKind::Bool =>
            {
                let mut flag = effective == "true" || effective == "1";
                if ui.checkbox(&mut flag, "").changed()
                {
                    save_editor_stage_value(edits, row, &flag.to_string());
                }
            }
            FieldKind::U8 | FieldKind::U16 | FieldKind::U32 =>
            {
                save_editor_unsigned_row(ui, row, edits, &effective);
            }
            FieldKind::I32 =>
            {
                save_editor_signed_row(ui, row, edits, &effective);
            }
            FieldKind::F32 | FieldKind::Text =>
            {
                save_editor_text_row(ui, row, edits, effective);
            }
        }
        if edits.contains_key(&row.address)
        {
            if ui.small_button("reset").clicked()
            {
                edits.remove(&row.address);
            }
            ui.label(egui::RichText::new(&row.value).weak());
        }
    });
}

fn save_editor_unsigned_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
    effective: &str,
)
{
    let max = match row.kind
    {
        FieldKind::U8 => u64::from(u8::MAX),
        FieldKind::U16 => u64::from(u16::MAX),
        _ => u64::from(u32::MAX),
    };
    let Ok(mut value) = effective.parse::<u64>() else {
        save_editor_text_row(ui, row, edits, effective.to_string());
        return;
    };
    let response = ui.add(
        egui::DragValue::new(&mut value)
            .range(0..=max)
            .speed(1.0),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &value.to_string());
    }
}

fn save_editor_signed_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
    effective: &str,
)
{
    let Ok(mut value) = effective.parse::<i64>() else {
        save_editor_text_row(ui, row, edits, effective.to_string());
        return;
    };
    let response = ui.add(
        egui::DragValue::new(&mut value)
            .range(i64::from(i32::MIN)..=i64::from(i32::MAX))
            .speed(1.0),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &value.to_string());
    }
}

fn save_editor_text_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
    mut effective: String,
)
{
    let response = ui.add_sized(
        [SAVE_EDITOR_VALUE_WIDTH, ROW_HEIGHT],
        egui::TextEdit::singleline(&mut effective),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &effective);
    }
}

fn save_editor_stage_value(
    edits: &mut BTreeMap<String, String>,
    row: &SaveEditorRow,
    value: &str,
)
{
    if value == row.value
    {
        edits.remove(&row.address);
    }
    else
    {
        edits.insert(row.address.clone(), value.to_string());
    }
}
