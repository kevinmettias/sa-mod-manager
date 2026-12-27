//! The Save Editor's Compare tab: the fields in which another save differs, and
//! taking its values over as staged edits.

use eframe::egui;
use crate::views::page_parts::picker;
use crate::views::switch::switch_line;
use super::super::human_datetime;
use super::super::super::window::ROW_HEIGHT;
use super::super::super::window::{
    FieldDifference, SaveCandidate, SaveComparison, SaveEditorLoaded, SaveEditorState, StagedEdits,
};
use super::edit_controls::group_choice;
use super::field_rows::save_editor_cell;
use super::value_check::{field_names, value_problem};
use super::{
    SAVE_EDITOR_ADDRESS_WIDTH, SAVE_EDITOR_LIST_HEIGHT, SAVE_EDITOR_ROW_HEIGHT, SAVE_EDITOR_VALUE_WIDTH, SaveEditorAction,
};

const PICKER_WIDTH: f32 = 380.0;

const TAKE_WIDTH: f32 = 60.0;

/// The longest list that "Take all" takes over without a search or a group: two
/// playthroughs differ in thousands of fields, and half of each is neither.
const TAKEN_UNSEARCHED: usize = 50;

pub(super) fn save_editor_compare_tab(ui: &mut egui::Ui, editor: &mut SaveEditorState, action: &mut Option<SaveEditorAction>)
{
    let Some(loaded) = &editor.loaded else
    {
        return;
    };
    let comparison = &mut editor.comparison;
    other_save(ui, comparison, action);
    if let Some(error) = &comparison.error
    {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    if comparison.other().is_none()
    {
        ui.weak(if comparison.chosen().is_some() && comparison.is_loading()
        {
            "Reading the other save..."
        }
        else
        {
            "Choose another save to see which fields differ, and take over the values you want."
        });
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Search");
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut comparison.search).hint_text("name or meaning"),
        );
        group_choice(ui, "save_editor_compare_group", &loaded.groups, &mut comparison.block_filter);
        switch_line(ui, &mut comparison.only_editable, "Only what can be taken");
    });
    comparison.list(loaded, &editor.edits);
    let comparison = &editor.comparison;
    let (listed, open) = (comparison.listed_count(), comparison.open_count());
    ui.horizontal(|ui| {
        let total = comparison.differences().len();
        let fields = if total == 1 { "1 field differs".to_string() } else { format!("{total} fields differ") };
        ui.strong(if listed == total { fields } else { format!("{fields}, {listed} shown") });
        let is_narrowed = !comparison.search.trim().is_empty() || comparison.block_filter.is_some();
        let can_take_all = open > 0 && (is_narrowed || open <= TAKEN_UNSEARCHED);
        let take_all = ui.add_enabled(can_take_all, egui::Button::new(take_all_label(open)));
        if take_all
            .on_hover_text("Stage every value in the list that fits the opened save, as one step")
            .on_disabled_hover_text("Search for something or choose a group first, so that only values that belong together are taken")
            .clicked()
        {
            *action = Some(SaveEditorAction::Take(comparison.open().cloned().collect()));
        }
        ui.weak("Only fields that the editor lists are compared.");
    });
    if listed > 0
    {
        headings(ui);
    }
    egui::ScrollArea::vertical()
        .id_salt("save_editor_compare")
        .max_height(ui.available_height().max(SAVE_EDITOR_LIST_HEIGHT))
        .auto_shrink([false, false])
        .show_rows(ui, SAVE_EDITOR_ROW_HEIGHT, listed, |ui, range| {
            for difference in range.filter_map(|line| return comparison.listed(line))
            {
                compared_line(ui, difference, loaded, &editor.edits, action);
            }
        });
}

fn take_all_label(count: usize) -> String
{
    return if count == 1 { "Take 1 value".to_string() } else { format!("Take {count} values") };
}

