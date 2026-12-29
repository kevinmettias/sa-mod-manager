//! Staging edits by address and by preset, whichever reader opened the save.

use super::super::super::window::{ManagerWindow, SaveEditorLoaded, SaveEditorRow, StagedEdits};
use super::save_bar::changes;
use super::value_check::value_problem;
use super::{FieldKind, fit_codec_preset, resolve};
use crate::capabilities::save_layout::{FittedPreset, PresetText};
use crate::prelude::{AppError, PluginSave};

impl ManagerWindow
{
    /// Stage one `address=value`, for a picture of the window.
    pub(crate) fn stage_in_editor(&mut self, edit: &str) -> Result<(), AppError>
    {
        let (address, value) = edit
            .split_once('=')
            .ok_or_else(|| return AppError::Usage(format!("`{edit}` is not address=value")))?;
        self.save_editor_stage_address(address, value);
        return Ok(());
    }

    /// Stage the preset with this id, for a picture of the window.
    pub(crate) fn stage_preset_in_editor(&mut self, id: &str) -> Result<(), AppError>
    {
        let presets = self.save_editor.loaded.as_ref().map(|loaded| return loaded.presets.as_slice()).unwrap_or_default();
        let index = presets
            .iter()
            .position(|preset| return preset.text.id == id)
            .ok_or_else(|| return AppError::Usage(format!("the opened save has no use for a preset `{id}`")))?;
        self.save_editor.preset_choice = Some(index);
        self.save_editor_stage_preset(index);
        return Ok(());
    }

    pub(super) fn save_editor_stage_address(&mut self, address: &str, value: &str)
    {
        let editor = &mut self.save_editor;
        editor.message = None;
        let Some(loaded) = editor.loaded.as_mut() else
        {
            editor.error = Some("no save is loaded".to_string());
            return;
        };
        // A new row has to be listed.
        editor.filter_signature.clear();
        let typed = address.trim();
        let found = listed_address(loaded, typed);
        let checked = found.and_then(|address| return value_problem(loaded, &address, value).map_or(Ok(address), Err));
        let address = match checked
        {
            Ok(address) => address,
            Err(refusal) =>
            {
                editor.error = Some(refusal);
                return;
            }
        };
        let address = address.as_str();
        if address != typed
        {
            // The list goes to the field under the name it has there.
            editor.search = address.to_string();
            editor.block_filter = None;
            editor.only_changed = false;
        }
        let Some(row) = loaded.row(address) else
        {
            return;
        };
        let staged = row.staged(value);
        let has_it = staged.is_none();
        editor.edits.close_step();
        editor.edits.hold(row, &loaded.along(address), value);
        editor.edits.close_step();
        editor.error = None;
        if editor.edits.has_held()
        {
            // The save is protected, and the user is asked first.
            return;
        }
        editor.message =
            Some(if has_it { format!("{address} already holds that value") } else { format!("Staged {address} = {}", staged.as_deref().unwrap_or(value)) });
    }

    pub(super) fn save_editor_stage_preset(&mut self, index: usize)
    {
        let editor = &mut self.save_editor;
        let Some(loaded) = editor.loaded.as_mut() else
        {
            return;
        };
        let Some(preset) = loaded.presets.get(index).cloned() else
        {
            return;
        };
        editor.filter_signature.clear();
        editor.message = None;
        editor.error = None;
        let edits = match preset_steps(loaded, &preset, &editor.edits)
        {
            Ok(edits) => edits,
            Err(refusal) =>
            {
                editor.error = Some(refusal);
                return;
            }
        };
        let label = format!("preset {}", preset.text.name);
        let staged = editor.edits.change_all(&label, edits);
        if editor.edits.has_held()
        {
            return;
        }
        editor.message = Some(if staged == 0
        {
            format!("{label} changes nothing: the save has all of it already, with the edits that are staged")
        }
        else
        {
            format!("Staged {label}: {}. Nothing is written until you apply it to the save.", changes(staged))
        });
    }
}

/// What a preset changes on top of the staged edits, by the listed names of the
/// fields; `None` takes an edit back.
fn preset_steps(
    loaded: &mut SaveEditorLoaded,
    preset: &FittedPreset,
    edits: &StagedEdits,
) -> Result<Vec<(String, Option<String>)>, String>
{
    let fitted = match &loaded.save
    {
        // This reader decides by the values it finds, so it has to find the staged ones.
        Some(save) if edits.iter().any(|(address, _)| return preset.sets(address)) =>
        {
            let working = with_staged(save, edits).map_err(|error| return error.to_string())?;
            fit_codec_preset(&working, save, preset.text.clone()).map_err(|error| return error.to_string())?
        }
        _ => preset.clone(),
    };
    let mut steps = Vec::new();
    for change in fitted.changes(|address| return edits.get(address))
    {
        steps.push((listed_address(loaded, change.address)?, change.value.map(str::to_string)));
    }
    // What the game keeps twice changes twice, unless the preset says otherwise.
    let mut along = Vec::new();
    for (address, value) in &steps
    {
        for row in loaded.along(address).into_iter().filter(|row| return steps.iter().all(|(set, _)| return *set != row.address))
        {
            along.push((row.address.clone(), value.as_deref().and_then(|value| return row.staged(value))));
        }
    }
    steps.extend(along);
    return Ok(steps);
}

