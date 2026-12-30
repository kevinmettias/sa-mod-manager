//! The categories beside the map: how much of each is done, and which of them
//! are drawn.

use eframe::egui::{self, Color32, CornerRadius, Rect, pos2, vec2};
use super::MapAction;
use super::card_beside::said_beside;
use super::markers::look_of;
use super::next_places::{NextUp, next_above, next_below, next_in_one_line};
use super::pointed::light_row;
use super::super::cards::fold;
use super::super::compact_text::{as_sentence, fits_in, why_unknown, with_its_end};
use super::super::found_words::with_found;
use super::super::completion_tab::goal_star;
use super::super::hint::{Explained, Hint, are_names_only};
use super::super::hints::map_lists as hints;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, icon_toggle};
use super::super::progress_marks::{paint_bar, share_of};
use super::super::state_marks::Standing;
use super::super::scroll_fade::{end_exactly, fade_ends};
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, ShownMap};
use crate::capabilities::progress::{Availability, CategoryProgress, GameGain, ItemStanding};
use crate::capabilities::search_words::SearchWords;
use crate::capabilities::world_map::regions::Tally;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const ROW_HEIGHT: f32 = 40.0;
const TILE_SIDE: f32 = 24.0;

/// Between the buttons for all categories.
const TOOLS_GAP: f32 = 2.0;

/// The room of the eye at the right of a row.
const EYE_ROOM: f32 = 26.0;
/// The room of the word that shows one category alone.
const ONLY_ROOM: f32 = 46.0;

/// About the room that the figures of a category take beside its name.
const FIGURES_ROOM: f32 = 116.0;

const LOCK_SIDE: f32 = 14.0;

/// The word after a count of what can be done now. Only that count is in the accent
/// colour, so that it means the same with every filter.
pub(super) const NOW: &str = "now";

