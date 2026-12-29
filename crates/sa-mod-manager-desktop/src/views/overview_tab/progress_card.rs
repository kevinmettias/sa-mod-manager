//! How far the save is, on the Overview: the whole of it, what can be played
//! next, and what is nearly finished. A mission leads to its place on the map,
//! a category to its list.

use eframe::egui::{self, CornerRadius, Rect, Sense, Vec2, pos2, vec2};
use super::super::super::state::UiTab;
use super::super::super::window::{Checklist, ChecklistFilter, ChecklistGrouping, ManagerWindow, MarkerKey, ROW_HEIGHT, SincePanelState};
use super::progress_outline::{self, progress_outline};
use super::state_cards::CARD_EDGE;
use super::super::cards::{card, heading, overline};
use super::super::chips::Chip;
use super::super::compact_text::as_sentence;
use super::super::completion_tab::{Headline, gained_line, game_percentage, last_sessions, look_of, map_link};
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_outline::come_out_of_outline;
use super::super::progress_marks::{paint_bar, share_of};
use super::super::state_marks::CategoryLook;
use crate::capabilities::progress::{CategoryProgress, ItemStanding, PartState, StoryItem, StoryStanding};
use crate::theme::{self, colors};
use std::collections::BTreeSet;

pub(super) const RING_SIDE: f32 = 116.0;

/// The line of a category, with its tile before it and its bar at its foot.
const CATEGORY_HEIGHT: f32 = 34.0;
const TILE_SIDE: f32 = 26.0;
const BAR_HEIGHT: f32 = 4.0;

/// How many missions, and how many categories, are named.
const MISSIONS_NAMED: usize = 4;
const CATEGORIES_NAMED: usize = 5;

/// So many of those not begun are worth a heading of their own.
const LEAST_NOT_BEGUN: usize = 2;
const OVERLINE_ROOM: f32 = 30.0;

/// The room between two categories, and between their list and the buttons.
const CATEGORY_GAP: f32 = 2.0;
const ABOVE_BUTTONS: f32 = 12.0;

/// The line of a session with the room to the next one, and how many are named.
const SESSION_STEP: f32 = 46.0;
const SESSIONS_NAMED: usize = 3;

/// What a click on the card asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Asked
{
    Checklist,
    Map,
    /// One mission, at its place on the map.
    OnMap(MarkerKey),
    /// What is left of one category, in the checklist.
    Category(String),
    /// Everything that can be done now, by the part of the story it is of.
    Story,
}

/// Whether some of what is left can be done now and stays done. A category that has to
/// wait for the story, or that the story takes back again, is not near its end.
fn can_go_on(category: &CategoryProgress, story: Option<&StoryStanding>) -> bool
{
    let left: Vec<_> = category.missing_items.iter().chain(&category.unknown_items).collect();
    let is_open = |id: &str| {
        let standing = story.and_then(|story| return story.of(&category.id, id));
        return standing.is_none_or(|standing| return !standing.availability.is_shut() && !standing.is_in_vain());
    };
    return left.is_empty() || left.iter().any(|item| return is_open(&item.id));
}

/// The categories that are begun, not finished, and can go on now. The nearest to its end
/// comes first.
fn nearly_done<'c>(categories: &'c [CategoryProgress], story: Option<&StoryStanding>) -> Vec<&'c CategoryProgress>
{
    let is_begun = |category: &&CategoryProgress| return category.done > 0 && category.done < category.total;
    let mut begun: Vec<&CategoryProgress> = categories.iter().filter(is_begun).filter(|category| return can_go_on(category, story)).collect();
    begun.sort_by(|left, right| return share_of(right.done, right.total).total_cmp(&share_of(left.done, left.total)));
    return begun;
}

/// The missions that can be played now, and how many more there are.
fn playable(checklist: &Checklist) -> (Vec<&StoryItem>, usize)
{
    let parts = checklist.report.story.iter().flat_map(|story| return &story.parts).filter(|part| return part.state == PartState::Current);
    let missions: Vec<&StoryItem> = parts.flat_map(|part| return &part.next).collect();
    let more = missions.len().saturating_sub(MISSIONS_NAMED);
    return (missions.into_iter().take(MISSIONS_NAMED).collect(), more);
}