/// The name under which a field is listed. The built-in reader also knows other
/// names for the fields it lists, and fields it does not list: such a one gets a
/// row, so that its edit is seen.
pub(super) fn listed_address(loaded: &mut SaveEditorLoaded, address: &str) -> Result<String, String>
{
    if address.is_empty()
    {
        return Err("enter an address to stage".to_string());
    }
    if loaded.row(address).is_some()
    {
        return Ok(address.to_string());
    }
    let Some(save) = &loaded.save else
    {
        return Err(format!("this save has no field `{address}`"));
    };
    let field = resolve(save, address).map_err(|error| return error.to_string())?;
    let same = loaded.rows.iter().find(|row| {
        return row.kind == field.kind && resolve(save, &row.address).is_ok_and(|listed| return listed.offset == field.offset);
    });
    if let Some(row) = same
    {
        return Ok(row.address.clone());
    }
    let value = field.read(&save.bytes).unwrap_or_default();
    let row = SaveEditorRow::plain(address.to_string(), value, field.block, field.kind);
    loaded.add_row(SaveEditorRow { is_added: true, ..row });
    return Ok(address.to_string());
}

/// The built-in reader's presets, as they apply to one save. One that cannot be
/// used here is left out, and `notes` says why.
pub(super) fn builtin_presets(save: &PluginSave, notes: &mut Vec<String>) -> Result<Vec<FittedPreset>, AppError>
{
    let mut fitted = Vec::new();
    for info in save.codec.presets()?
    {
        let text = PresetText { name: in_words(&info.name), id: info.name, description: info.description };
        let name = text.id.clone();
        match fit_codec_preset(save, save, text)
        {
            Ok(preset) => fitted.push(preset),
            Err(error) => notes.push(format!("preset {name} cannot be used: {error}")),
        }
    }
    return Ok(fitted);
}

/// The save as it would be with the staged edits, to ask the reader about. It is
/// never written: its checksum stays that of the file.
fn with_staged(save: &PluginSave, edits: &StagedEdits) -> Result<PluginSave, AppError>
{
    let mut bytes = save.bytes.clone();
    for (address, value) in edits.iter()
    {
        let field = resolve(save, address)?;
        let raw = stored_number(field.kind, value).unwrap_or_default();
        let end = field.offset.saturating_add(raw.len());
        if let Some(stored) = bytes.get_mut(field.offset..end)
        {
            stored.copy_from_slice(&raw);
        }
    }
    return PluginSave::parse(save.codec.clone(), bytes);
}

/// A typed number as the save stores it; `None` when it does not fit, and for
/// text, which no preset goes by.
fn stored_number(kind: FieldKind, value: &str) -> Option<Vec<u8>>
{
    return match kind
    {
        FieldKind::U8 => value.parse::<u8>().ok().map(|number| return vec![number]),
        FieldKind::Bool => Some(vec![u8::from(matches!(value, "true" | "1"))]),
        FieldKind::U16 => value.parse::<u16>().ok().map(|number| return number.to_le_bytes().to_vec()),
        FieldKind::U32 => value.parse::<u32>().ok().map(|number| return number.to_le_bytes().to_vec()),
        FieldKind::I32 => value.parse::<i32>().ok().map(|number| return number.to_le_bytes().to_vec()),
        FieldKind::F32 => value.parse::<f32>().ok().map(|number| return number.to_le_bytes().to_vec()),
        // What the other bits of its byte hold is not known here.
        FieldKind::Text | FieldKind::Bits(..) => None,
    };
}

