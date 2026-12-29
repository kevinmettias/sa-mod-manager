//! The first page of the Save Editor: what a player looks for in a save, by the
//! names its package gives them.

use eframe::egui::{self, vec2};
use super::super::super::window::{EditReview, SaveEditorLoaded, SaveEditorRow, SaveEditorState, SaveEditorTab, StagedEdits};
use super::super::cards::{CARD_GAP, card};
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::super::found_words::is_found_in;
use super::super::page_parts::{picker, told};
use super::super::search_field::search_field;
use super::super::scroll_fade::{end_exactly, fade_ends_on};
use super::field_rows::{ValueControl, save_editor_cell, save_editor_flag, save_editor_value, shown_value, typed_number, value_area};
use super::on_checklist::save_editor_on_checklist;
use super::{SAVE_EDITOR_LIST_HEIGHT, SAVE_EDITOR_ROW_HEIGHT, SaveEditorAction};
use crate::capabilities::save_sheet::{SheetField, SheetGroup, SheetValue, ValueNames, figure, share_of};
use crate::theme::{self, colors};

/// A group with more fields beside each other takes the whole width.
const NARROW_COLUMNS: usize = 2;

/// The room for a field: alone in its line, beside others, and in a group that
/// has the whole width.
const ONE_FIELD: f32 = 210.0;
const SEVERAL_FIELDS: f32 = 134.0;

/// A column of switches needs no more than its head does.
const SWITCHES: f32 = 72.0;

/// How much of it a field of figures gives to one with a list of names.
const NAMES_GAIN: f32 = 26.0;
const FIELD_OF_WHOLE: f32 = 232.0;

/// A name does not stand further than this from its fields.
const LONGEST_NAME: f32 = 300.0;

/// A line that is longer than this is one of a group with the whole width.
const WHOLE_WIDTH: f32 = 700.0;

/// The number at the end of a slider.
const NUMBER_WIDTH: f32 = 70.0;

/// Between a field and the way back to what the save has.
const FIELD_GAP: f32 = 2.0;

const NAMES_HEIGHT: f32 = 420.0;

/// A menu with more names than this has a field to search them, and is so wide at least.
const LONG_MENU: usize = 24;
const LONG_MENU_WIDTH: f32 = 260.0;

/// How much of a line a note under it takes.
const NOTE_SHARE: f32 = 0.6;

/// The lines that the title of a group and the room around it take.
const TITLE_LINES: f32 = 2.0;

/// So many groups stand beside each other on a page as wide as this. On a narrower one there
/// would be no room for the names of their values.
const LEAST_FOR_TWO: f32 = 880.0;
const LEAST_FOR_THREE: f32 = 1440.0;

/// What stands from top to bottom on the page.
enum Part<'s>
{
    Whole(&'s SheetGroup),
    /// The groups of each column. The ones on the right can be without any.
    Beside(Vec<Vec<&'s SheetGroup>>),
}

pub(super) fn save_editor_named_values(ui: &mut egui::Ui, editor: &mut SaveEditorState, action: &mut Option<SaveEditorAction>)
{
    let Some(loaded) = &editor.loaded else
    {
        return;
    };
    let words = editor.named_search.trim();
    let found = (!words.is_empty()).then(|| return loaded.sheet.matching(words, |address| return held(loaded, address)));
    if !words.is_empty()
    {
        save_editor_on_checklist(ui, loaded, words, action);
    }
    let sheet = found.as_ref().unwrap_or(&loaded.sheet);
    if sheet.groups.is_empty()
    {
        told(ui, "Nothing on this page is called that.");
        if labeled_button(ui, Icon::Search, "Search all fields for it", Weight::Plain).explained(&hints::save_editor::SEARCH_ALL).clicked()
        {
            let words = words.to_string();
            editor.show_in_list(&words);
        }
        return;
    }
    let mut page = NamedPage { loaded, review: &editor.review, edits: &mut editor.edits, sought: None };
    let height = ui.available_height().max(SAVE_EDITOR_LIST_HEIGHT);
    end_exactly(ui);
    let list = egui::ScrollArea::vertical().id_salt("save_editor_named_values").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        for part in parts(&sheet.groups, columns_on(ui.available_width()))
        {
            match part
            {
                Part::Whole(group) => page.group(ui, group),
                Part::Beside(sides) if sides.iter().skip(1).all(Vec::is_empty) => sides.into_iter().flatten().for_each(|group| page.group(ui, group)),
                Part::Beside(sides) => ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = CARD_GAP;
                    ui.columns(sides.len(), |columns| {
                        for (side, groups) in columns.iter_mut().zip(sides)
                        {
                            side.spacing_mut().item_spacing.x = 8.0;
                            // The columns stretch what stands in them, words too.
                            side.with_layout(egui::Layout::top_down(egui::Align::Min), |side| {
                                groups.into_iter().for_each(|group| page.group(side, group));
                            });
                        }
                    });
                }).inner,
            }
        }
    });
    let ground = colors(ui).window;
    fade_ends_on(ui, &list, ground);
    if let Some(address) = page.sought
    {
        editor.show_in_list(&address);
    }
}

