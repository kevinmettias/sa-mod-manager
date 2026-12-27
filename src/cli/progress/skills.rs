//! `progress --skills`: what the character can train, the best way at this
//! point of the story, and how long it takes to the maximum.

use crate::capabilities::progress::{ManualMarks, SkillGoal, SkillStanding, time_in_words, train_next};
use crate::cli::print_json_report;
use crate::prelude::AppError;
use super::OpenedChecklist;

/// How many skills are named to train next.
const NEXT: usize = 3;

pub(super) fn print_skills(opened: &OpenedChecklist, json: bool) -> Result<(), AppError>
{
    let report = opened.checklist.report(&ManualMarks::default());
    let skills = &report.skills;
    let next = train_next(skills, NEXT);
    if json
    {
        return print_json_report(&serde_json::json!({
            "package": report.package,
            "save": opened.place,
            "train_next": next.iter().map(|skill| return format!("{}/{}", skill.category, skill.item)).collect::<Vec<String>>(),
            "skills": skills,
        }));
    }
    println!("save: {}", opened.place);
    if skills.is_empty()
    {
        println!("there is nothing to train: the package names no skills for the game of this save");
        return Ok(());
    }
    let done = skills.iter().filter(|skill| return skill.is_done()).count();
    let left = skills.iter().filter_map(|skill| return skill.seconds_left).fold(0u64, u64::saturating_add);
    println!("skills at the maximum: {done} of {}; {} of training for the rest", skills.len(), time_in_words(left));
    for (place, skill) in next.iter().enumerate()
    {
        let way = skill.now.as_ref().map_or_else(String::new, |now| return now.in_words());
        println!("train next {}: {}, {} — {way}", place.saturating_add(1), skill.name, skill.level_in_words());
        for goal in skill.goals.iter().filter(|goal| return goal.needed_for.is_some())
        {
            println!("  {}", goal.in_words());
        }
    }
    let mut group = "";
    for skill in skills
    {
        if skill.group != group
        {
            group = skill.group.as_str();
            println!("{group}");
        }
        print_skill(skill);
    }
    return Ok(());
}

fn print_skill(skill: &SkillStanding)
{
    println!("  {}: {}", skill.name, skill.level_in_words());
    if skill.is_done()
    {
        return;
    }
    if let Some(good_for) = &skill.good_for
    {
        println!("    good for: {good_for}");
    }
    if let Some(now) = &skill.now
    {
        println!("    now: {}", now.in_words());
        if now.up_to < skill.max
        {
            println!("      it leads {}", now.result_in_words());
        }
        if let Some(note) = &now.note
        {
            println!("      {note}");
        }
    }
    if let Some(later) = &skill.later
    {
        println!("    better later: {}, {}", later.in_words(), later.result_in_words());
    }
    let goals: Vec<String> = skill.goals.iter().filter(|goal| return goal.level < skill.max).map(SkillGoal::in_words).collect();
    if !goals.is_empty()
    {
        println!("    on the way: {}", goals.join("; "));
    }
}