/// The save to compare with: one of the profile's, or a file.
fn other_save(ui: &mut egui::Ui, comparison: &SaveComparison, action: &mut Option<SaveEditorAction>)
{
    ui.horizontal(|ui| {
        ui.label("Compare with");
        let chosen = comparison.chosen();
        let listed = comparison.candidates().iter().find(|candidate| return Some(&candidate.place) == chosen);
        let selected = match (listed, chosen)
        {
            (Some(candidate), _) => candidate_label(candidate),
            (None, Some(place)) => place.describe(),
            (None, None) => "another save".to_string(),
        };
        picker("save_editor_compare_with")
            .width(PICKER_WIDTH)
            .selected_text(selected)
            .show_ui(ui, |ui| {
                if comparison.candidates().is_empty()
                {
                    ui.weak("No other save of this profile was found.");
                }
                for candidate in comparison.candidates()
                {
                    let label = ui.selectable_label(Some(&candidate.place) == chosen, candidate_label(candidate));
                    if label.on_hover_text(candidate.place.describe()).clicked()
                    {
                        *action = Some(SaveEditorAction::CompareWith(candidate.place.clone(), candidate.shown.clone()));
                    }
                }
            });
        if ui.button("Choose a file...").clicked()
            && let Some(path) = rfd::FileDialog::new().set_title("Select a save to compare with").pick_file()
        {
            *action = Some(SaveEditorAction::CompareWith(path.clone().into(), path));
        }
        if comparison.is_loading()
        {
            ui.spinner();
        }
    });
}

fn candidate_label(candidate: &SaveCandidate) -> String
{
    let name = candidate.shown.file_name().map(|name| return name.to_string_lossy().into_owned()).unwrap_or_default();
    let written = if candidate.written_unix == 0 { "no date".to_string() } else { human_datetime(candidate.written_unix) };
    return format!("{written}   {name}{}", if candidate.is_edited { "   (edited here)" } else { "" });
}

fn headings(ui: &mut egui::Ui)
{
    ui.horizontal(|ui| {
        save_editor_cell(ui, SAVE_EDITOR_ADDRESS_WIDTH, egui::RichText::new("Field").weak());
        save_editor_cell(ui, SAVE_EDITOR_VALUE_WIDTH, egui::RichText::new("The opened save").weak());
        save_editor_cell(ui, SAVE_EDITOR_VALUE_WIDTH, egui::RichText::new("The other save").weak());
    });
}

fn compared_line(
    ui: &mut egui::Ui,
    difference: &FieldDifference,
    loaded: &SaveEditorLoaded,
    edits: &StagedEdits,
    action: &mut Option<SaveEditorAction>,
)
{
    let row = difference.row.and_then(|index| return loaded.rows.get(index));
    let details = row.map_or("", |row| return row.details.as_str());
    let value = |ui: &mut egui::Ui, value: Option<&str>| {
        match value
        {
            Some(value) => save_editor_cell(ui, SAVE_EDITOR_VALUE_WIDTH, egui::RichText::new(value).monospace()).on_hover_text(value),
            None => save_editor_cell(ui, SAVE_EDITOR_VALUE_WIDTH, egui::RichText::new("not in this save").weak()),
        };
    };
    ui.horizontal(|ui| {
        let address = egui::RichText::new(&difference.address).monospace();
        let address = save_editor_cell(ui, SAVE_EDITOR_ADDRESS_WIDTH, address);
        if !details.is_empty()
        {
            address.on_hover_text(details);
        }
        value(ui, row.map(|row| return row.value.as_str()));
        value(ui, difference.theirs.as_deref());
        ui.allocate_ui(egui::vec2(TAKE_WIDTH, SAVE_EDITOR_ROW_HEIGHT), |ui| {
            ui.set_min_width(TAKE_WIDTH);
            if let Some(refusal) = difference.refusal
            {
                ui.weak("n/a").on_hover_text(refusal);
            }
            else if difference.is_staged(edits)
            {
                ui.weak("taken");
            }
            else if ui.small_button("Take").on_hover_text("Stage the other save's value for this field").clicked()
            {
                *action = Some(SaveEditorAction::Take(vec![difference.clone()]));
            }
        });
        if let Some(note) = row.map(|row| return row.note.as_str()).filter(|note| return !note.is_empty())
        {
            ui.add(egui::Label::new(egui::RichText::new(note).weak()).truncate()).on_hover_text(details);
        }
    });
}