/// What the save holds at an address.
pub(super) fn held<'l>(loaded: &'l SaveEditorLoaded, address: &str) -> Option<&'l str>
{
    return loaded.row(address).map(|row| return row.value.as_str());
}

/// How many groups stand beside each other on a page.
fn columns_on(page: f32) -> usize
{
    return match page
    {
        width if width >= LEAST_FOR_THREE => 3,
        width if width >= LEAST_FOR_TWO => 2,
        _ => 1,
    };
}

/// Put the groups on the page in their order: narrow ones beside each other in so many
/// columns, each in the one that is the shortest so far.
fn parts(groups: &[SheetGroup], columns: usize) -> Vec<Part<'_>>
{
    let mut parts = Vec::new();
    let mut heights = vec![0.0_f32; columns];
    for group in groups
    {
        if group.columns.len() > NARROW_COLUMNS
        {
            parts.push(Part::Whole(group));
            continue;
        }
        if !matches!(parts.last(), Some(Part::Beside(_)))
        {
            parts.push(Part::Beside(vec![Vec::new(); columns]));
            heights.fill(0.0);
        }
        if let Some(Part::Beside(sides)) = parts.last_mut()
            && let Some((side, height)) = sides.iter_mut().zip(&mut heights).min_by(|(_, one), (_, other)| return one.total_cmp(other))
        {
            side.push(group);
            *height += lines_of(group);
        }
    }
    return parts;
}

/// About how many lines a group takes.
fn lines_of(group: &SheetGroup) -> f32
{
    let notes = group.values.iter().map(|value| return &value.note).chain([&group.note]).filter(|note| return !note.is_empty()).count();
    let heads = if group.columns.is_empty() { TITLE_LINES } else { TITLE_LINES + 1.0 };
    // cast: allow a package names a few dozen values
    return heads + group.values.len() as f32 + notes as f32 * NOTE_SHARE;
}

impl SaveEditorState
{
    /// Show the values with these words on the page of the named ones, or the whole
    /// page rather than nothing.
    pub(in crate::views) fn search_named(&mut self, words: String)
    {
        let finds = self.loaded.as_ref().is_some_and(|loaded| {
            return !loaded.sheet.matching(&words, |address| return held(loaded, address)).groups.is_empty();
        });
        self.named_search = if finds { words } else { String::new() };
        self.tab = SaveEditorTab::Named;
    }

    /// List what has these words in its address or its meaning, among all the
    /// fields of the save.
    fn show_in_list(&mut self, words: &str)
    {
        self.tab = SaveEditorTab::Fields;
        self.search = words.to_string();
        self.block_filter = None;
        self.only_editable = false;
        self.only_changed = false;
    }
}

struct NamedPage<'e>
{
    loaded: &'e SaveEditorLoaded,
    review: &'e EditReview,
    edits: &'e mut StagedEdits,
    /// The field somebody wants to see among all the others.
    sought: Option<String>,
}

