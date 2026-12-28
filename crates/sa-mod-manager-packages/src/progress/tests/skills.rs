//! Skills: where the level stands, what to train next, and what is refused.

use super::*;
use crate::progress::{SkillGoal, SkillStanding, train_next};
use crate::progress::skills::parse_skills;

const CHECKLIST: &str = r#"
[[category]]
id = "skills"
name = "Skills"
item = [
    { id = "lungs", name = "Lung capacity", state = { field = "counters.snapshots", at_least = 1000 } },
    { id = "aim", name = "Pistol", state = { field = "progress.percent_complete", at_least = 100 } },
]

[[category]]
id = "missions"
name = "Missions"
item = [
    { id = "first", name = "First steps", state = { field = "jumps[0].completed" } },
    { id = "dive", name = "Deep dive", state = { field = "jumps[1].completed" } },
]
"#;

const SKILLS: &str = r#"
[[skill]]
item = "skills/lungs"
group = "Body"
good_for = "how long you can dive"
ranks = [{ at = 500, name = "Diver" }, { at = 1000, name = "Fish" }]
wanted = [{ level = 300, item = "missions/dive" }]

[[skill.way]]
do = "Stay under water"
place = "any deep water"
gain = 50
every = 60

[[skill.way]]
do = "Take the course"
takes = 120
up_to = 800
after = ["missions/first"]

[[skill]]
item = "skills/aim"
group = "Weapons"

[[skill.way]]
do = "Shoot tyres"
gain = 0.5
each = "hit on a tyre"
a_minute = 40
until = ["missions/dive"]
"#;

const STORY: &str = r#"
[[available]]
items = ["missions/dive"]
after = ["missions/first"]
"#;

/// The skills of a save with this level of both, and these two missions done.
fn standing(lungs: u16, aim: u8, missions: [bool; 2]) -> Vec<SkillStanding>
{
    return report_with(SKILLS, lungs, aim, missions).skills;
}

fn standing_with(training: &str, lungs: u16, aim: u8, missions: [bool; 2]) -> Vec<SkillStanding>
{
    return report_with(training, lungs, aim, missions).skills;
}

fn report_with(training: &str, lungs: u16, aim: u8, missions: [bool; 2]) -> ProgressReport
{
    return report_in(STORY, training, lungs, aim, missions);
}

fn report_in(story: &str, training: &str, lungs: u16, aim: u8, missions: [bool; 2]) -> ProgressReport
{
    return report_of(CHECKLIST, story, training, lungs, aim, missions);
}

fn report_of(checklist: &str, story: &str, training: &str, lungs: u16, aim: u8, missions: [bool; 2]) -> ProgressReport
{
    let mut bytes = vec![0u8; 32];
    let [low, high] = lungs.to_le_bytes();
    for (at, value) in [(0, 4), (4, aim), (8, low), (9, high), (16, u8::from(missions[0])), (18, u8::from(missions[1]))]
    {
        *bytes.get_mut(at).expect("a byte of the save") = value;
    }
    let layout = parse_save_layout(SAVE_LAYOUT).expect("the layout parses");
    let annotated = layout.match_file("demo.sav", 32).expect("the format fits").interpret(&bytes).expect("the save reads");
    let mut progress = parse_progress(checklist).expect("the checklist parses");
    progress.story = Some(crate::progress::story::parse_story(story, &progress).expect("the story parses"));
    progress.skills = Some(parse_skills(training, &progress).expect("the skills parse"));
    return evaluate_progress(&progress, &annotated, &ManualMarks::default());
}

#[test]
fn a_skill_has_its_level_a_way_to_train_and_the_time_it_takes()
{
    let skills = standing(150, 90, [false, false]);
    let [lungs, aim] = skills.as_slice() else
    {
        panic!("two skills: {skills:?}");
    };
    assert_eq!(lungs.level_in_words(), "150 of 1000, about 17 min to the maximum");
    let now = lungs.now.as_ref().expect("a way that is open");
    assert_eq!((now.in_words().as_str(), now.seconds), ("Stay under water (any deep water)", Some(1020)));
    let goals: Vec<String> = lungs.goals.iter().map(SkillGoal::in_words).collect();
    assert_eq!(goals, [
        "needs 300 for “Deep dive”, open after “First steps”: about 3 min",
        "Diver at 500: about 7 min",
        "Fish at 1000: about 17 min",
    ]);
    let later = lungs.later.as_ref().expect("the course is quicker");
    assert_eq!(later.in_words(), "Take the course, after “First steps”");
    assert_eq!((aim.level_in_words().as_str(), aim.now.as_ref().and_then(|way| return way.amount.clone()).as_deref()),
        ("90 of 100, under a minute to the maximum", Some("20 hits on a tyre")));
}