/// One category in the list.
pub(super) struct ListedCategory<'m>
{
    report: &'m CategoryProgress,
    /// How much of it is done, in the chosen region.
    tally: Tally,
    /// The count beside its figures, with the word after it: of what the filters look
    /// for, or of what can be done now.
    counted: Option<(usize, &'static str)>,
    /// All that can be done now of it is taken back again by the story.
    is_in_vain: bool,
    /// What opens first, where nothing that is left of it can be done yet.
    opens: Option<&'m ItemStanding>,
}

/// What stands between the name of a category and its figures.
pub(super) enum Beside<'w>
{
    Nothing,
    Count(usize, &'w str),
    /// A quiet word in place of a count.
    Word(&'w str),
    /// All that is left has to wait.
    Lock,
}

/// What one look over the markers tells the list beside the map: which categories still
/// have something that can be done now, what opens first in those where nothing can, and
/// whether the package says anything about when a place can be done.
struct MarkerConditions<'m>
{
    lasting: HashSet<&'m str>,
    closed: HashMap<&'m str, &'m ItemStanding>,
    tells_when: bool,
    /// How many of each category the filters let through, whatever its state.
    wanted: BTreeMap<&'m str, usize>,
    /// How many of each category can be done now, among those the filters let through.
    now: BTreeMap<&'m str, usize>,
    /// How many markers the map shows, in categories that are shown.
    shown: usize,
}

impl<'m> MarkerConditions<'m>
{
    fn of(panel: &MapPanelState, map: &'m ShownMap, needs_closed: bool) -> Self
    {
        let away = |standing: &ItemStanding| return if let Availability::Later(waiting) = &standing.availability { waiting.away } else { usize::MAX };
        let wants_now = counts_now(panel, true);
        let wants_wanted = panel.wanted_word().is_some();
        let mut lasting = HashSet::new();
        let mut first: HashMap<&str, Option<&ItemStanding>> = HashMap::new();
        let mut tells_when = false;
        let mut wanted: BTreeMap<&str, usize> = BTreeMap::new();
        let mut now: BTreeMap<&str, usize> = BTreeMap::new();
        let mut shown = 0_usize;
        let search = panel.search.trim();
        let words = (!search.is_empty()).then(|| return SearchWords::new(search));
        for marker in &map.model.markers
        {
            tells_when |= marker.standing.is_some();
            let standing = Standing::of(marker);
            let can_be_done_now = marker.can_be_done_now();
            let is_through = panel.lets_through_with(map, marker, words.as_ref());
            if is_through && panel.shows_category(marker.category.as_str())
            {
                shown = shown.saturating_add(1);
            }
            if wants_wanted && is_through
            {
                let count = wanted.entry(marker.category.as_str()).or_default();
                *count = count.saturating_add(1);
            }
            if can_be_done_now
            {
                if standing != Standing::InVain
                {
                    lasting.insert(marker.category.as_str());
                }
                if wants_now && is_through
                {
                    let count = now.entry(marker.category.as_str()).or_default();
                    *count = count.saturating_add(1);
                }
            }
            if !needs_closed
            {
                continue;
            }
            let opening = match standing
            {
                Standing::Done | Standing::Missed => continue,
                Standing::Open | Standing::Unknown | Standing::InVain => None,
                Standing::Later => marker.standing.as_ref(),
            };
            let nearer = |known: Option<&'_ ItemStanding>| return known.is_some_and(|known| return opening.is_some_and(|opening| return away(known) <= away(opening)));
            let entry = first.entry(marker.category.as_str()).or_insert(opening);
            if !nearer(*entry) && entry.is_some()
            {
                *entry = opening;
            }
        }
        let closed = first.into_iter().filter_map(|(category, opening)| return Some((category, opening?))).collect();
        return Self { lasting, closed, tells_when, wanted, now, shown };
    }
}

/// The categories to list. In a region these are the ones it has something of.
pub(super) struct ListedCategories<'m>
{
    /// The goals of the player come first, until they are complete.
    pub(super) fitting: Vec<ListedCategory<'m>>,
    /// How many of those are such goals.
    pub(super) goals: usize,
    /// The filters let nothing of these through.
    pub(super) idle: Vec<ListedCategory<'m>>,
    /// How many markers the map shows, in categories that are shown.
    pub(super) shown: usize,
}

impl<'m> ListedCategories<'m>
{
    pub(super) fn of(panel: &MapPanelState, map: &'m ShownMap) -> Self
    {
        let wants_open = panel.only_missing || panel.only_now;
        let tallies = panel.region.as_ref().map(|region| return (region, map.model.regions()));
        // In one region something else may open first.
        let conditions = MarkerConditions::of(panel, map, tallies.is_none());
        let wanted = panel.wanted_word().map(|_| return conditions.wanted);
        let now = counts_now(panel, conditions.tells_when).then_some(conditions.now);
        let lasting = conditions.lasting;
        let closed = conditions.closed;
        let mut listed = Self { fitting: Vec::new(), goals: 0, idle: Vec::new(), shown: conditions.shown };
        for layer in &map.model.layout.layers
        {
            let Some(report) = map.model.progress.categories.iter().find(|report| return report.id == layer.category) else
            {
                continue;
            };
            let tally = match &tallies
            {
                Some((region, tallies)) => tallies.cell(region, &layer.category),
                None => Tally::from(report),
            };
            if tallies.is_some() && tally.total == 0
            {
                continue;
            }
            let wanted = wanted.as_ref().map(|counts| {
                let count = counts.get(layer.category.as_str()).copied().unwrap_or(0);
                return if wants_open { left_of(report, count) } else { count };
            });
            let part = if wanted == Some(0) { &mut listed.idle } else { &mut listed.fitting };
            let counted = match &now
            {
                Some(counts) => counts.get(layer.category.as_str()).map(|count| return (*count, NOW)),
                None => wanted.filter(|count| return *count > 0).zip(panel.wanted_word()),
            };
            let is_in_vain = matches!(counted, Some((1.., NOW))) && !lasting.contains(layer.category.as_str());
            part.push(ListedCategory { report, tally, counted, is_in_vain, opens: closed.get(layer.category.as_str()).copied() });
        }
        let is_ahead = |category: &ListedCategory<'_>| {
            let report = category.report;
            return panel.goals.contains(&report.id) && report.done < report.total;
        };
        listed.fitting.sort_by_key(|category| return !is_ahead(category));
        listed.goals = listed.fitting.iter().filter(|category| return is_ahead(category)).count();
        return listed;
    }

    /// How many there are, and first how many of them are shown where some are not.
    pub(super) fn counted(&self, panel: &MapPanelState) -> String
    {
        let shown = self.fitting.iter().filter(|category| return !panel.hidden_categories.contains(&category.report.id)).count();
        let all = self.fitting.len();
        return if shown == all { all.to_string() } else { format!("{shown}/{all}") };
    }
}

/// Whether the list counts what can be done now. What is left is told by the figures
/// of a category, so the filter "Missing" alone does not count that once more.
fn counts_now(panel: &MapPanelState, tells_when: bool) -> bool
{
    let looks_for_some = panel.person.is_some() || !panel.search.trim().is_empty();
    return !panel.only_now && !looks_for_some && tells_when;
}

/// How much is left of `items` items that the filters let through. Where the save
/// only counts a category, they let every item through while one is missing.
fn left_of(report: &CategoryProgress, items: usize) -> usize
{
    return Tally::of_counted(report, items).map_or(items, |tally| return tally.left());
}

/// The title over the categories that the filters let nothing of through.
fn idle_title(panel: &MapPanelState, count: usize) -> String
{
    let what = match panel.wanted_word()
    {
        Some(NOW) => "Nothing to do now",
        Some("left") => "Nothing left",
        _ => "Nothing found",
    };
    return format!("{what} ({count})");
}

pub(super) fn category_list(
    ui: &mut egui::Ui,
    panel: &mut MapPanelState,
    map: &ShownMap,
    listed: &ListedCategories<'_>,
) -> Option<MapAction>
{
    // cast: allow a game has a few dozen categories
    let next_up = NextUp::within(ui.available_height(), map.model.layout.layers.len() as f32 * (ROW_HEIGHT + 2.0));
    let next = match next_up
    {
        NextUp::Above => next_above(ui, panel, map),
        NextUp::InOneLine => next_in_one_line(ui, panel, map),
        NextUp::Below | NextUp::Nowhere => None,
    };
    end_exactly(ui);
    let rows = egui::ScrollArea::vertical().id_salt("map_categories").auto_shrink([false, false]).min_scrolled_height(0.0);
    let drawn = rows.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut turned = None;
        for (index, category) in listed.fitting.iter().enumerate()
        {
            if index == listed.goals && index > 0
            {
                goals_end(ui);
            }
            turned = category_row(ui, panel, map, category).or(turned.take());
        }
        if !listed.idle.is_empty()
        {
            ui.add_space(6.0);
            let title = idle_title(panel, listed.idle.len());
            let folded = fold(theme::muted(ui, title.as_str())).id_salt("map_idle_categories").show_unindented(ui, |ui| {
                for category in &listed.idle
                {
                    turned = category_row(ui, panel, map, category).or(turned.take());
                }
            });
            folded.header_response.explained(hints::IDLE_KINDS.named(title));
        }
        return (next_up == NextUp::Below).then(|| return next_below(ui, panel, map)).flatten().or(turned);
    });
    fade_ends(ui, &drawn);
    return drawn.inner.or(next);
}

/// The buttons for all the categories, from the right: the eye that hides or shows every
/// one, and the star for the goals.
pub(super) fn category_tools(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, listed: &ListedCategories<'_>)
{
    ui.spacing_mut().item_spacing.x = TOOLS_GAP;
    let is_any_hidden = !panel.hidden_categories.is_empty();
    let (icon, hint) = if is_any_hidden { (Icon::EyeOff, &hints::SHOW_EVERY_KIND) } else { (Icon::Eye, &hints::HIDE_EVERY_KIND) };
    if icon_toggle(ui, icon, hint, is_any_hidden).clicked()
    {
        if is_any_hidden
        {
            panel.hidden_categories.clear();
        }
        else
        {
            let all = listed.fitting.iter().chain(&listed.idle);
            panel.hidden_categories.extend(all.map(|category| return category.report.id.clone()));
        }
    }
    goals_alone(ui, panel, map);
}

/// The width of these buttons.
pub(super) fn tools_width(panel: &MapPanelState, map: &ShownMap) -> f32
{
    return if goals_of(panel, map).is_empty() { ICON_BUTTON_SIDE } else { ICON_BUTTON_SIDE * 2.0 + TOOLS_GAP };
}

/// The categories of this map that the player gave a star.
fn goals_of(panel: &MapPanelState, map: &ShownMap) -> Vec<String>
{
    let layers = map.model.layout.layers.iter().filter(|layer| return panel.goals.contains(&layer.category));
    return layers.map(|layer| return layer.category.clone()).collect();
}

/// The switch that leaves only the goals on the map, where the player has some.
fn goals_alone(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap)
{
    let goals = goals_of(panel, map);
    if goals.is_empty()
    {
        return;
    }
    let others = map.categories_but(&goals);
    let is_so = panel.hidden_categories == others;
    let now = if is_so { "Only your goals are shown. A click shows every category again" } else { "" };
    if icon_toggle(ui, Icon::StarFilled, hints::GOALS_ALONE.now(now), is_so).clicked()
    {
        panel.hidden_categories = if is_so { BTreeSet::new() } else { others };
    }
}

/// The line between the goals and the rest.
fn goals_end(ui: &mut egui::Ui)
{
    let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), egui::Sense::hover());
    ui.painter().hline(line.x_range().shrink(8.0), line.center().y, egui::Stroke::new(1.0_f32, colors(ui).line));
    response.explained(&hints::GOALS_END);
}

/// One category: a click shows or hides its markers, and one on its star makes it a goal.
fn category_row(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, listed: &ListedCategory<'_>) -> Option<MapAction>
{
    let (report, tally) = (listed.report, listed.tally);
    let category = &report.id;
    let is_shown = !panel.hidden_categories.contains(category);
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), egui::Sense::click());
    response.widget_info(|| {
        return egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, is_shown, &report.name);
    });
    if !ui.is_rect_visible(row)
    {
        return None;
    }
    let is_near = ui.rect_contains_pointer(row) || response.has_focus();
    let colors = colors(ui);
    // What the pointer is on, on the map, shows here which category it belongs to.
    if panel.under_pointer.iter().any(|key| return key.category == *category)
    {
        light_row(ui, row);
    }
    if is_near
    {
        ui.painter().rect_filled(row, CornerRadius::same(theme::CONTROL_CORNER), colors.hovered);
        panel.pointed_category = Some(category.clone());
    }
    let inner = row.shrink2(vec2(8.0, 5.0));
    let mut painter = ui.painter().clone();
    if !is_shown
    {
        painter.set_opacity(0.42);
    }
    let tile = Rect::from_center_size(pos2(inner.left() + TILE_SIDE / 2.0, row.center().y), egui::Vec2::splat(TILE_SIDE));
    look_of(map, category).paint_tile(&painter, tile);

    let eye = pos2(inner.right() - 8.0, row.center().y);
    if is_near || !is_shown
    {
        let icon = if is_shown { Icon::Eye } else { Icon::EyeOff };
        icon.paint(ui.painter(), eye, 16.0, if is_near { colors.text } else { colors.faint });
    }
    let has_positions = map.model.markers.iter().any(|marker| return marker.category == *category && marker.world.is_some());
    let only = Rect::from_center_size(pos2(inner.right() - EYE_ROOM - ONLY_ROOM / 2.0, row.center().y), vec2(ONLY_ROOM, 24.0));
    let left = tile.right() + 10.0;
    let right = match (is_near, is_shown)
    {
        (true, _) => only.left() - 6.0,
        (false, true) => inner.right(),
        (false, false) => inner.right() - EYE_ROOM,
    };

    let room = Rect::from_x_y_ranges(left..=right, row.y_range());
    let beside = match (listed.counted, listed.opens)
    {
        (Some(_), _) if listed.is_in_vain => Beside::Word(Standing::InVain.word()),
        (Some((count, word)), _) => Beside::Count(count, word),
        (None, Some(_)) => Beside::Lock,
        (None, None) => Beside::Nothing,
    };
    tally_line(ui, &painter, room, &report.name, &tally, beside, if is_near { colors.pressed } else { colors.line });

    if is_near && only_button(ui, only, &hints::ONLY).clicked()
    {
        panel.hidden_categories = map.categories_but(&[category.to_string()]);
        return None;
    }
    if goal_star(ui, &response, tile, panel.goals.contains(category))
    {
        return Some(MapAction::TurnGoal(category.clone()));
    }
    // The card lies over the map, where the places of this category are to be seen. Who
    // knows the list already gets it only with something to say.
    let is_on_eye = ui.rect_contains_pointer(Rect::from_x_y_ranges(only.right()..=row.right(), row.y_range()));
    let whole_name = shortened_line(ui, &report.name, f32::INFINITY, colors.text).size().x;
    let is_name_cut = whole_name > inner.right() - left - FIGURES_ROOM;
    let has_news = is_on_eye || is_name_cut || !has_positions || listed.opens.is_some() || report.unknown_reason.is_some() || report.not_counted.is_some();
    if has_news || !are_names_only(ui.ctx())
    {
        let gain = map.model.gains.of_category(category);
        let now = state_in_words((listed, gain), is_shown, has_positions);
        said_beside(&response, None, hints::CATEGORY.named(&report.name).now(now));
    }
    if response.clicked() && !panel.hidden_categories.remove(category)
    {
        panel.hidden_categories.insert(category.to_string());
    }
    return None;
}