impl ManagerWindow
{
    /// The card is at least so tall, and names as many categories as fit in it.
    pub(super) fn progress_card(&mut self, ui: &mut egui::Ui, least: f32)
    {
        let root = self.game_root();
        self.completion.follow(ui.ctx(), &self.save_source, &root);
        let name = self.completion.checklist.as_ref().map(|checklist| return self.name_of_shown(&checklist.save));
        self.save_titles.read_wanted(ui.ctx(), &root);
        let has_map_below = self.has_land_to_show();
        let is_without_save = self.has_no_save();
        let sessions = self.play_sessions();
        let mut asked = None;
        let mut pointed = None;
        card(ui, |ui| {
            ui.set_min_height((least - CARD_EDGE).max(0.0));
            let foot = ui.min_rect().top() + least - CARD_EDGE - ROW_HEIGHT;
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| heading(ui, Icon::Completion, &hints::overview::YOUR_PROGRESS));
            let Some(checklist) = &self.completion.checklist else
            {
                if self.completion.is_loading()
                {
                    progress_outline(ui, foot + ROW_HEIGHT - ui.cursor().top());
                    return;
                }
                if is_without_save || self.completion.error.is_none()
                {
                    let told = "There is no save to read yet. Play the game and save once, and what you have done shows here.";
                    ui.add(egui::Label::new(theme::muted(ui, told)).wrap()).explained(&hints::overview::NO_SAVE_YET);
                }
                else
                {
                    let told = theme::muted(ui, "The checklist could not be read.");
                    ui.add(egui::Label::new(told).wrap()).explained(&hints::overview::UNREAD_CHECKLIST);
                    if labeled_button(ui, Icon::Warning, "See why", Weight::Plain).explained(&hints::overview::SEE_WHY).clicked()
                    {
                        asked = Some(Asked::Checklist);
                    }
                }
                return;
            };
            let begins = ui.cursor().top();
            let changes = progress_figures(ui, checklist, &name.unwrap_or_default(), &self.completion.since);
            let mission = next_missions(ui, checklist, &mut pointed);
            let named = sessions_in(foot - ABOVE_BUTTONS - ui.cursor().top(), sessions.len());
            // cast: allow three at the most
            let for_sessions = if named > 0 { OVERLINE_ROOM + named as f32 * SESSION_STEP } else { 0.0 };
            asked = mission.or(unfinished(ui, checklist, &self.completion.goals, foot - ABOVE_BUTTONS - for_sessions)).or(changes);
            if named > 0
            {
                ui.add_space(4.0);
                overline(ui, &hints::overview::LAST_SESSIONS);
                if last_sessions(ui, checklist, &sessions, named)
                {
                    asked = Some(Asked::Checklist);
                }
            }
            // The buttons stand at the foot of the card.
            ui.add_space((foot - ui.cursor().top()).max(ABOVE_BUTTONS / 2.0));
            ui.horizontal_wrapped(|ui| {
                if labeled_button(ui, Icon::Completion, "Open the checklist", Weight::Plain).explained(&hints::overview::OPEN_CHECKLIST).clicked()
                {
                    asked = Some(Asked::Checklist);
                }
                if !has_map_below && labeled_button(ui, Icon::Map, "Open the map", Weight::Plain).explained(&hints::overview::OPEN_MAP).clicked()
                {
                    asked = Some(Asked::Map);
                }
            });
            come_out_of_outline(ui, progress_outline::CARD, (ui.min_rect().with_min_y(begins), 0), colors(ui).surface);
        });
        if pointed.is_some()
        {
            self.map_panel.pointed = pointed;
        }
        if let Some(asked) = asked
        {
            self.follow_progress(asked);
        }
    }

    fn follow_progress(&mut self, asked: Asked)
    {
        match asked
        {
            Asked::Checklist => self.tab = UiTab::Completion,
            Asked::Map => self.tab = UiTab::Map,
            Asked::OnMap(mission) =>
            {
                let link = self.completion.checklist.as_ref().map(|checklist| return map_link(checklist, &mission.category, &mission.item));
                self.open_map_marker(link.unwrap_or_default());
            }
            Asked::Category(category) =>
            {
                self.completion.list_category(category);
                self.tab = UiTab::Completion;
            }
            Asked::Story =>
            {
                self.completion.list_all_of(ChecklistFilter::Now, ChecklistGrouping::Story);
                self.tab = UiTab::Completion;
            }
        }
    }
}