#[test]
fn the_quickest_ways_follow_each_other_to_the_maximum()
{
    let skills = standing(500, 0, [true, false]);
    let lungs = skills.first().expect("the lungs");
    assert_eq!(lungs.now.as_ref().map(|way| return way.what.as_str()), Some("Take the course"));
    assert_eq!(lungs.seconds_left, Some(120 + 240), "the course up to 800, then 200 points under water");
    assert_eq!(lungs.rank.as_deref(), Some("Diver"));
    assert!(lungs.later.is_none(), "nothing better is still closed");
}

#[test]
fn a_course_that_gives_points_is_taken_once()
{
    let skills = standing_with(&SKILLS.replacen("takes = 120", "takes = 120\ngives = 200", 1), 100, 0, [true, false]);
    let lungs = skills.first().expect("the lungs");
    let now = lungs.now.as_ref().expect("the course");
    assert_eq!((now.what.as_str(), now.result_in_words().as_str()), ("Take the course", "to 300, about 2 min"));
    assert_eq!(lungs.seconds_left, Some(120 + 840), "the course to 300, then 700 points under water");
}

#[test]
fn a_way_of_unknown_pace_is_still_a_way()
{
    let text = SKILLS.replacen("gain = 0.5\neach = \"hit on a tyre\"\na_minute = 40\n", "", 1);
    let skills = standing_with(&text, 0, 20, [false, false]);
    let aim = skills.get(1).expect("the pistol");
    assert_eq!(aim.level_in_words(), "20 of 100, nobody knows how long to the maximum");
    assert_eq!(aim.now.as_ref().map(|now| return now.result_in_words()).as_deref(), Some("to 100, time not known"));
    assert!(aim.has_unknown_pace() && aim.seconds_left.is_none());
}

#[test]
fn what_a_mission_waits_for_is_trained_first()
{
    let named = |skills: &[SkillStanding]| return train_next(skills, 5).iter().map(|skill| return skill.name.clone()).collect::<Vec<_>>();
    assert_eq!(named(&standing(150, 99, [true, false])), ["Lung capacity", "Pistol"]);
    assert_eq!(named(&standing(150, 99, [false, false])), ["Pistol", "Lung capacity"], "the mission is not open yet");
    assert_eq!(named(&standing(300, 99, [true, false])), ["Pistol", "Lung capacity"], "the mission can be done");
    assert_eq!(named(&standing(1000, 100, [false, false])), Vec::<String>::new());
    let closed = standing(150, 99, [false, true]);
    assert_eq!(closed.get(1).map(SkillStanding::level_in_words).as_deref(), Some("99 of 100, no way to the maximum is open yet"));
}

#[test]
fn a_skill_that_the_story_shuts_is_no_task_and_says_why()
{
    // Nobody can train the lungs between the two missions, and the pistol only before the first.
    let rules = [("lungs", "until", "first"), ("lungs", "after", "dive"), ("aim", "until", "first")]
        .map(|(skill, when, mission)| return format!("\n[[available]]\nitems = [\"skills/{skill}\"]\n{when} = [\"missions/{mission}\"]\n"));
    let story = format!("{STORY}{}", rules.concat());
    let skills_at = |lungs: u16, missions: [bool; 2]| return report_in(&story, SKILLS, lungs, 99, missions).skills;
    let tasks = |skills: &[SkillStanding]| return train_next(skills, 5).iter().map(|skill| return skill.name.clone()).collect::<Vec<_>>();
    let levels = |skills: &[SkillStanding]| return skills.iter().map(SkillStanding::level_in_words).collect::<Vec<_>>();

    let before = skills_at(150, [false, false]);
    assert_eq!(tasks(&before), ["Pistol", "Lung capacity"]);
    assert!(before.iter().all(|skill| return skill.shut.is_none()));

    let between = skills_at(150, [true, false]);
    assert_eq!(tasks(&between), Vec::<String>::new());
    assert_eq!(levels(&between), [
        "150 of 1000, can be trained after “Deep dive”",
        "99 of 100, can no longer be trained: it ended with “First steps”",
    ]);
    assert!(between.iter().all(|skill| return skill.now.is_none() && skill.seconds_left.is_none()));
    let later: Vec<Option<String>> = between.iter().map(|skill| return skill.later.as_ref().map(crate::progress::Training::in_words)).collect();
    assert_eq!(later, [Some("Take the course, after “Deep dive”".to_string()), None], "the best way is told for the time it opens again");

    let after = skills_at(150, [true, true]);
    assert_eq!(tasks(&after), ["Lung capacity"], "the pistol stays missed");
    let done = skills_at(1000, [true, false]);
    assert_eq!(levels(&done).first().map(String::as_str), Some("1000 of 1000 (Fish), at the maximum"));
}

