//! The Save Editor's Compare tab: the fields in which another save differs, and
//! taking its values over as staged edits.

use eframe::egui::{self, Align, Layout, Margin};
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::save_picker::told_of_save;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{counted, notice_with, picker, told, told_line};
use super::super::search_field::search_field;
use super::super::switch::switch_line;
use super::super::super::window::{
    FieldDifference, SaveCandidate, SaveComparison, SaveEditorLoaded, SaveEditorState, SaveTitles, StagedEdits,
};
use super::edit_controls::group_choice;
use super::field_rows::{save_editor_address, save_editor_cell, save_editor_line, save_editor_list};
use super::value_check::{field_names, value_problem};
use super::{
    SAVE_EDITOR_ADDRESS_WIDTH, SAVE_EDITOR_ROW_HEIGHT, SAVE_EDITOR_VALUE_WIDTH, SaveEditorAction,
};
use crate::theme::{self, colors};
use std::collections::BTreeMap;

const PICKER_WIDTH: f32 = 380.0;

const SEARCH_WIDTH: f32 = 260.0;

const TAKE_WIDTH: f32 = 82.0;

/// The longest list of fields that "Take all" takes over without a search or a group:
/// two playthroughs differ in thousands of fields, and half of each is neither. The
/// values with a name stand for themselves, so any number of them can be taken.
const TAKEN_UNSEARCHED: usize = 50;

fn can_take_all(open: usize, is_by_name: bool, is_narrowed: bool) -> bool
{
    return open > 0 && (is_by_name || is_narrowed || open <= TAKEN_UNSEARCHED);
}

/// Why the button for the whole list is off; empty when it can be pressed.
fn why_not_all(open: usize, can_take_all: bool) -> String
{
    return match (can_take_all, open)
    {
        (true, _) => String::new(),
        (false, 0) => "Nothing that is listed can be taken, or all of it is taken already".to_string(),
        (false, _) => format!(
            "More than {TAKEN_UNSEARCHED} fields could be taken. Search for something or choose a group first, so that only what belongs together is taken"
        ),
    };
}

pub(super) fn save_editor_compare_tab(ui: &mut egui::Ui, editor: &mut SaveEditorState, titles: &SaveTitles, action: &mut Option<SaveEditorAction>)
{
    let Some(loaded) = &editor.loaded else
    {
        return;
    };
    let comparison = &mut editor.comparison;
    other_save(ui, comparison, titles, action);
    if let Some(error) = &comparison.error
    {
        let color = colors(ui).danger;
        notice_with(ui, Icon::Warning, color, |ui| {
            ui.add(egui::Label::new(error.as_str()).wrap()).explained(&hints::save_editor::COMPARE_FAILED);
        });
    }
    if comparison.other().is_none()
    {
        if comparison.chosen().is_some() && comparison.is_loading()
        {
            told_line(ui, "Reading the other save…").explained(&hints::save_editor::COMPARE_READING);
        }
        else
        {
            told(ui, "Choose another save to see which fields differ, and take over the values you want.");
        }
        return;
    }
    ui.horizontal(|ui| {
        let hint = if comparison.is_by_name() { &hints::save_editor::SEARCH_VALUES } else { &hints::save_editor::SEARCH_DIFFERENT };
        search_field(ui, &mut comparison.search, SEARCH_WIDTH, hint);
        if !comparison.is_by_name()
        {
            group_choice(ui, "save_editor_compare_group", &loaded.groups, &mut comparison.block_filter);
        }
        switch_line(ui, &mut comparison.only_editable, "Only what can be taken").explained(&hints::save_editor::ONLY_TAKEN);
        if comparison.has_names()
        {
            switch_line(ui, &mut comparison.every_field, "Every field").explained(&hints::save_editor::EVERY_FIELD);
        }
    });
    comparison.list(loaded, &editor.edits);
    let comparison = &editor.comparison;
    let (listed, open) = (comparison.listed_count(), comparison.open_count());
    ui.horizontal(|ui| {
        let total = comparison.compared().len();
        let thing = if comparison.is_by_name() { "value" } else { "field" };
        let fields = if total == 1 { format!("1 {thing} differs") } else { format!("{total} {thing}s differ") };
        let title = if listed == total { fields } else { format!("{fields}, {listed} shown") };
        ui.label(theme::strong(ui, title, theme::BODY_SIZE)).explained(&hints::save_editor::DIFFERENCES);
        let is_narrowed = !comparison.search.trim().is_empty() || (!comparison.is_by_name() && comparison.block_filter.is_some());
        let can_take_all = can_take_all(open, comparison.is_by_name(), is_narrowed);
        let label = take_all_label(open);
        let take_all = ui.add_enabled_ui(can_take_all, |ui| return labeled_button(ui, Icon::Import, &label, Weight::Plain));
        let said = hints::save_editor::TAKE_ALL.named(label.as_str()).refused(why_not_all(open, can_take_all));
        if take_all.inner.explained(said).clicked()
        {
            *action = Some(SaveEditorAction::Take(comparison.open().cloned().collect()));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let about = if comparison.is_by_name()
            {
                format!("{} in all, counters and places among them", counted(comparison.differences().len(), "field differs", "fields differ"))
            }
            else
            {
                "Only fields that the editor lists are compared".to_string()
            };
            let words = theme::muted(ui, about.as_str());
            ui.add(egui::Label::new(words).truncate()).explained(hints::save_editor::ALL_DIFFERENCES.now(about));
        });
    });
    let columns = Columns::of(ui.available_width());
    if listed > 0
    {
        headings(ui, if comparison.is_by_name() { &hints::save_editor::HEAD_VALUE } else { &hints::save_editor::HEAD_FIELD }, columns);
    }
    save_editor_list(ui, "save_editor_compare", listed, |ui, range| {
        for difference in range.filter_map(|line| return comparison.listed(line))
        {
            compared_line(ui, (difference, columns), loaded, &editor.edits, action);
        }
    });
}

