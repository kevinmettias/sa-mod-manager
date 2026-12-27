//! The floating Save Editor window: browse a save's typed fields by block, search them, stage edits and apply them to a derived copy.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::super::san_andreas_mod_ui::{RawTreeLine, SaveEditorLoaded, SaveEditorRow, SavePlace};
use super::{BTreeMap, FieldKind, PathBuf, edit_save, resolve, preset_edits, AppError, enumerate};
use crate::prelude::{SaSaveFile, SaveCodec};
use crate::workspace::SetSave;
use crate::workspace::save_write::OpenedSave;
use crate::capabilities::raw_view::{RawFieldNode, RawView};
use std::path::Path;
use crate::capabilities::save_layout::annotated::{AnnotatedField, Confidence, FieldType};

mod window_frame;
mod edit_controls;
mod field_rows;
mod item_rows;
mod raw_tab;

pub(super) use self::window_frame::save_editor_draw_window;
pub(super) use self::raw_tab::save_editor_raw_tab;
pub(super) use self::edit_controls::save_editor_controls;
pub(super) use self::edit_controls::save_editor_staged;
pub(super) use self::edit_controls::save_editor_new_address;
pub(super) use self::edit_controls::save_editor_preset;
pub(super) use self::edit_controls::save_editor_stage_value;
pub(super) use self::field_rows::save_editor_rows;
pub(super) use self::item_rows::WantedItem;

/// The floating Save Editor window: browse typed save fields by block, search,
/// stage edits with validation, preview the staged diff, and write either in
/// place (with the verified backup) or to a derived file.
pub(super) const SAVE_EDITOR_WIDTH: f32 = 900.0;

pub(super) const SAVE_EDITOR_HEIGHT: f32 = 640.0;

pub(super) const SAVE_EDITOR_PATH_WIDTH: f32 = 420.0;

pub(super) const SAVE_EDITOR_VALUE_WIDTH: f32 = 160.0;

pub(super) const SAVE_EDITOR_ADDRESS_WIDTH: f32 = 300.0;

pub(super) const SAVE_EDITOR_ROW_HEIGHT: f32 = 22.0;