impl NamedPage<'_>
{
    fn group(&mut self, ui: &mut egui::Ui, group: &SheetGroup)
    {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let title = ui.label(theme::strong(ui, &group.name, theme::SUBTITLE_SIZE));
            title.explained(hints::save_editor::NAMED_GROUP.named(group.name.as_str()));
            if !group.note.is_empty()
            {
                told(ui, &group.note);
            }
            if !group.columns.is_empty()
            {
                heads(ui, group);
            }
            for value in &group.values
            {
                self.value(ui, group, value);
            }
        });
    }

    fn value(&mut self, ui: &mut egui::Ui, group: &SheetGroup, value: &SheetValue)
    {
        let (name_width, widths) = widths(ui, group);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = FIELD_GAP;
            self.name(ui, group, value, name_width);
            for (field, width) in value.fields.iter().zip(widths)
            {
                match field.as_ref().and_then(|field| return Some((field, self.loaded.row(&field.address)?)))
                {
                    Some((field, row)) => self.field(ui, field, row, width),
                    None =>
                    {
                        ui.allocate_space(vec2(width + FIELD_GAP + ICON_BUTTON_SIDE, SAVE_EDITOR_ROW_HEIGHT));
                    }
                }
            }
        });
        let problem = value.present().find_map(|field| return self.problem(field));
        if let Some(problem) = problem
        {
            let color = colors(ui).danger;
            let words = ui.add(egui::Label::new(egui::RichText::new(problem).size(theme::SMALL_SIZE).color(color)).wrap());
            words.explained(hints::save_editor::VALUE_UNFIT.refused(problem));
        }
        else if !value.note.is_empty()
        {
            told(ui, &value.note);
        }
    }

    /// What the value is called, with its unit. A right click leads to its fields.
    fn name(&mut self, ui: &mut egui::Ui, group: &SheetGroup, value: &SheetValue, width: f32)
    {
        let is_changed = value.present().any(|field| return self.edits.contains(&field.address));
        let colors = colors(ui);
        let loaded = self.loaded;
        let title = value.title(|address| return held(loaded, address));
        let mut words = egui::text::LayoutJob::default();
        let format = |size: f32, color: egui::Color32| return egui::TextFormat::simple(egui::FontId::proportional(size), color);
        words.append(title, 0.0, format(theme::BODY_SIZE, if is_changed { colors.accent } else { colors.text }));
        if !value.unit.is_empty()
        {
            words.append(&value.unit, 6.0, format(theme::SMALL_SIZE, colors.faint));
        }
        let (place, _) = ui.allocate_exact_size(vec2(width, SAVE_EDITOR_ROW_HEIGHT), egui::Sense::hover());
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        let mut name = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(layout));
        let name = name.add(egui::Label::new(words).truncate().sense(egui::Sense::click()));
        name.context_menu(|ui| {
            for (place, field) in value.fields.iter().enumerate()
            {
                let Some(field) = field else
                {
                    continue;
                };
                let column = group.columns.get(place).map(|column| return format!(" ({column})")).unwrap_or_default();
                let label = format!("Show it among all fields{column}");
                if ui.button(label.as_str()).explained(hints::save_editor::SHOW_AMONG_ALL.named(label.as_str())).clicked()
                {
                    self.sought = Some(field.address.clone());
                    ui.close_menu();
                }
            }
        });
        let known = value.present().find_map(|field| return loaded.row(&field.address)).map_or("", |row| return row.details.as_str());
        name.explained(hints::save_editor::NAMED_VALUE.named(title).about(known));
    }

    fn field(&mut self, ui: &mut egui::Ui, field: &SheetField, row: &SaveEditorRow, width: f32)
    {
        let effective = self.edits.get(&row.address).unwrap_or(&row.value).to_string();
        if !row.editable
        {
            let is_number = field.names.is_none() && field.called(&effective).is_none();
            let shown = if is_number { figure(&effective) } else { called(field, &effective) };
            let words = theme::muted(ui, shown.as_str());
            let cell = save_editor_cell(ui, width + FIELD_GAP + ICON_BUTTON_SIDE, words);
            cell.explained(hints::save_editor::LOOK_ONLY.now(shown));
            return;
        }
        let mut area = value_area(ui, &row.address, width);
        let limits = field.limits.zip(effective.parse::<f64>().ok());
        let control = match (field.names.as_deref(), limits)
        {
            _ if field.is_switch => save_editor_flag(&mut area, row, &effective),
            (Some(names), _) => name_choice(&mut area, row, (names, called(field, &effective)), &effective),
            (None, Some((limits, number))) => limited_number(&mut area, (field, row), limits, number),
            (None, None) => save_editor_value(&mut area, row, effective, self.problem(field).is_some()),
        };
        let along = self.loaded.along(&row.address);
        control.stage(row, &along, self.edits);
        control.response.explained(control.hint.refused(self.problem(field).unwrap_or_default()));
        self.way_back(ui, field, row, &along);
    }

    /// The button that brings back what the save has. Its place is kept, so that
    /// nothing moves when it shows.
    fn way_back(&mut self, ui: &mut egui::Ui, field: &SheetField, row: &SaveEditorRow, along: &[&SaveEditorRow])
    {
        if !self.edits.contains(&row.address)
        {
            ui.allocate_space(vec2(ICON_BUTTON_SIDE, ICON_BUTTON_SIDE));
            return;
        }
        let kept = called(field, &row.value);
        let said = hints::save_editor::BACK.named(format!("Back to {}", shown_value(&kept))).now(format!("The save has: {kept}"));
        if icon_button(ui, Icon::Undo, said).clicked()
        {
            self.edits.take_back(row, along);
        }
    }

    /// Why the save does not take what was typed, for the field or one that goes
    /// with it.
    fn problem(&self, field: &SheetField) -> Option<&str>
    {
        return std::iter::once(&field.address).chain(&field.also).find_map(|address| {
            return self.review.problems.get(address).map(|problem| return problem.trim_start_matches(address.as_str()).trim_start());
        });
    }
}

