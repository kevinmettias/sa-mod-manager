//! What the character can train, under the story: the skills to train next, and
//! every other by its group. A click on one opens how to train it at this point
//! of the story, and how long that takes.

use eframe::egui::{self, Color32, CornerRadius, Rect, collapsing_header::CollapsingState, pos2, vec2};
use super::super::cards::{card, heading, paint_fold_mark};
use super::super::compact_text::as_sentence;
use super::super::fact_table::explained_row;
use super::super::hint::{Explained, Hint, Said};
use super::super::hints;
use super::super::icons::Icon;
use super::super::progress_marks::{paint_bar, share_of};
use super::super::super::theme::{self, colors};
use super::super::super::window::Checklist;
use crate::capabilities::progress::{Availability, SkillStanding, Training, time_in_words, train_next};

/// How many skills are named to train next.
const NEXT: usize = 3;

const NAME_HEIGHT: f32 = 22.0;
const BAR_HEIGHT: f32 = 5.0;

/// The bar with what is above and below it.
const BAR_ROOM: f32 = 13.0;

/// A line below the bar.
const TOLD_HEIGHT: f32 = 18.0;

/// What the mark of a row that folds open takes at its end.
const FOLD_ROOM: f32 = 18.0;

/// The card of a package that says how skills are trained.
pub(super) fn skills_card(ui: &mut egui::Ui, checklist: &Checklist)
{
    let skills = &checklist.report.skills;
    if skills.is_empty()
    {
        return;
    }
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            heading(ui, Icon::Dumbbell, &hints::story::SKILLS);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::muted(ui, done_in_words(skills.iter()))).explained(&hints::story::SKILL_COUNT);
            });
        });
        let next = train_next(skills, NEXT);
        if next.is_empty()
        {
            ui.label("Nothing is left that can be trained now.").explained(&hints::story::NO_SKILL_NOW);
        }
        for (place, skill) in next.iter().enumerate()
        {
            skill_row(ui, skill, ("next", place), true);
        }
        if next.len() == skills.len()
        {
            // Nothing is left for the groups to add.
            return;
        }
        ui.separator();
        for group in groups_of(skills)
        {
            let members = || return skills.iter().filter(|skill| return skill.group == group);
            let name = if group.is_empty() { "All skills" } else { group };
            let (done, all) = done_of(members());
            let line = BarLine { name, end: format!("{done} of {all}"), share: share_of(done, all), marks: Vec::new(), told: Vec::new() };
            let said = hints::story::SKILL_GROUP.named(name).now(as_sentence(&done_in_words(members())));
            line.show(ui, ("skill_group", group), said, |ui| {
                // They belong to the group above them.
                ui.indent(("skills_of", group), |ui| {
                    for (place, skill) in members().enumerate()
                    {
                        skill_row(ui, skill, (group, place), false);
                    }
                });
            });
        }
    });
}

/// The groups, in the order in which the package names them.
fn groups_of(skills: &[SkillStanding]) -> Vec<&str>
{
    let mut groups: Vec<&str> = Vec::new();
    for skill in skills
    {
        if !groups.contains(&skill.group.as_str())
        {
            groups.push(&skill.group);
        }
    }
    return groups;
}

/// "3 of 11 at the maximum".
fn done_in_words<'s>(skills: impl Iterator<Item = &'s SkillStanding>) -> String
{
    let (done, all) = done_of(skills);
    return format!("{done} of {all} at the maximum");
}

/// How many are at the maximum, and how many there are.
fn done_of<'s>(skills: impl Iterator<Item = &'s SkillStanding>) -> (usize, usize)
{
    return skills.fold((0usize, 0usize), |(done, all), skill| {
        return (done.saturating_add(usize::from(skill.is_done())), all.saturating_add(1));
    });
}

/// The name and the level of a skill, and how to train it once it is opened. One to
/// train next says in short what to do and what for.
fn skill_row(ui: &mut egui::Ui, skill: &SkillStanding, place: (&str, usize), is_next: bool)
{
    let colors = colors(ui);
    let mut told: Vec<(String, Color32)> = Vec::new();
    if is_next
    {
        told.extend(skill.now.as_ref().map(|now| return (now.what.clone(), colors.muted)));
        told.extend(nearest_goal(skill).map(|goal| return (goal, colors.accent)));
    }
    let asked = skill.goals.iter().filter(|goal| return goal.needed_for.is_some() && goal.level < skill.max);
    let marks = asked.map(|goal| {
        let color = if goal.opens.is_none() { colors.accent } else { colors.faint };
        // cast: allow a share needs no more precision than f32
        return ((goal.level / skill.max) as f32, color);
    });
    let line = BarLine { name: &skill.name, end: short_time(skill), share: skill.share(), marks: marks.collect(), told };
    let said = hints::story::SKILL.named(skill.name.as_str()).now(as_sentence(&skill.level_in_words()));
    line.show(ui, ("skill", place, &skill.category, &skill.item), said, |ui| {
        how_to_train(ui, skill);
        ui.add_space(8.0);
    });
}