fn take_all_label(count: usize) -> String
{
    return match count
    {
        0 => "Take all values".to_string(),
        1 => "Take 1 value".to_string(),
        _ => format!("Take {count} values"),
    };
}

/// The save to compare with: one of the profile's, or a file.
fn other_save(ui: &mut egui::Ui, comparison: &SaveComparison, titles: &SaveTitles, action: &mut Option<SaveEditorAction>)
{
    ui.horizontal(|ui| {
        ui.label(theme::muted(ui, "Compare with")).explained(&hints::save_editor::COMPARE_WITH);
        let chosen = comparison.chosen();
        let listed = comparison.candidates().iter().find(|candidate| return Some(&candidate.place) == chosen);
        let selected = match (listed, chosen)
        {
            (Some(candidate), _) => candidate_label(candidate, titles),
            (None, Some(place)) => told_of_save(titles, place, comparison.chosen_unix()),
            (None, None) => "another save".to_string(),
        };
        let picker = picker("save_editor_compare_with")
            .width(PICKER_WIDTH)
            .selected_text(selected)
            .show_ui(ui, |ui| {
                if comparison.candidates().is_empty()
                {
                    let words = if comparison.is_loading() { "The saves of this profile are being looked up…" } else { "No other save of this profile was found." };
                    ui.label(theme::muted(ui, words));
                }
                for candidate in comparison.candidates()
                {
                    let label = candidate_label(candidate, titles);
                    let line = ui.selectable_label(Some(&candidate.place) == chosen, label.as_str());
                    if line.explained(hints::save_editor::COMPARE_SAVE.named(label).about(candidate.place.describe())).clicked()
                    {
                        *action = Some(SaveEditorAction::CompareWith(candidate.place.clone(), candidate.shown.clone()));
                    }
                }
            });
        let now = chosen.map(|place| return place.describe()).unwrap_or_default();
        picker.response.explained(hints::save_editor::COMPARE_WITH.now(now));
        if labeled_button(ui, Icon::Folder, "Choose a file…", Weight::Plain).explained(&hints::save_editor::COMPARE_FILE).clicked()
            && let Some(path) = rfd::FileDialog::new().set_title("Select a save to compare with").pick_file()
        {
            *action = Some(SaveEditorAction::CompareWith(path.clone().into(), path));
        }
        if comparison.is_loading()
        {
            let is_reading = chosen.is_some() && comparison.other().is_none() && comparison.error.is_none();
            let now = if is_reading { "The chosen save is being read" } else { "The saves to choose from are being looked up" };
            ui.spinner().explained(hints::save_editor::COMPARE_READING.now(now));
        }
    });
}