fn progress_figures(ui: &mut egui::Ui, checklist: &Checklist, save_name: &str, since: &SincePanelState) -> Option<Asked>
{
    let mut asked = None;
    let headline = Headline::of(checklist);
    ui.horizontal(|ui| {
        headline.ring(ui, RING_SIDE, &checklist.report);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(theme::strong(ui, headline.done.to_string(), theme::DISPLAY_SIZE)).explained(headline.count());
                ui.label(egui::RichText::new(format!("of {}", headline.total)).color(colors(ui).muted)).explained(headline.count());
                ui.add_space(6.0);
                if gained_line(ui, since)
                {
                    // The page of the checklist shows by itself what was done.
                    asked = Some(Asked::Checklist);
                }
            });
            let about_save = hints::overview::SHOWN_SAVE.named(save_name).now(checklist.save.place.describe());
            ui.add(egui::Label::new(theme::muted(ui, save_name)).wrap()).explained(about_save);
            ui.add_space(5.0);
            if let Some(category) = game_percentage(ui, checklist)
            {
                asked = Some(Asked::Category(category));
            }
        });
    });
    return asked;
}

/// Whether the map has a marker for the mission, as far as is known.
fn is_on_map(checklist: &Checklist, mission: &StoryItem) -> bool
{
    let categories = &checklist.report.categories;
    let place = categories.iter().position(|category| return category.id == mission.category_id).and_then(|category| {
        let items = &checklist.data.progress.categories.get(category)?.items;
        let item = items.iter().position(|item| return item.id == mission.id)?;
        return checklist.place(category, item);
    });
    return place.is_some() || checklist.mapped.contains(&mission.category_id);
}

/// The icon that the map has for the mission, which is that of its giver.
fn look_of_mission<'c>(checklist: &'c Checklist, mission: &StoryItem) -> Option<CategoryLook<'c>>
{
    let category = checklist.data.progress.categories.iter().position(|category| return category.id == mission.category_id)?;
    let icon = checklist.icon_of_item(&mission.category_id, &mission.id);
    return Some(look_of(checklist, category, &mission.category_id).with_icon(icon));
}

/// The missions that can be played now. The one under the pointer is `pointed`
/// out on the map below.
fn next_missions(ui: &mut egui::Ui, checklist: &Checklist, pointed: &mut Option<MarkerKey>) -> Option<Asked>
{
    let (missions, more) = playable(checklist);
    if missions.is_empty()
    {
        return None;
    }
    ui.add_space(4.0);
    overline(ui, &hints::overview::CAN_PLAY);
    let mut asked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for mission in missions
        {
            let key = MarkerKey { category: mission.category_id.clone(), item: mission.id.clone() };
            let (icon, hint, goal) = if is_on_map(checklist, mission)
            {
                (Icon::Map, &hints::overview::MISSION_ON_MAP, Asked::OnMap(key.clone()))
            }
            else
            {
                (Icon::Completion, &hints::overview::MISSION_IN_LIST, Asked::Category(mission.category_id.clone()))
            };
            let chip = match look_of_mission(checklist, mission)
            {
                Some(look) => Chip::new(&mission.name, false).tile(look),
                None => Chip::new(&mission.name, false).icon(icon),
            };
            let chip = chip.show(ui);
            if chip.hovered()
            {
                *pointed = Some(key);
            }
            let said = hint.named(mission.name.as_str()).now(how_it_stands(checklist, mission));
            if chip.on_hover_cursor(egui::CursorIcon::PointingHand).explained(said).clicked()
            {
                asked = Some(goal);
            }
        }
        if more > 0
        {
            let words = format!("{more} more");
            let rest = Chip::new(&words, false).show(ui);
            if rest.on_hover_cursor(egui::CursorIcon::PointingHand).explained(hints::overview::OTHER_MISSIONS.named(words)).clicked()
            {
                asked = Some(Asked::Story);
            }
        }
    });
    return asked;
}