/// `money-rich` as `Money rich`.
fn in_words(id: &str) -> String
{
    let mut words = id.replace('-', " ");
    if let Some(first) = words.get_mut(..1)
    {
        first.make_ascii_uppercase();
    }
    return words;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::SaveEditorAction;
    use super::super::tests::{editor_on_sample, fixture_root};

    #[test]
    fn a_preset_is_one_step_and_an_address_that_is_not_listed_gets_a_row()
    {
        let root = fixture_root("editor-staging");
        let (mut ui, _) = editor_on_sample(&root);
        ui.stage_preset_in_editor("money-rich").expect("the sample is not rich");
        assert_eq!(ui.save_editor.edits.get("player_info.money"), Some("999999999"));
        ui.save_editor_handle_action(Some(SaveEditorAction::Undo));
        assert!(ui.save_editor.edits.is_empty());
        ui.save_editor_handle_action(Some(SaveEditorAction::Redo));
        assert_eq!(ui.save_editor.edits.get("player_info.money"), Some("999999999"));

        let hidden = "block.0.u8.0x10";
        let listed = ui.save_editor.loaded.as_ref().map(|loaded| return (loaded.rows.len(), loaded.row(hidden).is_some()));
        ui.save_editor_stage_address(hidden, "300");
        assert!(ui.save_editor.error.clone().unwrap_or_default().contains("from 0 to 255"), "{:?}", ui.save_editor.error);
        ui.save_editor_stage_address(hidden, "201");
        assert_eq!(ui.save_editor.edits.get(hidden), Some("201"));
        let loaded = ui.save_editor.loaded.as_ref().expect("still loaded");
        assert_eq!(listed, Some((loaded.rows.len().saturating_sub(1), false)));
        assert!(loaded.row(hidden).is_some_and(|row| return row.is_added));
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn another_name_of_a_listed_field_goes_to_its_row()
    {
        let root = fixture_root("editor-second-name");
        let (mut ui, _) = editor_on_sample(&root);
        let rows = |ui: &ManagerWindow| return ui.save_editor.loaded.as_ref().map(|loaded| return loaded.rows.len());
        let listed = rows(&ui);
        for (typed, name, value) in [("block.15.i32.4", "player_info.money", "77"), ("tags[3]", "tags.3", "200")]
        {
            ui.save_editor_stage_address(typed, value);
            assert_eq!(ui.save_editor.edits.get(name), Some(value), "{typed}: {:?}", ui.save_editor.error);
            assert_eq!(ui.save_editor.search, name, "the list shows it");
        }
        assert_eq!(ui.save_editor.edits.len(), 3, "the money on the screen goes along");
        assert_eq!(rows(&ui), listed);
        ui.save_editor_stage_address("player_info.money", "$1,250,000");
        assert_eq!(ui.save_editor.edits.get("player_info.money"), Some("1250000"), "as the window shows it: {:?}", ui.save_editor.error);
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    /// The reader of the game knows the type of a field, and its package the limits.
    #[test]
    fn a_value_above_the_limit_of_the_package_is_told_before_saving()
    {
        let root = fixture_root("editor-limits");
        let (ui, _) = editor_on_sample(&root);
        let loaded = ui.save_editor.loaded.as_ref().expect("the save is open");
        let stars = |value: &str| return value_problem(loaded, "player.0.wanted_level", value);
        assert_eq!(stars("6"), None);
        // The sheet leaves it out, because the game works it out from another field.
        assert!(stars("7").is_some_and(|told| return told.contains("player.0.wanted_level takes at most 6")), "{:?}", stars("7"));
        assert!(stars("many").is_some());
        let health = value_problem(loaded, "player.0.health", "10001");
        assert!(health.as_ref().is_some_and(|told| return told.contains("Health takes at most 10000")), "{health:?}");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_preset_is_staged_on_top_of_what_was_typed()
    {
        let root = fixture_root("editor-preset-on-edits");
        let (mut ui, _) = editor_on_sample(&root);
        let money = |ui: &ManagerWindow| return ui.save_editor.edits.get("player_info.money").map(str::to_string);
        ui.save_editor_stage_address("player_info.money", "1999999999");
        ui.stage_preset_in_editor("money-rich").expect("the reader has the preset");
        assert_eq!(money(&ui).as_deref(), Some("1999999999"), "more was typed in: {:?}", ui.save_editor.message);
        ui.save_editor_stage_address("player_info.money", "5");
        ui.stage_preset_in_editor("money-rich").expect("the reader has the preset");
        assert_eq!(money(&ui).as_deref(), Some("999999999"));
        assert_eq!(ui.save_editor.edits.get("player_info.money_on_screen"), Some("999999999"), "what the game keeps twice changes twice");

        // Once the save itself is rich, the preset takes back what makes it poorer.
        ui.save_editor_apply(None);
        assert!(ui.save_editor.edits.is_empty(), "{:?}", ui.save_editor.error);
        ui.stage_preset_in_editor("money-rich").expect("a preset is offered also when the save has all of it");
        assert!(ui.save_editor.edits.is_empty());
        ui.save_editor_stage_address("player_info.money", "5");
        ui.stage_preset_in_editor("money-rich").expect("the reader has the preset");
        assert_eq!(money(&ui), None, "the save's own sum is back");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