/// Stage the other save's values as one step, and leave out what does not fit.
pub(super) fn take_differences(editor: &mut SaveEditorState, wanted: &[FieldDifference])
{
    let Some(loaded) = &editor.loaded else
    {
        return;
    };
    let mut refused = Vec::new();
    let mut taken = Vec::new();
    for difference in wanted
    {
        let Some(value) = difference.theirs.as_ref().filter(|_| return difference.refusal.is_none()) else
        {
            continue;
        };
        if value_problem(loaded, &difference.address, value).is_some()
        {
            refused.push(difference.address.clone());
            continue;
        }
        taken.push((difference.address.clone(), Some(value.clone())));
    }
    let label = match taken.as_slice()
    {
        [(address, _)] => format!("{address} from the other save"),
        many => format!("{} values from the other save", many.len()),
    };
    if editor.edits.change_all(&label, taken) > 0
    {
        editor.message = Some(format!("Staged {label}"));
    }
    editor.error = (!refused.is_empty()).then(|| {
        return format!("Left out, because the opened save's field does not take the value: {}", field_names(&refused));
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::read_compared;
    use super::super::tests::{editor_on_sample, fixture_root, gta_iv_package_fixture};
    use crate::window::{ManagerWindow, SavePlace};
    use std::time::{Duration, Instant};

    /// Go on as the Compare tab does, until `is_done`.
    fn compare_until(ui: &mut ManagerWindow, is_done: impl Fn(&SaveComparison) -> bool)
    {
        let request = ui.save_source.request(&ui.game_root());
        let context = egui::Context::default();
        let started = Instant::now();
        while !is_done(&ui.save_editor.comparison)
        {
            assert!(started.elapsed() < Duration::from_secs(60), "{:?}", ui.save_editor.comparison.error);
            let loaded = ui.save_editor.loaded.as_ref().expect("a save is open");
            ui.save_editor.comparison.follow(&context, loaded, request.clone(), read_compared);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_value_of_another_save_is_taken_over_as_a_staged_edit()
    {
        let root = fixture_root("editor-compare");
        let (mut ui, before) = editor_on_sample(&root);
        let money = ui.save_editor.loaded.as_ref().and_then(|loaded| return loaded.row("player_info.money")).map(|row| return row.value.clone());
        ui.save_editor_stage_address("player_info.money", "7654321");
        ui.save_editor_apply(Some(&root.join("GTASAsf2.b")));
        assert!(ui.save_editor.edits.is_empty(), "{:?}", ui.save_editor.error);

        // The copy is open now; the save it was made from still has the old sum.
        ui.save_editor.comparison.choose(SavePlace::File(before.clone()), before.clone());
        compare_until(&mut ui, |comparison| return comparison.other().is_some());
        let differences = ui.save_editor.comparison.differences().to_vec();
        let found = differences.iter().find(|one| return one.address == "player_info.money").expect("the money differs");
        assert_eq!(found.theirs, money);

        take_differences(&mut ui.save_editor, std::slice::from_ref(found));
        assert_eq!(ui.save_editor.edits.get("player_info.money").map(str::to_string), money);
        assert_eq!(ui.save_editor.edits.undo_label(), Some("player_info.money from the other save"));

        let too_much = FieldDifference { theirs: Some("99999999999".to_string()), ..found.clone() };
        take_differences(&mut ui.save_editor, &[too_much]);
        assert!(ui.save_editor.error.clone().unwrap_or_default().contains("Left out"), "{:?}", ui.save_editor.error);
        let of_another_thing = FieldDifference { theirs: Some("5".to_string()), refusal: Some("another record"), ..found.clone() };
        take_differences(&mut ui.save_editor, &[of_another_thing]);
        assert_eq!(ui.save_editor.edits.get("player_info.money").map(str::to_string), money);

        // The game writes the other save again, with the sum the opened one has.
        std::fs::copy(root.join("GTASAsf2.b"), &before).expect("write the other save again");
        compare_until(&mut ui, |comparison| return comparison.other().is_some() && comparison.differences().is_empty());
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn a_choice_that_did_not_fit_is_read_again_for_the_next_save()
    {
        let root = fixture_root("editor-compare-games");
        let (mut ui, _) = editor_on_sample(&root);
        let (first, second) = (root.join("SGTA400"), root.join("SGTA401"));
        for path in [&first, &second]
        {
            std::fs::write(path, gta_iv_package_fixture()).expect("write a GTA IV save");
        }
        ui.save_editor.comparison.choose(SavePlace::File(first.clone()), first);
        compare_until(&mut ui, |comparison| return comparison.error.is_some());
        let error = ui.save_editor.comparison.error.clone().unwrap_or_default();
        assert!(error.contains("cannot be compared") && ui.save_editor.comparison.other().is_none(), "{error}");

        ui.open_save_editor_for(&SavePlace::File(second.clone()), &second);
        compare_until(&mut ui, |comparison| return comparison.other().is_some());
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