#[test]
fn what_a_skill_and_its_way_both_wait_for_is_named_once()
{
    let story = format!("{STORY}\n[[available]]\nitems = [\"skills/lungs\"]\nafter = [\"missions/first\"]\n");
    let skills = report_in(&story, SKILLS, 150, 99, [false, false]).skills;
    let lungs = skills.first().expect("the lungs");
    assert_eq!(lungs.level_in_words(), "150 of 1000, can be trained after “First steps”");
    assert_eq!(lungs.later.as_ref().map(crate::progress::Training::in_words).as_deref(), Some("Take the course, after “First steps”"));
}

#[test]
fn an_item_says_which_skill_is_too_low_for_it()
{
    let told = |lungs: u16, missions: [bool; 2]| {
        let story = report_with(SKILLS, lungs, 99, missions).story.expect("the package has a story");
        let dive = story.of("missions", "dive")?;
        return Some((dive.hint(), dive.in_words()));
    };
    let words = |hint: Option<&str>, all: &str| return Some((hint.map(str::to_string), all.to_string()));
    assert_eq!(
        told(150, [true, false]),
        words(Some("train Lung capacity first"), "Can be done now. Train first: Lung capacity from 150 to 300, about 2 min.")
    );
    assert_eq!(told(300, [true, false]), words(None, "Can be done now."), "the level is reached");
    assert_eq!(
        told(150, [false, false]),
        words(Some("after “First steps”"), "Opens after “First steps”. Train first: Lung capacity from 150 to 300, about 3 min.")
    );
    assert_eq!(told(150, [true, true]), None, "it is done");
}

#[test]
fn a_level_that_has_not_begun_is_not_told_as_none()
{
    let begun = "state = { field = \"counters.snapshots\", at_least = 1000 }, amount = { called = \"litres\", when = { field = \"jumps[0].completed\" } } },";
    let checklist = CHECKLIST.replace("state = { field = \"counters.snapshots\", at_least = 1000 } },", begun);
    let lungs = |first: bool| {
        let report = report_of(&checklist, STORY, SKILLS, 150, 0, [first, false]);
        return report.skills.into_iter().next().expect("the lungs");
    };
    assert_eq!((lungs(false).level, lungs(false).level_in_words().as_str()), (None, "not in this save yet"));
    assert_eq!(lungs(true).level, Some(150.0));
}

#[test]
fn times_are_told_as_estimates()
{
    let told = [30, 60, 1020, 5940, 6000, 7200, 9000].map(crate::progress::time_in_words);
    assert_eq!(told, ["under a minute", "about 1 min", "about 17 min", "about 99 min", "about 1 h 40 min", "about 2 h", "about 2 h 30 min"]);
}

#[test]
fn data_that_cannot_be_is_refused_when_it_loads()
{
    let progress = parse_progress(CHECKLIST).expect("the checklist parses");
    let refused = |from: &str, to: &str| {
        let text = SKILLS.replacen(from, to, 1);
        assert_ne!(text, SKILLS);
        return parse_skills(&text, &progress).expect_err("the data is wrong").to_string();
    };
    assert!(refused("skills/aim", "skills/golf").contains("`skills/golf`"));
    assert!(refused("item = \"skills/aim\"", "item = \"missions/first\"").contains("at_least"));
    assert!(refused("skills/aim", "skills/lungs").contains("twice"));
    assert!(refused("level = 300", "level = 3000").contains("goes up to 1000"));
    assert!(refused("every = 60", "a_minute = 60").contains("half a pace"));
    assert!(refused("gain = 50", "gain = 0").contains("half a pace"));
    assert!(refused("gain = 50", "gives = 50").contains("needs `takes`"));
    assert!(refused("up_to = 800", "up_to = 8000").contains("goes up to 1000"));
    assert!(refused("at = 500", "at = 1000").contains("lowest up"));
    assert!(refused("after = [\"missions/first\"]", "after = [\"missions/last\"]").contains("`missions/last`"));
    assert!(parse_skills("", &progress).expect_err("nothing in it").to_string().contains("no [[skill]]"));
}