/// Who gives a mission, and until when it can be played: `From Ann. Can be done now.`
fn how_it_stands(checklist: &Checklist, mission: &StoryItem) -> String
{
    let Some(story) = &checklist.report.story else
    {
        return String::new();
    };
    let giver = story.giver_of(&mission.category_id, &mission.id).map(|giver| return format!("From {giver}."));
    let standing = story.of(&mission.category_id, &mission.id).map(ItemStanding::in_words).map(|words| return as_sentence(&words));
    return giver.into_iter().chain(standing).collect::<Vec<String>>().join(" ");
}

/// How many sessions there is room for beside a list of categories that is long enough.
fn sessions_in(room: f32, sessions: usize) -> usize
{
    // cast: allow a handful of lines
    let categories = OVERLINE_ROOM + CATEGORIES_NAMED as f32 * (CATEGORY_HEIGHT + CATEGORY_GAP);
    // cast: allow a card holds a handful of lines, and a negative room counts as none
    let fitting = ((room - categories - OVERLINE_ROOM) / SESSION_STEP) as usize;
    // One alone has nothing before it that it could be held against.
    return if sessions < 2 { 0 } else { fitting.min(sessions).min(SESSIONS_NAMED) };
}

/// How many categories there is room for.
fn categories_in(room: f32) -> usize
{
    // cast: allow a card holds a handful of lines, and a negative room counts as none
    return (room / (CATEGORY_HEIGHT + CATEGORY_GAP)) as usize;
}

/// What the player goes for, then the categories that are nearest to their end,
/// down to the `foot` of the list, and where that leaves room those not begun.
fn unfinished(ui: &mut egui::Ui, checklist: &Checklist, goals: &BTreeSet<String>, foot: f32) -> Option<Asked>
{
    let categories = &checklist.report.categories;
    let is_goal = |category: &&CategoryProgress| return goals.contains(&category.id);
    let wanted: Vec<&CategoryProgress> = categories.iter().filter(|category| return category.done < category.total).filter(is_goal).collect();
    // A low card names as many as before, goals or not.
    let others = CATEGORIES_NAMED.saturating_sub(wanted.len());
    let wanted = category_list(ui, checklist, &hints::overview::GOALS, wanted, foot, CATEGORIES_NAMED);
    let begun: Vec<&CategoryProgress> = nearly_done(categories, checklist.report.story.as_ref()).into_iter().filter(|category| return !is_goal(category)).collect();
    let begun = if others > 0 { category_list(ui, checklist, &hints::overview::NEAREST_TO_DONE, begun, foot, others) } else { None };
    let begun = wanted.or(begun);
    let not_begun = categories.iter().filter(|category| return category.done == 0 && category.total > 0 && !is_goal(category));
    let not_begun: Vec<&CategoryProgress> = not_begun.collect();
    let room = categories_in(foot - ui.cursor().top() - OVERLINE_ROOM);
    let is_worth_it = room.min(not_begun.len()) >= LEAST_NOT_BEGUN;
    return begun.or(is_worth_it.then(|| return category_list(ui, checklist, &hints::overview::NOT_BEGUN, not_begun, foot, 0)).flatten());
}

/// These categories under a heading: at least so many, and more where they fit.
fn category_list(
    ui: &mut egui::Ui,
    checklist: &Checklist,
    title: &Hint,
    categories: Vec<&CategoryProgress>,
    foot: f32,
    least: usize,
) -> Option<Asked>
{
    if categories.is_empty()
    {
        return None;
    }
    ui.add_space(4.0);
    overline(ui, title);
    let mut asked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = CATEGORY_GAP;
        let named = categories_in(foot - ui.cursor().top()).max(least);
        for category in categories.into_iter().take(named)
        {
            if category_line(ui, checklist, category).clicked()
            {
                asked = Some(Asked::Category(category.id.clone()));
            }
        }
    });
    return asked;
}