fn candidate_label(candidate: &SaveCandidate, titles: &SaveTitles) -> String
{
    let told = told_of_save(titles, &candidate.place, candidate.written_unix);
    return format!("{told}{}", if candidate.is_edited { "  (edited here)" } else { "" });
}

/// How wide the name of what differs and each of its two values are, and whether the group
/// it belongs to has room behind them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Columns
{
    name: f32,
    value: f32,
    has_group: bool,
}

impl Columns
{
    /// The columns of a page so wide. Where they do not fit, all of them give way alike.
    fn of(page: f32) -> Self
    {
        /// The edges of the plate and the gaps between the columns.
        const AROUND: f32 = 78.0;
        const LEAST_GROUP: f32 = 110.0;
        let whole = SAVE_EDITOR_ADDRESS_WIDTH + 2.0 * SAVE_EDITOR_VALUE_WIDTH;
        let room = page - TAKE_WIDTH - AROUND;
        let share = (room / whole).clamp(0.4, 1.0);
        return Self { name: SAVE_EDITOR_ADDRESS_WIDTH * share, value: SAVE_EDITOR_VALUE_WIDTH * share, has_group: room >= whole + LEAST_GROUP };
    }
}

fn headings(ui: &mut egui::Ui, first: &Hint, columns: Columns)
{
    // As far in as the lines below, that stand on a plate.
    let margin = Margin { left: 15, right: 0, top: 0, bottom: 0 };
    egui::Frame::new().inner_margin(margin).show(ui, |ui| ui.horizontal(|ui| {
        for (width, hint) in [
            (columns.name, first),
            (columns.value, &hints::save_editor::OPENED),
            (columns.value, &hints::save_editor::OTHER),
        ]
        {
            let name = theme::muted(ui, hint.name);
            save_editor_cell(ui, width, name).explained(hint);
        }
    }));
}

/// What is known of a difference that has a name: its address, unless the details
/// begin with it, and the details.
fn about_difference(address: &str, details: &str) -> String
{
    return if details.lines().next() == Some(address) { details.to_string() } else { format!("{address}\n{details}").trim_end().to_string() };
}