/// The room for a name and for each of the fields after it.
fn widths(ui: &egui::Ui, group: &SheetGroup) -> (f32, Vec<f32>)
{
    let line = ui.available_width();
    let count = group.columns.len().max(1);
    let fields = match count
    {
        _ if line > WHOLE_WIDTH => vec![FIELD_OF_WHOLE; count],
        1 => vec![ONE_FIELD],
        _ => fields_beside_each_other(group, count),
    };
    let taken: f32 = fields.iter().map(|field| return field + 2.0 * FIELD_GAP + ICON_BUTTON_SIDE).sum();
    return ((line - taken).clamp(0.0, LONGEST_NAME), fields);
}

/// What a column holds, as far as its width goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ColumnKind
{
    Names,
    Figures,
    Switches,
}

/// A name needs more room than a figure, so the one gives some to the other.
fn fields_beside_each_other(group: &SheetGroup, count: usize) -> Vec<f32>
{
    let kind_of = |place: usize| {
        let mut fields = group.values.iter().filter_map(|value| return value.fields.get(place)?.as_ref()).peekable();
        if fields.peek().is_some() && fields.clone().all(|field| return field.is_switch)
        {
            return ColumnKind::Switches;
        }
        return if fields.any(|field| return field.names.is_some()) { ColumnKind::Names } else { ColumnKind::Figures };
    };
    let kinds: Vec<ColumnKind> = (0..count).map(kind_of).collect();
    let of_kind = |wanted: ColumnKind| return kinds.iter().filter(|kind| return **kind == wanted).count();
    let (names, figures) = (of_kind(ColumnKind::Names), of_kind(ColumnKind::Figures));
    let gain = if figures == 0 { 0.0 } else { NAMES_GAIN };
    // cast: allow a group has a handful of columns
    let given = gain * names as f32 / figures.max(1) as f32;
    let width_of = |kind: ColumnKind| return match kind
    {
        ColumnKind::Names => SEVERAL_FIELDS + gain,
        ColumnKind::Figures => SEVERAL_FIELDS - given,
        ColumnKind::Switches => SWITCHES,
    };
    return kinds.into_iter().map(width_of).collect();
}

/// What the fields beside each other stand for.
fn heads(ui: &mut egui::Ui, group: &SheetGroup)
{
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = FIELD_GAP;
        let (name_width, widths) = widths(ui, group);
        ui.add_space(name_width + FIELD_GAP);
        for (column, width) in group.columns.iter().zip(widths)
        {
            let words = theme::muted(ui, column);
            save_editor_cell(ui, width + ICON_BUTTON_SIDE + FIELD_GAP, words).explained(hints::save_editor::COLUMN.named(column.as_str()));
        }
    });
}