/// What waits for the level alone and is reached first: "3 min to “BMX challenge”".
fn nearest_goal(skill: &SkillStanding) -> Option<String>
{
    let waiting = skill.goals.iter().filter(|goal| return goal.needed_for.is_some() && goal.opens.is_none());
    let goal = waiting.min_by_key(|goal| return goal.seconds.unwrap_or(u64::MAX))?;
    return Some(match goal.seconds
    {
        Some(seconds) => format!("{} to “{}”", time_in_words(seconds).trim_start_matches("about "), goal.name),
        None => format!("“{}” needs {}", goal.name, goal.level),
    });
}

/// A name with a bar below it, which opens to more.
struct BarLine<'a>
{
    name: &'a str,
    /// What stands at the end of the name's line.
    end: String,
    share: f32,
    /// The places on the bar that something waits for, as shares of it.
    marks: Vec<(f32, Color32)>,
    /// Lines below the bar. Once the line is open, what is in it says the same.
    told: Vec<(String, Color32)>,
}

impl BarLine<'_>
{
    /// Draw it, and below it `inside` once it is open. `said` is for the pointer.
    fn show(mut self, ui: &mut egui::Ui, key: impl std::hash::Hash, said: Said<'_>, inside: impl FnOnce(&mut egui::Ui))
    {
        let id = ui.make_persistent_id(key);
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, false);
        if state.is_open()
        {
            self.told.clear();
        }
        // cast: allow there are two lines at most
        let height = NAME_HEIGHT + BAR_ROOM + self.told.len() as f32 * TOLD_HEIGHT;
        let (cell, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::click());
        response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::CollapsingHeader, true, self.name));
        if ui.is_rect_visible(cell)
        {
            self.paint(ui, cell, &response, state.openness(ui.ctx()));
        }
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(said).clicked()
        {
            state.toggle(ui);
        }
        state.show_body_unindented(ui, inside);
    }

    fn paint(&self, ui: &egui::Ui, cell: Rect, response: &egui::Response, openness: f32)
    {
        let colors = colors(ui);
        let is_near = response.hovered() || response.has_focus();
        let near = ui.ctx().animate_bool(response.id, is_near);
        let painter = ui.painter();
        painter.rect_filled(cell.expand2(vec2(6.0, 2.0)), CornerRadius::same(theme::CONTROL_CORNER), colors.hovered.gamma_multiply(near));

        let line = Rect::from_min_size(cell.min, vec2(cell.width(), NAME_HEIGHT));
        paint_fold_mark(painter, pos2(line.right() - 6.0, line.center().y), openness, colors.muted);
        let small = egui::FontId::proportional(theme::SMALL_SIZE);
        let end = painter.layout_no_wrap(self.end.clone(), small.clone(), colors.muted);
        let end_at = pos2(line.right() - FOLD_ROOM - end.size().x, line.center().y - end.size().y / 2.0);
        let cut = |text: &str, font: egui::FontId, color: Color32, room: f32| {
            let mut words = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
            words.wrap = egui::text::TextWrapping::truncate_at_width(room.max(0.0));
            return ui.fonts(|fonts| return fonts.layout_job(words));
        };
        let name = cut(self.name, theme::strong_font(ui.style(), theme::BODY_SIZE), colors.text, end_at.x - line.left() - 10.0);
        painter.galley(pos2(line.left(), line.center().y - name.size().y / 2.0), name, colors.text);
        painter.galley(end_at, end, colors.muted);

        let bar = Rect::from_min_size(pos2(cell.left(), line.bottom() + 2.0), vec2(cell.width(), BAR_HEIGHT));
        // The empty part stays apart from the plate behind it.
        paint_bar(painter, bar, self.share, [colors.done, if is_near { colors.pressed } else { colors.line }]);
        for (share, color) in &self.marks
        {
            let at = pos2(bar.left() + bar.width() * share, bar.center().y);
            painter.rect_filled(Rect::from_center_size(at, vec2(2.0, BAR_HEIGHT + 4.0)), CornerRadius::same(1), *color);
        }

        let mut top = line.bottom() + BAR_ROOM - 2.0;
        for (text, color) in &self.told
        {
            let words = cut(text, small.clone(), *color, cell.width());
            painter.galley(pos2(cell.left(), top + (TOLD_HEIGHT - words.size().y) / 2.0), words, *color);
            top += TOLD_HEIGHT;
        }
    }
}