/// The lists fill the window, and never get shorter than this.
pub(super) const SAVE_EDITOR_LIST_HEIGHT: f32 = 200.0;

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
    /// Open the Save Editor on one save and load it immediately. `shown` is the
    /// path that names it.
    pub(in crate::ui) fn open_save_editor_for(&mut self, place: &SavePlace, shown: &Path)
    {
        self.save_editor.open = true;
        let editor = &mut self.save_editor;
        if let Some(loaded) = editor.loaded.as_ref().filter(|_| return !editor.edits.is_empty())
        {
            // Edits that are not written yet are not thrown away.
            if loaded.place != *place
            {
                editor.error = Some(format!(
                    "{} has edits that are not written yet; apply or discard them before opening {}",
                    loaded.place.describe(),
                    place.describe()
                ));
            }
            return;
        }
        self.save_editor_load(place.clone(), shown.to_path_buf());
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

    /// Load the file whose path the user typed or chose.
    pub(super) fn save_editor_load_path(&mut self)
    {
        let path = PathBuf::from(self.save_editor.path_input.trim());
        self.save_editor_load(SavePlace::File(path.clone()), path);
    }

    fn save_editor_load(&mut self, place: SavePlace, shown: PathBuf)
    {
        // The box holds paths of files; a save of a set has none of its own.
        self.save_editor.path_input = match &place
        {
            SavePlace::File(path) => path.display().to_string(),
            SavePlace::InSet(_) => String::new(),
        };
        let opened = format!("opened {}", place.describe());
        match load_save_editor(place, shown, &self.game_root())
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
                self.save_editor.message = Some(opened);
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
        let place = loaded.place.clone();
        let source = loaded.path.clone();
        let in_set = match &place
        {
            SavePlace::File(_) => None,
            SavePlace::InSet(save) => Some(save),
        };
        let edits: Vec<(String, String)> = self
            .save_editor
            .edits
            .iter()
            .map(|(address, value)| (address.clone(), value.clone()))
            .collect();
        let outcome: Result<(String, SavePlace), AppError> = if let Some(package) = loaded.package.as_ref()
        {
            let request = crate::cli::saves::layout_edit::LayoutPatchRequest {
                opened: OpenedSave { path: &source, bytes: &package.original, in_set },
                route: &package.route,
                edits: &edits,
                marks: &[],
                options: crate::cli::saves::layout_edit::LayoutPatchOptions {
                    output: output.cloned(),
                    backup_dir: None,
                },
            };
            crate::cli::saves::layout_edit::edit_layout_save(&request).map(|report| {
                let summary = format!(
                    "wrote {} change(s) to {}; backup {}; checksum {}",
                    report.changes.len(),
                    report.output,
                    report.backup.as_deref().unwrap_or("(none)"),
                    if report.checksum_ok { "ok" } else { "mismatch" }
                );
                return (summary, written_place(report.in_set, &report.output));
            })
        }
        else if let Some(save) = loaded.save.as_ref()
        {
            let result =
                edit_save(&save.codec, OpenedSave { in_set, ..save.opened(&source) }, output.map(PathBuf::as_path), None, &edits);
            result.map(|report| {
                let summary = format!(
                    "wrote {} change(s) to {}; backup {}; checksum {}",
                    report.changes.len(),
                    report.output,
                    report.backup.as_deref().unwrap_or("(none)"),
                    if report.checksum_ok { "ok" } else { "mismatch" }
                );
                return (summary, written_place(report.in_set, &report.output));
            })
        }
        else
        {
            Err(AppError::Usage("no save is loaded".to_string()))
        };
        match outcome
        {
            Ok((summary, destination)) =>
            {
                if self.save_source.picked() == Some(&place) && output.is_none()
                {
                    // The panels go on with the save as it is now.
                    self.save_source.pick(destination.clone());
                }
                let name = destination.path();
                let shown = name.file_name().map_or_else(|| return name.clone(), |name| return source.with_file_name(name));
                let shown = if matches!(destination, SavePlace::InSet(_)) { shown } else { name };
                self.save_editor_load(destination, shown);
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
        if let Some(package) = loaded.package.as_ref()
        {
            let Some(field) = package.annotated.fields.iter().find(|field| field.path == address) else
            {
                self.save_editor.error = Some(format!("unknown save field `{address}`"));
                self.save_editor.message = None;
                return;
            };
            let editable = package_field_editable(field);
            if !editable
            {
                self.save_editor.error = Some(format!("field `{address}` is read-only"));
                self.save_editor.message = None;
                return;
            }
            let current = crate::cli::saves::layout::display_field(field);
            if value == current
            {
                self.save_editor.edits.remove(address);
                self.save_editor.message = Some(format!("{address} already holds that value"));
            }
            else
            {
                self.save_editor.edits.insert(address.to_string(), value.to_string());
                self.save_editor.message = Some(format!("staged {address} = {value}"));
            }
            self.save_editor.error = None;
            return;
        }
        let Some(save) = loaded.save.as_ref() else
        {
            self.save_editor.error = Some("no save is loaded".to_string());
            return;
        };
        match resolve(save, address)
        {
            Ok(field) =>
            {
                let current = field.read(&save.bytes).unwrap_or_default();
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
        let Some(save) = loaded.save.as_ref() else
        {
            self.save_editor.error = Some("presets are only available for GTA SA saves".to_string());
            self.save_editor.message = None;
            return;
        };
        match preset_edits(save, name)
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

/// Where an edit went: the set the save is in, or the file.
fn written_place(in_set: Option<SetSave>, output: &str) -> SavePlace
{
    return in_set.map_or_else(|| return SavePlace::File(PathBuf::from(output)), SavePlace::InSet);
}

pub(super) fn load_save_editor(place: SavePlace, path_buf: PathBuf, game_root: &Path) -> Result<SaveEditorLoaded, AppError>
{
    let bytes = place.read()?;
    let opened = SaveToOpen { place, path: path_buf.clone(), bytes: bytes.clone() };
    // A save of the open game is read with that game's files. Any other file
    // can still be opened; the default game folder then serves its codec.
    let game = crate::cli::saves::layout::load_route(&path_buf, &bytes, Some(game_root))?
        .map(|_| return game_root);
    match crate::cli::saves::layout::resolve_save_command_route(&path_buf, &bytes, game)?
    {
        crate::cli::saves::layout::SaveCommandRoute::Interpreter(route) =>
        {
            return load_package_save_editor(opened, route);
        }
        crate::cli::saves::layout::SaveCommandRoute::PackageReader =>
        {
            let Some(route) = crate::cli::saves::layout::load_route(&path_buf, &bytes, game)?
            else
            {
                return Err(AppError::Usage(format!(
                    "no loaded package save layout matches {}",
                    path_buf.display()
                )));
            };
            // OD7: GTA SA keeps its built-in editor; every other package
            // format opens the package-driven view. The built-in reader
            // decides by the save's own structure, not by an adapter name.
            return match load_builtin_save_editor(&opened, game)
            {
                Ok(mut loaded) =>
                {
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
                    load_package_save_editor(opened, route)
                }
            };
        }
    }
}

/// A package field is editable only with explicit edit bounds and a
/// confidence that is not inferred or unknown.
fn package_field_editable(field: &AnnotatedField) -> bool
{
    return field.edit.is_some() && !matches!(field.confidence, Confidence::Inferred | Confidence::Unknown);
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

/// All the package says about one field.
fn package_details(field: &AnnotatedField) -> String
{
    let confidence = match field.confidence
    {
        Confidence::Verified => "verified",
        Confidence::Documented => "documented",
        Confidence::Inferred => "inferred, so it cannot be edited",
        Confidence::Unknown => "not established, so it cannot be edited",
    };
    let bounds = field.edit.as_ref().filter(|_| return package_field_editable(field)).map_or_else(String::new, |edit| {
        // The bounds are of the number in the file, and the row shows it scaled.
        let shown = |bound: &serde_json::Number| {
            let scaled = field.scale.zip(bound.as_f64()).map(|(scale, bound)| return bound * scale);
            return scaled.map_or_else(|| return bound.to_string(), |bound| return bound.to_string());
        };
        return match (edit.min.as_ref().map(shown), edit.max.as_ref().map(shown))
        {
            (Some(min), Some(max)) => format!("\ntakes {min} to {max}"),
            (Some(min), None) => format!("\ntakes {min} or more"),
            (None, Some(max)) => format!("\ntakes {max} or less"),
            (None, None) => String::new(),
        };
    });
    return format!(
        "{}\n{}\ntype {} at {:#x} to {:#x}\nmeaning {confidence}{bounds}\nsource: {}",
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
        value: crate::cli::saves::layout::display_field(field),
        block: group,
        kind: if is_flag(field) { FieldKind::Bool } else { FieldKind::Text },
        details: package_details(field),
        note: package_note(field),
        items: Vec::new(),
        editable: package_field_editable(field),
        text_input: !is_flag(field),
    };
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
    route: crate::cli::saves::layout::SaveRoute,
) -> Result<SaveEditorLoaded, AppError>
{
    let SaveToOpen { place, path, bytes } = opened;
    let annotated = route.interpret(&bytes)?;
    let view_bytes = route.decode_bytes(&bytes)?;
    let mut notes = Vec::new();
    let item_fields = self::item_rows::item_fields_or_note(&route, &annotated, &mut notes);
    let mut rows = Vec::new();
    let mut originals = BTreeMap::new();
    let mut categories: BTreeMap<String, usize> = BTreeMap::new();
    for field in &annotated.fields
    {
        let next = categories.len();
        let group = *categories.entry(field.category.clone()).or_insert(next);
        let row = package_row(field, group).holding(item_fields.at(&field.path));
        originals.insert(row.address.clone(), row.value.clone());
        rows.push(row);
    }
    let groups = categories.into_iter().map(|(name, number)| return (number, name)).collect();
    let checksum = annotated.checksum.as_ref().map(|checksum| {
        return format!(
            "{} {:#010x} {}",
            checksum.algorithm,
            checksum.stored,
            if checksum.verified { "ok" } else { "does not match" }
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
        "{} read by package {package_name}; checksum {}; {} fields, {} of them editable",
        annotated.format,
        checksum.as_deref().unwrap_or(if route.is_decoded() { "checked by the package" } else { "none" }),
        rows.len(),
        rows.iter().filter(|row| return row.editable).count()
    );
    let raw = RawView::build(view_bytes, annotated.clone());
    let raw_tree = raw_tree_lines(&raw);
    return Ok(SaveEditorLoaded {
        place,
        path,
        save: None,
        presets: Vec::new(),
        package: Some(super::super::san_andreas_mod_ui::SaveEditorPackage {
            route,
            annotated,
            original: bytes,
        }),
        rows,
        groups,
        raw,
        raw_tree,
        originals,
        summary,
        notes,
        regions,
    });
}

fn load_builtin_save_editor(opened: &SaveToOpen, game: Option<&Path>) -> Result<SaveEditorLoaded, AppError>
{
    let save = SaSaveFile::parse(SaveCodec::for_save(&opened.path, game)?, opened.bytes.clone())?;
    let presets = save.codec.presets()?;
    let mut rows = Vec::new();
    let mut originals = BTreeMap::new();
    for entry in enumerate(&save)?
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
            note: String::new(),
            details: String::new(),
            items: Vec::new(),
            editable: true,
            text_input: false,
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
        "\"{save_name}\", version {version}; checksum {}; {} blocks, {} fields",
        if save.checksum_ok() { "ok" } else { "does not match" },
        save.blocks.len(),
        rows.len()
    );
    let groups = save
        .blocks
        .iter()
        .map(|block| return (block.number, format!("{:2} {}", block.number, block.name)))
        .collect();
    let notes = save.notes.clone();
    let raw = crate::capabilities::raw_view::raw_view_for_save(&opened.path, &save.bytes)?;
    let raw_tree = raw_tree_lines(&raw);
    return Ok(SaveEditorLoaded {
        place: opened.place.clone(),
        path: opened.path.clone(),
        save: Some(save),
        presets,
        package: None,
        rows,
        groups,
        raw,
        raw_tree,
        originals,
        summary,
        notes,
        regions: Vec::new(),
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn fixture_root(name: &str) -> PathBuf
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

    #[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
    fn gta_iv_package_fixture() -> Vec<u8>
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
        if let Some(offset) = checksum_offset
        {
            let sum = bytes[..offset]
                .iter()
                .fold(0u32, |sum, byte| return sum.wrapping_add(u32::from(*byte)));
            bytes[offset..offset + 4].copy_from_slice(&sum.to_le_bytes());
        }
        bytes.extend_from_slice(&0u32.to_le_bytes());
        bytes.extend_from_slice(b"END\0");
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
            }),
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
        });
        field.scale = Some(0.5);
        let row = package_row(&field, 0);
        assert!(row.details.contains("takes 0 to 250"), "{}", row.details);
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
        assert!(!package_field_editable(&annotated_field(Confidence::Verified, false)));
        assert!(package_field_editable(&annotated_field(Confidence::Verified, true)));
        assert!(package_field_editable(&annotated_field(Confidence::Documented, true)));
        assert!(!package_field_editable(&annotated_field(Confidence::Inferred, true)));
        assert!(!package_field_editable(&annotated_field(Confidence::Unknown, true)));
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
        let request = crate::cli::saves::layout_edit::LayoutPatchRequest {
            opened: OpenedSave::file(&path, &package.original),
            route: &package.route,
            edits: &edits,
            marks: &[],
            options: crate::cli::saves::layout_edit::LayoutPatchOptions {
                output: Some(output.clone()),
                backup_dir: None,
            },
        };
        let report = crate::cli::saves::layout_edit::edit_layout_save(&request)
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
        let in_place_request = crate::cli::saves::layout_edit::LayoutPatchRequest {
            opened: OpenedSave::file(&path, &package.original),
            route: &package.route,
            edits: &in_place,
            marks: &[],
            options: crate::cli::saves::layout_edit::LayoutPatchOptions {
                output: None,
                backup_dir: Some(root.join("backups")),
            },
        };
        let in_place_report = crate::cli::saves::layout_edit::edit_layout_save(&in_place_request)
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
        assert_eq!(package.route.package.id, "saints-row-3");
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
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn save_editor_does_not_apply_edits_to_a_save_written_after_it_was_opened()
    {
        let root = fixture_root("gta-sa-written-meanwhile");
        let path = root.join("GTASAsf1.b");
        std::fs::write(&path, sa_mod_manager_gta_sa_save::sample_save_for_editing())
            .expect("write GTA SA sample save");
        let mut ui = SanAndreasModUi::new(root.clone(), crate::ui::preferences::UiPreferences::default());
        ui.save_editor.path_input = path.display().to_string();
        ui.save_editor_load_path();
        assert!(ui.save_editor.loaded.is_some(), "{:?}", ui.save_editor.error);
        ui.save_editor.edits.insert("player_info.money".to_string(), "7".to_string());
        std::fs::write(&path, b"the game saved").expect("the game saves");

        ui.save_editor_apply(None);

        let error = ui.save_editor.error.clone().unwrap_or_default();
        assert!(error.contains("changed after it was opened"), "{error}");
        assert_eq!(std::fs::read(&path).expect("read"), b"the game saved");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