fn compared_line(
    ui: &mut egui::Ui,
    (difference, columns): (&FieldDifference, Columns),
    loaded: &SaveEditorLoaded,
    edits: &StagedEdits,
    action: &mut Option<SaveEditorAction>,
)
{
    let row = difference.row.and_then(|index| return loaded.rows.get(index));
    let details = row.map_or("", |row| return row.details.as_str());
    let value = |ui: &mut egui::Ui, hint: &Hint, value: Option<&str>| {
        let (words, now) = match value
        {
            Some(value) => (egui::RichText::new(value).size(theme::SMALL_SIZE), value),
            None => (theme::muted(ui, "not in this save"), "This save has no such value"),
        };
        save_editor_cell(ui, columns.value, words).explained(hint.now(now));
    };
    save_editor_line(ui, |ui| {
        if let Some(named) = &difference.named
        {
            let name = theme::strong(ui, named.name.as_str(), theme::SMALL_SIZE);
            let said = hints::save_editor::DIFFERENT.named(named.name.as_str()).about(about_difference(&difference.address, details));
            save_editor_cell(ui, columns.name, name).explained(said);
            value(ui, &hints::save_editor::OPENED, named.ours.as_deref());
            value(ui, &hints::save_editor::OTHER, named.theirs.as_deref());
        }
        else
        {
            let said = hints::save_editor::DIFFERENT.named(difference.address.as_str()).about(details);
            save_editor_address(ui, &difference.address, None, columns.name).explained(said);
            value(ui, &hints::save_editor::OPENED, row.map(|row| return row.value.as_str()));
            value(ui, &hints::save_editor::OTHER, difference.theirs.as_deref());
        }
        ui.allocate_ui(egui::vec2(TAKE_WIDTH, SAVE_EDITOR_ROW_HEIGHT), |ui| {
            ui.set_min_width(TAKE_WIDTH);
            if let Some(refusal) = difference.refusal
            {
                ui.label(theme::muted(ui, "cannot")).explained(hints::save_editor::CANNOT.refused(refusal));
            }
            else if difference.is_staged(edits)
            {
                ui.label(theme::muted(ui, "taken")).explained(&hints::save_editor::TAKEN);
            }
            else if labeled_button(ui, Icon::Import, "Take", Weight::Plain).explained(&hints::save_editor::TAKE).clicked()
            {
                *action = Some(SaveEditorAction::Take(vec![difference.clone()]));
            }
        });
        if !columns.has_group
        {
            return;
        }
        if let Some(named) = &difference.named
        {
            let group = ui.add(egui::Label::new(theme::muted(ui, named.group.as_str())).truncate());
            group.explained(hints::save_editor::DIFFERENT_GROUP.named(named.group.as_str()));
        }
        else if let Some(note) = row.map(|row| return row.note.as_str()).filter(|note| return !note.is_empty())
        {
            ui.add(egui::Label::new(theme::muted(ui, note)).truncate()).explained(hints::save_editor::MEANING.about(details));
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
    let mut taken = BTreeMap::new();
    for difference in wanted
    {
        let Some(value) = difference.theirs.as_ref().filter(|_| return difference.refusal.is_none()) else
        {
            continue;
        };
        if value_problem(loaded, &difference.address, value).is_some()
        {
            refused.push(loaded.called(&difference.address));
            continue;
        }
        // What the game keeps the same as this field takes the value too.
        taken.extend(loaded.along(&difference.address).iter().map(|row| return (row.address.clone(), row.staged(value))));
        taken.insert(difference.address.clone(), Some(value.clone()));
    }
    let label = match loaded.count(taken.keys().map(String::as_str))
    {
        1 => format!("{} from the other save", taken.keys().next().map(|address| return loaded.called(address)).unwrap_or_default()),
        count => format!("{count} values from the other save"),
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
        let named = ui.save_editor.comparison.compared().to_vec();
        let [by_name] = named.as_slice() else { panic!("the money and the money on the screen are one to a player: {named:?}") };
        let told = by_name.named.as_ref().expect("a name");
        assert_eq!((told.group.as_str(), told.name.as_str(), told.ours.as_deref()), ("Player", "Money", Some("$7,654,321")));
        assert_eq!((&by_name.address, &by_name.theirs, by_name.refusal), (&found.address, &found.theirs, None));
        ui.save_editor.comparison.every_field = true;
        assert_eq!(ui.save_editor.comparison.compared(), differences.as_slice());

        take_differences(&mut ui.save_editor, std::slice::from_ref(found));
        assert_eq!(ui.save_editor.edits.get("player_info.money").map(str::to_string), money);
        assert_eq!(ui.save_editor.edits.undo_label(), Some("Money from the other save"));
        assert_eq!(ui.save_editor.edits.get("player_info.money_on_screen").map(str::to_string), money, "the game keeps both the same");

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
    fn the_button_of_a_line_stays_in_sight_on_a_small_page()
    {
        let whole = Columns { name: SAVE_EDITOR_ADDRESS_WIDTH, value: SAVE_EDITOR_VALUE_WIDTH, has_group: true };
        assert_eq!(Columns::of(1028.0), whole);
        assert_eq!(Columns::of(840.0), Columns { has_group: false, ..whole }, "the group is the first to go");
        let small = Columns::of(712.0);
        assert!(small.name + 2.0 * small.value + TAKE_WIDTH < 712.0 - 48.0 && small.name > 200.0, "{small:?}");
    }

    #[test]
    fn a_long_list_is_taken_as_a_whole_only_when_its_values_have_names()
    {
        assert!(can_take_all(55, true, false));
        assert!(!can_take_all(55, false, false) && can_take_all(55, false, true) && can_take_all(TAKEN_UNSEARCHED, false, false));
        assert!(!can_take_all(0, true, true), "there is nothing to take");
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
