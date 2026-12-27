//! What the character can train, under the story: the skills to train next, and
//! every other by its group. A click on one opens how to train it at this point
//! of the story, and how long that takes.

use eframe::egui::{self, collapsing_header::CollapsingState};
use super::super::cards::{card, fold, fold_icon, heading};
use super::super::fact_table::row;
use super::super::icons::Icon;
use super::super::progress_marks::progress_bar;
use super::super::super::theme::{self, colors};
use super::super::super::window::Checklist;
use crate::capabilities::progress::{Availability, SkillStanding, Training, time_in_words, train_next};

/// How many skills are named to train next.
const NEXT: usize = 3;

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
            heading(ui, Icon::Clock, "Skills to train");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::muted(ui, done_in_words(skills.iter())));
            });
        });
        let next = train_next(skills, NEXT);
        if next.is_empty()
        {
            ui.label("Nothing is left that can be trained now.");
        }
        for (place, skill) in next.iter().enumerate()
        {
            // The first is the task: how to do it is seen at once.
            skill_row(ui, skill, ("next", place), place == 0);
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
            fold(format!("{name}: {}", done_in_words(members())))
                .id_salt(("skill_group", group))
                .show(ui, |ui| {
                    for (place, skill) in members().enumerate()
                    {
                        skill_row(ui, skill, (group, place), false);
                    }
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
    let (done, all) = skills.fold((0usize, 0usize), |(done, all), skill| {
        return (done.saturating_add(usize::from(skill.is_done())), all.saturating_add(1));
    });
    return format!("{done} of {all} at the maximum");
}

/// The name and the level of a skill, and how to train it once it is opened.
fn skill_row(ui: &mut egui::Ui, skill: &SkillStanding, place: (&str, usize), is_open: bool)
{
    let id = ui.make_persistent_id(("skill", place, &skill.category, &skill.item));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, is_open);
    let line = ui.horizontal(|ui| {
        let button = state.show_toggle_button(ui, fold_icon);
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(theme::muted(ui, short_time(skill)));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let name = egui::Label::new(theme::strong(ui, skill.name.as_str(), theme::BODY_SIZE));
                        if ui.add(name.truncate().selectable(false).sense(egui::Sense::click())).clicked()
                        {
                            state.toggle(ui);
                        }
                    });
                });
            });
            let width = ui.available_width();
            progress_bar(ui, width, skill.share()).on_hover_text(skill.level_in_words());
        });
        return button;
    });
    state.show_body_indented(&line.inner, ui, |ui| how_to_train(ui, skill));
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
    let say = |ui: &mut egui::Ui, label: &str, text: &str| {
        row(ui, label, |ui| {
            ui.add(egui::Label::new(text).wrap());
        });
    };
    say(ui, "Level", &skill.level_in_words());
    if let Some(now) = &skill.now
    {
        way_rows(ui, "Do", now);
        if now.up_to < skill.max
        {
            say(ui, "Leads", &now.result_in_words());
        }
    }
    if let Some(later) = &skill.later
    {
        say(ui, "Better later", &format!("{}, {}", later.in_words(), later.result_in_words()));
    }
    for goal in skill.goals.iter().filter(|goal| return goal.needed_for.is_some())
    {
        say(ui, "Needs", goal.in_words().trim_start_matches("needs "));
    }
    if let Some(good_for) = &skill.good_for
    {
        row(ui, "Good for", |ui| {
            let ink = colors(ui).muted;
            ui.add(egui::Label::new(egui::RichText::new(good_for).color(ink)).wrap());
        });
    }
}

fn way_rows(ui: &mut egui::Ui, label: &str, way: &Training)
{
    let facts = [(label, Some(&way.what)), ("Where", way.place.as_ref()), ("How often", way.amount.as_ref()), ("Details", way.note.as_ref())];
    for (label, text) in facts
    {
        if let Some(text) = text
        {
            row(ui, label, |ui| {
                ui.add(egui::Label::new(text.as_str()).wrap());
            });
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::MissedBy;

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