/// What is left of a skill, short enough to stand beside its name.
fn short_time(skill: &SkillStanding) -> String
{
    if !skill.is_done() && matches!(skill.shut, Some(Availability::Missed { .. }))
    {
        return "missed".to_string();
    }
    return match (skill.is_done(), skill.seconds_left)
    {
        (true, _) => "done".to_string(),
        (false, Some(seconds)) => time_in_words(seconds).trim_start_matches("about ").to_string(),
        (false, None) if skill.level.is_none() || skill.has_unknown_pace() => "not known".to_string(),
        (false, None) => "later".to_string(),
    };
}

fn how_to_train(ui: &mut egui::Ui, skill: &SkillStanding)
{
    let say = |ui: &mut egui::Ui, hint: &Hint, text: &str| {
        explained_row(ui, hint, |ui| {
            ui.add(egui::Label::new(text).wrap());
        });
    };
    say(ui, &hints::story::SKILL_LEVEL, &skill.level_in_words());
    if let Some(now) = &skill.now
    {
        way_rows(ui, now);
        if now.up_to < skill.max
        {
            say(ui, &hints::story::SKILL_LEADS, &now.result_in_words());
        }
    }
    if let Some(later) = &skill.later
    {
        say(ui, &hints::story::SKILL_LATER, &format!("{}, {}", later.in_words(), later.result_in_words()));
    }
    for goal in skill.goals.iter().filter(|goal| return goal.needed_for.is_some())
    {
        say(ui, &hints::story::SKILL_NEEDS, goal.in_words().trim_start_matches("needs "));
    }
    if let Some(good_for) = &skill.good_for
    {
        explained_row(ui, &hints::story::SKILL_GOOD_FOR, |ui| {
            let ink = colors(ui).muted;
            ui.add(egui::Label::new(egui::RichText::new(good_for).color(ink)).wrap());
        });
    }
}

fn way_rows(ui: &mut egui::Ui, way: &Training)
{
    let facts = [
        (&hints::story::SKILL_DO, Some(&way.what)),
        (&hints::story::SKILL_WHERE, way.place.as_ref()),
        (&hints::story::SKILL_AMOUNT, way.amount.as_ref()),
        (&hints::story::SKILL_DETAILS, way.note.as_ref()),
    ];
    for (hint, text) in facts
    {
        if let Some(text) = text
        {
            explained_row(ui, hint, |ui| {
                ui.add(egui::Label::new(text.as_str()).wrap());
            });
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::{MissedBy, SkillGoal};

    fn skill(name: &str, group: &str, level: Option<f64>, seconds_left: Option<u64>) -> SkillStanding
    {
        return SkillStanding {
            category: "skills".to_string(),
            item: name.to_lowercase(),
            name: name.to_string(),
            group: group.to_string(),
            max: 100.0,
            level,
            rank: None,
            good_for: None,
            goals: Vec::new(),
            seconds_left,
            now: None,
            later: None,
            shut: None,
        };
    }

    #[test]
    fn a_skill_says_in_a_word_what_is_left_of_it()
    {
        assert_eq!(short_time(&skill("Dive", "Body", Some(100.0), None)), "done");
        assert_eq!(short_time(&skill("Dive", "Body", Some(10.0), Some(1020))), "17 min");
        assert_eq!(short_time(&skill("Dive", "Body", Some(10.0), None)), "later");
        assert_eq!(short_time(&skill("Dive", "Body", None, None)), "not known");
        let lost = Some(Availability::Missed { by: MissedBy::Ended(String::new()) });
        assert_eq!(short_time(&SkillStanding { shut: lost, ..skill("Dive", "Body", Some(10.0), None) }), "missed");
    }

    #[test]
    fn a_skill_says_what_it_is_trained_for_first()
    {
        let goal = |name: &str, level: f64, seconds: Option<u64>, opens: Option<&str>| {
            let opens = opens.map(str::to_string);
            return SkillGoal { level, name: name.to_string(), needed_for: Some(format!("races/{level}")), opens, seconds };
        };
        let with = |goals: Vec<SkillGoal>| return nearest_goal(&SkillStanding { goals, ..skill("Ride", "Body", Some(10.0), Some(1020)) });
        assert_eq!(with(vec![goal("Far", 40.0, Some(600), None), goal("Near", 20.0, Some(180), None)]).as_deref(), Some("3 min to “Near”"));
        assert_eq!(with(vec![goal("Later", 20.0, Some(60), Some("after “It”"))]), None, "what the story still shuts is no aim now");
        assert_eq!(with(vec![goal("Slow", 20.0, None, None)]).as_deref(), Some("“Slow” needs 20"));
    }

    #[test]
    fn groups_keep_the_order_of_the_package()
    {
        let skills = [
            skill("Dive", "Body", Some(100.0), None),
            skill("Pistol", "Weapons", Some(1.0), None),
            skill("Run", "Body", Some(1.0), None),
        ];
        assert_eq!(groups_of(&skills), ["Body", "Weapons"]);
        assert_eq!(done_in_words(skills.iter()), "1 of 3 at the maximum");
    }
}