/// The button over a row that shows its category alone. It takes no room of its
/// own, so that the rows below stay where they are.
pub(super) fn only_button(ui: &mut egui::Ui, room: Rect, hint: &'static Hint) -> egui::Response
{
    let button = egui::Button::new(theme::muted(ui, "Only")).small().wrap_mode(egui::TextWrapMode::Extend);
    let layout = egui::Layout::centered_and_justified(egui::Direction::LeftToRight);
    let mut over = ui.new_child(egui::UiBuilder::new().id_salt("map_category_only").max_rect(room).layout(layout));
    return over.add(button).explained(hint);
}

/// Whether the game's package says of anything when it can be done.
pub(super) fn tells_when(map: &ShownMap) -> bool
{
    return map.model.markers.iter().any(|marker| return marker.standing.is_some());
}

/// How much of a category is done: its name, a count such as `3 now` or a lock, the
/// figures, and below them a bar on this `ground`. The figures go before the name is cut:
/// the bar says about the same.
pub(super) fn tally_line(
    ui: &egui::Ui,
    painter: &egui::Painter,
    room: Rect,
    name: &str,
    tally: &Tally,
    between: Beside<'_>,
    ground: Color32,
)
{
    let colors = colors(ui);
    let ink = if tally.is_complete() { colors.done } else { colors.muted };
    let small = |text: String, font: egui::FontId, ink: Color32| return painter.layout_no_wrap(text, font, ink);
    let is_locked = matches!(between, Beside::Lock);
    let told = match between
    {
        Beside::Count(count, word) => Some((format!("{count} {word}"), word == NOW)),
        Beside::Word(word) => Some((word.to_string(), false)),
        Beside::Nothing | Beside::Lock => None,
    };
    let count = told.map(|(words, is_now)| {
        let (font, ink) = if is_now
        {
            (theme::strong_font(ui.style(), theme::SMALL_SIZE), theme::ink(ui, colors.accent))
        }
        else
        {
            (egui::FontId::proportional(theme::SMALL_SIZE), colors.muted)
        };
        return (small(words, font, ink), ink);
    });
    let figure = small(tally.figures(), egui::FontId::proportional(theme::SMALL_SIZE), ink);
    let whole_name = shortened_line(ui, name, f32::INFINITY, colors.text).size().x;
    let beside = |galley: &std::sync::Arc<egui::Galley>| return galley.size().x + 12.0;
    let has_figure = count.as_ref().is_none_or(|(count, _)| return whole_name + beside(count) + beside(&figure) <= room.width());
    let text_middle = room.top() + room.height() * 0.38;
    let mut left = room.right();
    for (galley, ink) in [has_figure.then_some((figure, ink)), count].into_iter().flatten()
    {
        left -= galley.size().x;
        painter.galley(pos2(left, text_middle - galley.size().y / 2.0), galley, ink);
        left -= 12.0;
    }
    if is_locked
    {
        Icon::Lock.paint(painter, pos2(left - LOCK_SIDE / 2.0, text_middle), LOCK_SIDE, colors.muted);
        left -= LOCK_SIDE + 12.0;
    }
    let name = shortened_line(ui, name, left - room.left(), colors.text);
    painter.galley(pos2(room.left(), text_middle - name.size().y / 2.0), name, colors.text);
    let bar = Rect::from_min_max(pos2(room.left(), room.bottom() - 11.0), pos2(room.right(), room.bottom() - 7.0));
    paint_bar(painter, bar, share_of(tally.done, tally.total), [colors.done, ground]);
}

/// One line of text that ends in a dot when it is wider than `width`.
pub(super) fn shortened_line(ui: &egui::Ui, text: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley>
{
    return shortened_found(ui, text, "", width, color);
}

/// The same with what `search` found in it.
pub(super) fn shortened_found(ui: &egui::Ui, text: &str, search: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley>
{
    return shortened_in(ui, (text, search), egui::TextStyle::Body.resolve(ui.style()), width, color);
}

/// The same in small letters: the line under a name in a list.
pub(super) fn shortened_small(ui: &egui::Ui, text: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley>
{
    return shortened_in(ui, (text, ""), egui::FontId::proportional(theme::TINY_SIZE + 0.5), width, color);
}

/// The line under a name: words with a dot between them, the most important
/// first. The last ones go where there is no room for all.
pub(super) fn whole_words(ui: &egui::Ui, words: &[&str], width: f32, color: Color32) -> std::sync::Arc<egui::Galley>
{
    return whole_words_found(ui, words, "", width, color);
}

/// The same with what `search` found in them.
pub(super) fn whole_words_found(ui: &egui::Ui, words: &[&str], search: &str, width: f32, color: Color32) -> std::sync::Arc<egui::Galley>
{
    let font = egui::FontId::proportional(theme::TINY_SIZE + 0.5);
    let line = ui.fonts(|fonts| return as_many_as_fit(words, fits_in(fonts, &font, width)));
    return shortened_in(ui, (&line, search), font, width, color);
}

/// The first word is there even without the room for it.
fn as_many_as_fit(words: &[&str], fits: impl Fn(&str) -> bool) -> String
{
    let mut lines = (2..=words.len()).rev().map(|count| return words.iter().take(count).copied().collect::<Vec<_>>().join(" \u{b7} "));
    return lines.find(|line| return fits(line)).unwrap_or_else(|| return words.first().copied().unwrap_or_default().to_string());
}

fn shortened_in(ui: &egui::Ui, (text, search): (&str, &str), font: egui::FontId, width: f32, color: Color32) -> std::sync::Arc<egui::Galley>
{
    return ui.fonts(|fonts| {
        let text = with_its_end(text, fits_in(fonts, &font, width));
        let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
        return fonts.layout_job(with_found(job, search, theme::ink(ui, colors(ui).accent)));
    });
}

/// How a category stands: what its figures and its signs say here, what a click does, and
/// what else is known of it. Each on a line of its own.
fn state_in_words((listed, gain): (&ListedCategory<'_>, Option<&GameGain>), is_shown: bool, has_positions: bool) -> String
{
    let report = listed.report;
    let count = listed.counted.map(|(count, word)| {
        return match word
        {
            NOW if listed.is_in_vain => format!("{count} can be done now, but the story takes them back again. They are better done later."),
            NOW => format!("{count} can be done now."),
            "left" => format!("{count} left among what the filters let through."),
            _ => format!("{count} fit the search and the filters."),
        };
    });
    let click = match (has_positions, is_shown)
    {
        (true, true) => "On the map. A click hides it.",
        (true, false) => "Hidden. A click shows it on the map.",
        (false, _) =>
        {
            "The game's files give no positions for these, so they are listed but not on the map. \
             Your own map file can add them: see the notes below the list."
        }
    };
    let opens = listed.opens.and_then(ItemStanding::hint);
    let lines = [
        Some(as_sentence(&listed.tally.in_words())),
        count,
        opens.map(|hint| return format!("Nothing here can be done yet. The first opens: {hint}")),
        gain.map(GameGain::in_words),
        Some(click.to_string()),
        report.unknown_reason.as_deref().map(why_unknown),
        report.not_counted.as_ref().map(|reason| return as_sentence(reason)),
    ];
    return lines.into_iter().flatten().collect::<Vec<String>>().join("\n");
}

#[cfg(test)]
pub(super) mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;
    use super::super::super::first_of_kind::tests::{taken_back, too_hard};
    use crate::capabilities::world_map::{MapMarker, MarkerState};

    #[test]
    fn the_line_under_a_name_leaves_out_whole_words()
    {
        let words = ["Sweet", "Ganton", "Missions"];
        let in_room = |room: usize| return as_many_as_fit(&words, |line| return line.chars().count() <= room);
        assert_eq!(in_room(30), "Sweet \u{b7} Ganton \u{b7} Missions");
        assert_eq!(in_room(20), "Sweet \u{b7} Ganton");
        assert_eq!(in_room(3), "Sweet", "the end of it is cut off when it is drawn");
        assert_eq!(as_many_as_fit(&[], |_| return true), "");
    }

    #[test]
    fn what_the_filters_let_nothing_of_through_is_listed_apart()
    {
        let mut map = sample_map();
        map.model.progress.categories = ["tags", "jumps"].map(category).to_vec();
        let mut panel = MapPanelState::default();
        let told = |panel: &MapPanelState| {
            let listed = ListedCategories::of(panel, &map);
            let part = |part: &[ListedCategory<'_>]| {
                return part.iter().map(|category| return (category.report.id.clone(), category.counted.map(|(count, _)| return count))).collect::<Vec<_>>();
            };
            return (part(&listed.fitting), part(&listed.idle));
        };
        let named = |id: &str, wanted: Option<usize>| return (id.to_string(), wanted);
        assert_eq!(told(&panel), (vec![named("tags", None), named("jumps", None)], Vec::new()));
        panel.search = "quarry".to_string();
        panel.hidden_categories.insert("jumps".to_string());
        assert_eq!(told(&panel), (vec![named("jumps", Some(1))], vec![named("tags", None)]), "a hidden category still counts");
    }

    #[test]
    fn goals_come_first_and_can_be_shown_alone()
    {
        let mut map = sample_map();
        map.model.progress.categories = ["tags", "jumps"].map(category).to_vec();
        let mut panel = MapPanelState::default();
        panel.goals.insert("jumps".to_string());
        let listed = ListedCategories::of(&panel, &map);
        let names: Vec<&str> = listed.fitting.iter().map(|category| return category.report.id.as_str()).collect();
        assert_eq!((names, listed.goals), (vec!["jumps", "tags"], 1));
        let context = egui::Context::default();
        let mut at = None;
        let mut press = |panel: &mut MapPanelState, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))), events, ..egui::RawInput::default() };
            let _ = context.run(input, |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    goals_alone(ui, panel, &map);
                    at = Some(ui.min_rect().left_top() + vec2(10.0, 10.0));
                });
            });
            return at.expect("the switch is drawn");
        };
        let mut click = |panel: &mut MapPanelState| {
            let pos = press(panel, Vec::new());
            let button = |pressed: bool| return egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            // A hint comes in the second frame, and lies over the switch before its size is known.
            for events in [vec![egui::Event::PointerMoved(pos)], Vec::new(), Vec::new(), vec![button(true)], vec![button(false)]]
            {
                press(panel, events);
            }
        };
        click(&mut panel);
        assert_eq!(panel.hidden_categories, BTreeSet::from(["tags".to_string()]));
        click(&mut panel);
        assert!(panel.hidden_categories.is_empty(), "a second click shows the others again");
        let jumps = map.model.progress.categories.last_mut().expect("the jumps");
        jumps.done = jumps.total;
        assert_eq!(ListedCategories::of(&panel, &map).goals, 0, "a goal that is reached stands among the others");
    }

    #[test]
    fn without_a_filter_the_list_says_what_can_be_done_now_where_the_game_tells()
    {
        let mut map = sample_map();
        map.model.progress.categories = ["tags", "jumps"].map(category).to_vec();
        let told = |panel: &MapPanelState, map: &ShownMap| -> Vec<Option<(usize, &'static str)>> {
            return ListedCategories::of(panel, map).fitting.iter().map(|category| return category.counted).collect();
        };
        let mut panel = MapPanelState::default();
        assert_eq!(told(&panel, &map), [None, None], "nothing is known of when");
        let now_of = |map: &ShownMap, is_counted: fn(&MapMarker) -> bool| {
            return ["tags", "jumps"].map(|id| {
                let now = map.model.markers.iter().filter(|marker| return marker.category == id && marker.can_be_done_now());
                return Some(now.filter(|marker| return is_counted(marker)).count()).filter(|count| return *count > 0).zip(Some(NOW));
            });
        };
        map.model.markers.first_mut().expect("the sample has markers").standing = Some(too_hard());
        assert_eq!(told(&panel, &map), now_of(&map, |_| return true));
        panel.only_missing = true;
        assert_eq!(told(&panel, &map), now_of(&map, MapMarker::is_open), "without those the save does not record; the figures tell what is left");
        (panel.only_missing, panel.character) = (false, Some("Ann".to_string()));
        assert_eq!(told(&panel, &map), now_of(&map, |marker| return marker.can_be_done_by("Ann")), "what she can do now, not how much there is for her");
        (panel.only_missing, panel.character) = (true, None);
        panel.search = "a".to_string();
        assert!(told(&panel, &map).iter().flatten().all(|(_, word)| return *word == "left"), "the search counts what it finds");
    }

    #[test]
    fn a_category_that_the_story_takes_back_is_named_quietly()
    {
        let mut map = sample_map();
        map.model.progress.categories = ["tags", "jumps"].map(category).to_vec();
        // Neither of the two jumps is done.
        let id = "jumps";
        for marker in map.model.markers.iter_mut().filter(|marker| return marker.category == id)
        {
            marker.standing = Some(taken_back());
        }
        let is_quiet = |map: &ShownMap| {
            let listed = ListedCategories::of(&MapPanelState::default(), map).fitting;
            return listed.iter().find(|category| return category.report.id == id).expect("it is listed").is_in_vain;
        };
        assert!(is_quiet(&map));
        let open = map.model.markers.iter_mut().find(|marker| return marker.category == id && marker.can_be_done_now()).expect("one of them");
        assert_eq!(Standing::of(open), Standing::InVain);
        open.standing = Some(too_hard());
        assert!(!is_quiet(&map), "one of them stays done, so there is something to go for");
    }

    #[test]
    fn what_the_save_only_counts_has_the_same_figures_with_every_filter()
    {
        let map = counted_map();
        let mut panel = MapPanelState::default();
        let told = |panel: &MapPanelState| {
            let listed = ListedCategories::of(panel, &map);
            let tags = listed.fitting.iter().find(|listed| return listed.report.id == "tags").expect("the tags are listed");
            return (tags.tally.figures(), tags.counted.map(|(count, _)| return count));
        };
        assert_eq!(told(&panel), ("1/2".to_string(), None));
        panel.only_missing = true;
        assert_eq!(told(&panel), ("1/2".to_string(), Some(1)), "both may be the missing one, and one of them is");
        panel.region = Some("Elsewhere".to_string());
        assert_eq!(told(&panel), ("1/2".to_string(), Some(1)));
    }

    /// The sample map with both tags at one place and a save that says that one
    /// of them is done, and not which.
    pub(in crate::views::map_view) fn counted_map() -> ShownMap
    {
        let mut map = sample_map();
        let mut tags = category("tags");
        (tags.unknown_reason, tags.item_states) = (Some("the save stores only a count".to_string()), vec![None; 2]);
        map.model.progress.categories = vec![tags, category("jumps")];
        for marker in map.model.markers.iter_mut().filter(|marker| return marker.category == "tags")
        {
            (marker.state, marker.is_perhaps_missing, marker.world) = (MarkerState::Unknown, true, Some([0.0, 0.0]));
        }
        return map;
    }

    fn category(id: &str) -> CategoryProgress
    {
        return CategoryProgress {
            id: id.to_string(),
            name: id.to_string(),
            done: 1,
            missing: 1,
            unknown: 0,
            total: 2,
            percent: 50.0,
            count: None,
            unknown_reason: None,
            not_counted: None,
            missing_items: Vec::new(),
            unknown_items: Vec::new(),
            left_out_items: Vec::new(),
            marked_by_hand: Vec::new(),
            item_states: Vec::new(),
        };
    }
}