/// A value by its name. A number that nobody named among those that are is
/// told as such.
fn called(field: &SheetField, value: &str) -> String
{
    return field.called(value).unwrap_or_else(|| {
        return if field.names.is_some() { format!("Number {value}") } else { value.to_string() };
    });
}

fn name_choice(ui: &mut egui::Ui, row: &SaveEditorRow, (names, shown): (&ValueNames, String), effective: &str) -> ValueControl
{
    let mut chosen = effective.to_string();
    let is_long = names.iter().count() > LONG_MENU;
    let search_id = ui.id().with(("save_editor_names_search", &row.address));
    let mut search: String = ui.data(|data| return data.get_temp(search_id)).unwrap_or_default();
    // A click into the search field is no choice.
    let closing = if is_long { egui::PopupCloseBehavior::CloseOnClickOutside } else { egui::PopupCloseBehavior::CloseOnClick };
    let menu = picker(("save_editor_names", &row.address))
        .width(ui.available_width())
        .height(NAMES_HEIGHT)
        .truncate()
        .close_behavior(closing)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            if is_long
            {
                ui.set_min_width(LONG_MENU_WIDTH);
                let field = search_field(ui, &mut search, LONG_MENU_WIDTH, &hints::save_editor::NAME_SEARCH);
                if ui.memory(|memory| return memory.focused().is_none())
                {
                    field.request_focus();
                }
            }
            let listed = named_with(names.iter(), &search);
            for (value, name) in &listed
            {
                if ui.selectable_value(&mut chosen, (*value).to_string(), *name).explained(hints::save_editor::CHOICE_ENTRY.named(*name)).clicked()
                {
                    ui.memory_mut(|memory| return memory.close_popup());
                }
            }
            if listed.is_empty()
            {
                ui.weak("None of the names has these words.").explained(&hints::save_editor::NAME_SEARCH);
            }
        });
    // The next time it opens with all names again.
    let is_open = menu.inner.is_some() && chosen == effective;
    ui.data_mut(|data| data.insert_temp(search_id, if is_open { search } else { String::new() }));
    let typed = (chosen != effective).then_some(chosen);
    return ValueControl { response: menu.response, typed, is_step: true, hint: &hints::save_editor::CHOICE };
}

/// The values whose names have every word of the search, all of them without one.
fn named_with<'n>(names: impl Iterator<Item = (&'n str, &'n str)>, search: &str) -> Vec<(&'n str, &'n str)>
{
    let words: Vec<&str> = search.split_whitespace().collect();
    return names.filter(|(_, name)| return words.iter().all(|word| return is_found_in(word, name))).collect();
}

/// How many decimals a number between these limits needs to be told from its
/// neighbours.
fn decimals(is_whole: bool, [least, most]: [f64; 2]) -> usize
{
    return match most - least
    {
        _ if is_whole => 0,
        range if range >= 100.0 => 0,
        range if range >= 10.0 => 1,
        _ => 2,
    };
}

/// A number with a slider from the least to the most. A save that has more or less keeps
/// it until somebody moves the slider. The number that stands for nothing to count is told
/// by its word.
fn limited_number(ui: &mut egui::Ui, (field, row): (&SheetField, &SaveEditorRow), limits: [f64; 2], mut number: f64) -> ValueControl
{
    let [least, most] = limits;
    let decimals = decimals(row.is_whole, limits);
    // The knob stands at the end of its bar when the value is the highest.
    ui.spacing_mut().item_spacing.x = 8.0;
    ui.spacing_mut().slider_width = (ui.available_width() - NUMBER_WIDTH - ui.spacing().item_spacing.x).max(40.0);
    ui.spacing_mut().interact_size.x = NUMBER_WIDTH;
    crate::theme::show_bar_of_slider(ui);
    let mut slider = egui::Slider::new(&mut number, least..=most).max_decimals(decimals).clamping(egui::SliderClamping::Edits);
    if field.none.is_some() || field.is_percent
    {
        slider = slider.custom_formatter(|number, _| {
            let number = rounded(number, decimals);
            return field.called(&number).unwrap_or(number);
        });
    }
    slider = slider.custom_parser(if field.is_percent { share_of } else { typed_number });
    let response = ui.add(slider);
    let typed = response.changed().then(|| return rounded(number, decimals));
    return ValueControl { response, typed, is_step: false, hint: &hints::save_editor::SLIDER };
}