/// One category that is begun, which leads to what is left of it.
fn category_line(ui: &mut egui::Ui, checklist: &Checklist, category: &CategoryProgress) -> egui::Response
{
    let (line, response) = ui.allocate_exact_size(vec2(ui.available_width(), CATEGORY_HEIGHT), Sense::click());
    let told = format!("{}: {} of {}, list what is left", category.name, category.done, category.total);
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Link, true, &told));
    let colors = colors(ui);
    // The plate reaches a little beyond the words above it, so that the words stand in one line.
    let is_near = response.hovered() || response.has_focus();
    let near = ui.ctx().animate_bool(response.id, is_near);
    ui.painter().rect_filled(line.expand2(vec2(6.0, 0.0)), CornerRadius::same(theme::CONTROL_CORNER), colors.hovered.gamma_multiply(near));

    let tile = Rect::from_center_size(pos2(line.left() + TILE_SIDE / 2.0, line.center().y), Vec2::splat(TILE_SIDE));
    if let Some(index) = checklist.data.progress.categories.iter().position(|known| return known.id == category.id)
    {
        look_of(checklist, index, &category.id).paint_tile(ui.painter(), tile);
    }

    let count = format!("{} of {}", category.done, category.total);
    let count = ui.painter().layout_no_wrap(count, egui::FontId::proportional(theme::SMALL_SIZE), colors.muted);
    let left = tile.right() + 9.0;
    let words = Rect::from_min_max(pos2(left, line.top()), pos2(line.right() - count.size().x - 10.0, tile.bottom() - BAR_HEIGHT - 3.0));
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(words).layout(egui::Layout::left_to_right(egui::Align::Center)));
    side.add(egui::Label::new(&category.name).truncate().selectable(false));
    ui.painter().galley(pos2(line.right() - count.size().x, words.center().y - count.size().y / 2.0), count, colors.muted);

    let bar = Rect::from_min_max(pos2(left, tile.bottom() - BAR_HEIGHT), pos2(line.right(), tile.bottom()));
    paint_bar(ui.painter(), bar, share_of(category.done, category.total), [colors.done, if is_near { colors.pressed } else { colors.line }]);
    let left_to_do = category.total.saturating_sub(category.done);
    let now = format!("{} of {} are done, {left_to_do} are left.", category.done, category.total);
    let said = hints::overview::CATEGORY_LEFT.named(category.name.as_str()).now(now);
    return response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(said);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::fixture_checklist;
    use crate::capabilities::progress::ManualMarks;

    #[test]
    fn sessions_are_named_where_the_categories_leave_room()
    {
        assert_eq!(sessions_in(200.0, 9), 0, "a low card is for the categories");
        assert_eq!(sessions_in(330.0, 9), 1);
        assert_eq!(sessions_in(900.0, 9), SESSIONS_NAMED);
        assert_eq!(sessions_in(900.0, 2), 2);
        assert_eq!(sessions_in(900.0, 1), 0, "one alone brought nothing that is known");
    }

    /// What a click asks for at each place down the left side of what `draw` draws.
    fn asked_down_the_side(draw: impl Fn(&mut egui::Ui) -> Option<Asked>) -> Vec<Asked>
    {
        return asked_at((0..60_u8).map(|step| return pos2(40.0, f32::from(step) * 5.0)), draw);
    }

    /// What a click asks for at each of these places, each answer once.
    fn asked_at(places: impl Iterator<Item = egui::Pos2>, draw: impl Fn(&mut egui::Ui) -> Option<Asked>) -> Vec<Asked>
    {
        let context = egui::Context::default();
        let frame = |events: Vec<egui::Event>| {
            let mut asked = None;
            let _ = context.run(egui::RawInput { events, ..Default::default() }, |context| {
                egui::CentralPanel::default().show(context, |ui| asked = draw(ui));
            });
            return asked;
        };
        frame(Vec::new());
        let mut found: Vec<Asked> = Vec::new();
        for at in places
        {
            let button = |pressed: bool| {
                return egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
            };
            frame(vec![egui::Event::PointerMoved(at), button(true)]);
            found.extend(frame(vec![button(false)]));
        }
        found.dedup();
        return found;
    }

    #[test]
    fn each_line_leads_to_its_own_category()
    {
        let checklist = fixture_checklist(&ManualMarks::default());
        let begun: Vec<Asked> = nearly_done(&checklist.report.categories, checklist.report.story.as_ref()).iter().take(CATEGORIES_NAMED).map(|category| return Asked::Category(category.id.clone())).collect();
        assert!(!begun.is_empty(), "the fixture has begun something");
        assert_eq!(asked_down_the_side(|ui| return unfinished(ui, &checklist, &BTreeSet::new(), 0.0)), begun, "a low card names a few of what is begun");
    }

    #[test]
    fn a_tall_card_names_what_is_not_begun_too()
    {
        let mut checklist = fixture_checklist(&ManualMarks::default());
        checklist.report.categories = vec![category("tags", 10, 100), category("races", 0, 27), category("jumps", 0, 70), category("none", 0, 0)];
        let named = |goals: &BTreeSet<String>, foot: f32| {
            let asked = asked_down_the_side(|ui| return unfinished(ui, &checklist, goals, foot)).into_iter();
            return asked.map(|asked| return if let Asked::Category(id) = asked { id } else { String::new() }).collect::<Vec<_>>();
        };
        let none = BTreeSet::new();
        assert_eq!(named(&none, 1000.0), ["tags", "races", "jumps"]);
        assert_eq!(named(&none, 120.0), ["tags"], "one line of them is not worth the heading");
        assert_eq!(named(&BTreeSet::from(["jumps".to_string()]), 1000.0), ["jumps", "tags"], "a goal comes first, begun or not");
    }

    #[test]
    fn a_part_of_the_percentage_leads_to_its_category()
    {
        let checklist = fixture_checklist(&ManualMarks::default());
        let mut at = Rect::NOTHING;
        let context = egui::Context::default();
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| at = ui.scope(|ui| return game_percentage(ui, &checklist)).response.rect);
        });
        let along = (0..100_u8).map(|step| return pos2(at.left() + at.width() * f32::from(step) / 100.0, at.bottom() - 5.0));
        let asked = asked_at(along, |ui| return game_percentage(ui, &checklist).map(Asked::Category));
        let known = |asked: &Asked| return matches!(asked, Asked::Category(id) if checklist.report.categories.iter().any(|category| return category.id == *id));
        assert!(asked.len() > 10 && asked.iter().all(known), "each part leads to a category of its own: {asked:?}");
    }

    #[test]
    fn a_mission_leads_to_its_place_on_the_map()
    {
        let checklist = fixture_checklist(&ManualMarks::default());
        let (missions, _) = playable(&checklist);
        let first = missions.first().expect("the fixture can play a mission");
        let asked = asked_down_the_side(|ui| return next_missions(ui, &checklist, &mut None));
        assert_eq!(asked.first(), Some(&Asked::OnMap(MarkerKey { category: first.category_id.clone(), item: first.id.clone() })));
    }

    fn category(name: &str, done: usize, total: usize) -> CategoryProgress
    {
        return CategoryProgress {
            id: name.to_string(),
            name: name.to_string(),
            done,
            missing: total.saturating_sub(done),
            unknown: 0,
            total,
            percent: 0.0,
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

    #[test]
    fn what_is_begun_is_listed_with_the_nearest_to_its_end_first()
    {
        let all = [category("tags", 10, 100), category("races", 0, 27), category("missions", 18, 26), category("gyms", 3, 3)];
        let names: Vec<&str> = nearly_done(&all, None).iter().map(|category| return category.name.as_str()).collect();
        assert_eq!(names, ["missions", "tags"]);
    }
}