/// A number with no more than these decimals, and without zeros at its end.
fn rounded(number: f64, decimals: usize) -> String
{
    let text = format!("{number:.decimals$}");
    if decimals == 0
    {
        return text;
    }
    return text.trim_end_matches('0').trim_end_matches('.').to_string();
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn group(name: &str, columns: usize, values: usize) -> SheetGroup
    {
        let value =
            SheetValue {
                name: "Money".to_string(),
                also_called: Vec::new(),
                called_by: None,
                when: Vec::new(),
                note: String::new(),
                unit: String::new(),
                fields: Vec::new(),
            };
        return SheetGroup {
            name: name.to_string(),
            note: String::new(),
            columns: vec!["Column".to_string(); columns],
            values: vec![value; values],
        };
    }

    #[test]
    fn narrow_groups_fill_the_shortest_column_and_wide_ones_stand_alone()
    {
        let groups = [group("a", 0, 9), group("b", 0, 3), group("c", 2, 2), group("wide", 3, 5), group("d", 0, 1)];
        let names = |groups: &[&SheetGroup]| return groups.iter().map(|group| return group.name.as_str()).collect::<Vec<_>>().join(" ");
        let words = |part: &Part<'_>| return match part
        {
            Part::Whole(group) => group.name.clone(),
            Part::Beside(sides) => sides.iter().map(|side| return names(side)).collect::<Vec<_>>().join(" | "),
        };
        let told = |page: f32| return parts(&groups, columns_on(page)).iter().map(words).collect::<Vec<String>>();
        assert_eq!(told(1028.0), ["a | b c", "wide", "d | "]);
        assert_eq!(told(1588.0), ["a | b | c", "wide", "d |  | "]);
        assert_eq!(told(712.0), ["a b c", "wide", "d"], "nothing stands beside another on a small page");
    }

    #[test]
    fn a_column_of_switches_leaves_its_room_to_the_names()
    {
        let field = |is_switch: bool| {
            return Some(SheetField { address: "a".to_string(), also: Vec::new(), limits: None, none: None, is_percent: false, names: None, is_switch });
        };
        let mut weapons = group("Weapons", 2, 3);
        for value in &mut weapons.values
        {
            value.fields = vec![field(false), field(true)];
        }
        assert_eq!(fields_beside_each_other(&weapons, 2), [SEVERAL_FIELDS, SWITCHES]);
        assert_eq!(fields_beside_each_other(&group("empty", 2, 3), 2), [SEVERAL_FIELDS, SEVERAL_FIELDS]);
    }

    #[test]
    fn a_long_menu_lists_the_names_with_every_word()
    {
        let names = [("0", "Empty"), ("596", "Police Car (Los Santos)"), ("597", "Police Car (San Fierro)"), ("599", "Police Ranger")];
        let found = |search: &str| return named_with(names.into_iter(), search).into_iter().map(|(value, _)| return value.to_string()).collect::<Vec<_>>();
        assert_eq!(found(""), ["0", "596", "597", "599"]);
        assert_eq!(found("police car"), ["596", "597"]);
        assert_eq!(found("fierro pol"), ["597"], "in any order");
        assert!(found("hydra").is_empty());
    }

    #[test]
    fn a_number_keeps_the_decimals_its_limits_need()
    {
        assert_eq!(rounded(523.4, decimals(false, [0.0, 1000.0])), "523");
        assert_eq!(rounded(0.151, decimals(false, [0.0, 1.0])), "0.15");
        assert_eq!(rounded(1.0, decimals(false, [0.0, 1.0])), "1");
        assert_eq!(rounded(3.0, decimals(true, [0.0, 5.0])), "3");
    }
}
