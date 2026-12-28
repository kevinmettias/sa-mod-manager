//! `skills.toml`: what the player's character can train, and how. Each skill is
//! an item of the checklist that is done at its highest level; the file adds the
//! ways to train it, how fast each is and what opens it, so that the checklist
//! can set the training as a task with the time it takes.

mod plan;
mod schema;
#[cfg(test)]
mod tests;
mod words;

use crate::prelude::*;
use super::report::CategoryProgress;
use super::save_fields::SaveFields;
use super::schema::{ProgressItem, ProgressLayout};
use super::story::{Availability, LowSkill, StoryStanding, item_key};
use self::plan::quickest_plan;
use self::words::whole_level;

pub use self::schema::parse_skills;
pub use self::words::time_in_words;

/// The skills of one package, in the order it lists them.
#[derive(Clone, Debug, Default)]
pub struct Skills
{
    skills: Vec<Skill>,
}

/// An item of the checklist, by its ids.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ItemRef
{
    category: String,
    item: String,
}

#[derive(Clone, Debug)]
struct Skill
{
    item: ItemRef,
    name: String,
    /// Under which heading it stands, such as "Weapons".
    group: String,
    /// The field that holds the level.
    path: String,
    max: f64,
    good_for: Option<String>,
    ranks: Vec<Rank>,
    wanted: Vec<Wanted>,
    ways: Vec<Way>,
}

/// A level that has a name in the game.
#[derive(Clone, Debug)]
struct Rank
{
    at: f64,
    name: String,
}

/// A level that something in the game asks for.
#[derive(Clone, Debug)]
struct Wanted
{
    level: f64,
    item: ItemRef,
}

/// One way to train a skill.
#[derive(Clone, Debug)]
struct Way
{
    what: String,
    place: Option<String>,
    note: Option<String>,
    pace: Pace,
    /// The level at which it stops helping.
    up_to: f64,
    /// What has to be done before it is open, and what closes it.
    after: Vec<ItemRef>,
    until: Vec<ItemRef>,
}

/// How fast a way is.
#[derive(Clone, Debug)]
enum Pace
{
    /// So many points each time, and the seconds that takes.
    Steady
    {
        gain: f64,
        seconds: f64,
        /// What one time is, such as "hit"; nothing when only the time counts.
        each: Option<String>,
    },
    /// One thing to finish, which gives so many points, or everything up to the
    /// level at which it stops helping.
    Once
    {
        seconds: f64,
        gives: Option<f64>,
    },
    /// It helps, but nobody knows how fast.
    Unknown,
}

/// Where one skill stands in a save, and how to go on.
#[derive(Clone, Debug, Serialize)]
pub struct SkillStanding
{
    pub category: String,
    pub item: String,
    pub name: String,
    pub group: String,
    pub max: f64,
    /// Nothing when the save does not hold it, or not yet.
    pub level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<String>,
    /// What a high level is good for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub good_for: Option<String>,
    /// The next levels that have a name or that something asks for.
    pub goals: Vec<SkillGoal>,
    /// Why nobody can train it now: the story opens it later, for the first time
    /// or again, or it is missed. No way is open then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shut: Option<Availability>,
    /// The seconds to the highest level with the ways that are open; nothing
    /// when none leads there yet or its pace is not known, and none at the highest
    /// level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds_left: Option<u64>,
    /// The way to go on with now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<Training>,
    /// A better way that something still has to open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub later: Option<Training>,
}

/// A level to reach, and what it brings.
#[derive(Clone, Debug, Serialize)]
pub struct SkillGoal
{
    pub level: f64,
    /// The name of the rank, or of the item that asks for the level.
    pub name: String,
    /// The item that cannot be done below the level, as `category/item`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needed_for: Option<String>,
    /// Such as "after “Doberman”", for an item that the story opens later.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
}

/// One way to train, for the level a save has.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Training
{
    pub what: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// How often, for a way that is counted, such as "300 hits".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<String>,
    /// The level it leads to, and the seconds until then where they are known.
    pub up_to: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    /// What still has to be done before it is open.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub opens_after: Vec<String>,
}

impl SkillStanding
{
    /// Whether nothing is left to train.
    pub fn is_done(&self) -> bool
    {
        return self.level.is_some_and(|level| return level >= self.max);
    }

    /// The share of the highest level that is reached, from 0 to 1.
    pub fn share(&self) -> f32
    {
        let percent = self.level.map_or(0.0, |level| return (level / self.max * 100.0).floor());
        return f32::from(format!("{percent:.0}").parse::<u8>().unwrap_or(0).min(100)) / 100.0;
    }

    /// The items that ask for a higher level than the save has, by their key; none
    /// when the save does not hold the level.
    pub(super) fn too_low_for(&self) -> impl Iterator<Item = (&str, LowSkill)>
    {
        return self.goals.iter().filter_map(|goal| {
            let (from, to) = (whole_level(self.level?), whole_level(goal.level));
            return Some((goal.needed_for.as_deref()?, LowSkill { name: self.name.clone(), from, to, seconds: goal.seconds }));
        });
    }

    /// The seconds until something can be done that waits for the level alone.
    fn soonest_need(&self) -> Option<u64>
    {
        let needs = self.goals.iter().filter(|goal| return goal.needed_for.is_some() && goal.opens.is_none());
        return needs.filter_map(|goal| return goal.seconds).min();
    }
}

impl ProgressLayout
{
    /// Where every skill stands in a save; nothing without a `skills.toml`.
    pub(super) fn skill_standings(
        &self,
        fields: &SaveFields<'_>,
        categories: &[CategoryProgress],
        story: Option<&StoryStanding>,
    ) -> Vec<SkillStanding>
    {
        let Some(skills) = &self.skills else
        {
            return Vec::new();
        };
        let saved = SavedItems { progress: self, categories, story };
        return skills
            .skills
            .iter()
            .filter(|skill| return self.categories.iter().any(|category| return category.id == skill.item.category))
            .map(|skill| {
                let level = fields.value(&skill.path).and_then(serde_json::Value::as_f64);
                return self.standing_of(skill, level.filter(|_| return self.is_begun(&skill.item, fields)), &saved);
            })
            .collect();
    }

    /// Its figure counts from the state that its `amount` waits for, if it has one.
    fn is_begun(&self, item: &ItemRef, fields: &SaveFields<'_>) -> bool
    {
        let Some(category) = self.categories.iter().find(|category| return category.id == item.category) else
        {
            return true;
        };
        let index = category.items.iter().position(|known| return known.id == item.item);
        return index.and_then(|index| return category.amounts.get(&index)).is_none_or(|amount| return amount.is_told(fields));
    }

    fn standing_of(&self, skill: &Skill, level: Option<f64>, saved: &SavedItems<'_>) -> SkillStanding
    {
        let level = level.map(|level| return level.clamp(0.0, skill.max));
        let shut = saved.availability(&skill.item).filter(|own| return own.is_shut());
        // Each way waits for what the skill itself waits for, and a missed skill has none.
        let after_that = if let Some(Availability::Later(waiting)) = shut { waiting.after.as_slice() } else { &[] };
        let is_missed = matches!(shut, Some(Availability::Missed { .. }));
        // What the save does not tell is no reason to hide a way.
        let missing = |way: &Way| -> Vec<String> {
            let own = way.after.iter().filter(|item| return saved.is_done(item) == Some(false)).map(|item| return self.name_of(item));
            return after_that.iter().cloned().chain(own.filter(|name| return !after_that.contains(name))).collect();
        };
        let is_closed = |way: &Way| return is_missed || way.until.iter().any(|item| return saved.is_done(item) == Some(true));
        let (open, waiting): (Vec<&Way>, Vec<&Way>) = skill
            .ways
            .iter()
            .filter(|way| return !is_closed(way))
            .partition(|way| return shut.is_none() && missing(way).is_empty());
        let from = level.unwrap_or(0.0);
        let to = |target: f64| return quickest_plan(&open, from, target);
        let whole = to(skill.max);
        let now = whole.first.map(|way| return way.training(from, Vec::new()));
        let later = waiting
            .iter()
            .filter(|way| return way.up_to > from)
            .min_by(|left, right| return left.seconds_a_point(from).total_cmp(&right.seconds_a_point(from)))
            .filter(|way| return whole.first.is_none_or(|best| return way.is_much_better_than(best, from)))
            .map(|way| return way.training(from, missing(way)));
        let goal = |level: f64, name: String| return SkillGoal { level, name, needed_for: None, opens: None, seconds: to(level).seconds };
        let ranks = skill.ranks.iter().map(|rank| return goal(rank.at, rank.name.clone()));
        let wanted = skill.wanted.iter().filter(|wanted| return saved.is_left(&wanted.item)).map(|wanted| {
            let opens = saved.opens(&wanted.item);
            let needed_for = Some(item_key(&wanted.item.category, &wanted.item.item));
            return SkillGoal { needed_for, opens, ..goal(wanted.level, self.name_of(&wanted.item)) };
        });
        let mut goals: Vec<SkillGoal> = ranks.chain(wanted).filter(|goal| return goal.level > from).collect();
        goals.sort_by(|left, right| return left.level.total_cmp(&right.level));
        let is_at_max = level.is_some_and(|level| return level >= skill.max);
        return SkillStanding {
            category: skill.item.category.clone(),
            item: skill.item.item.clone(),
            name: skill.name.clone(),
            group: skill.group.clone(),
            max: skill.max,
            level,
            rank: skill.ranks.iter().rfind(|rank| return level.is_some_and(|level| return level >= rank.at)).map(|rank| return rank.name.clone()),
            good_for: skill.good_for.clone(),
            goals,
            shut: shut.cloned(),
            seconds_left: if is_at_max { None } else { whole.seconds },
            now: if is_at_max { None } else { now },
            later: if is_at_max { None } else { later },
        };
    }

    fn name_of(&self, item: &ItemRef) -> String
    {
        return self.item_at(item).map_or_else(|| return item.item.clone(), |item| return item.name.clone());
    }

    fn item_at(&self, item: &ItemRef) -> Option<&ProgressItem>
    {
        let category = self.categories.iter().find(|category| return category.id == item.category)?;
        return category.items.iter().find(|known| return known.id == item.item);
    }
}

/// What a save tells about the items that the skills name.
struct SavedItems<'a>
{
    progress: &'a ProgressLayout,
    categories: &'a [CategoryProgress],
    story: Option<&'a StoryStanding>,
}

impl SavedItems<'_>
{
    /// Whether an item is done, or nothing when the save does not tell.
    fn is_done(&self, item: &ItemRef) -> Option<bool>
    {
        let mut known = self.progress.categories.iter().zip(self.categories);
        let (category, report) = known.find(|(category, _)| return category.id == item.category)?;
        let index = category.items.iter().position(|known| return known.id == item.item)?;
        return report.item_states.get(index).copied().flatten();
    }

    /// Whether an item is still to be done, and can be.
    fn is_left(&self, item: &ItemRef) -> bool
    {
        return self.is_done(item) != Some(true) && !matches!(self.availability(item), Some(Availability::Missed { .. }));
    }

    /// When an item opens that is closed now.
    fn opens(&self, item: &ItemRef) -> Option<String>
    {
        let standing = self.story?.of(&item.category, &item.item)?;
        return if matches!(standing.availability, Availability::Later(_)) { standing.hint() } else { None };
    }

    fn availability(&self, item: &ItemRef) -> Option<&Availability>
    {
        return self.story?.of(&item.category, &item.item).map(|standing| return &standing.availability);
    }
}

/// The skills to train next, at most `limit`: first what something waits for that
/// could be done now, then what reaches its highest level soonest. A skill that
/// the story shuts has no way to go on with now, so it is none of them.
pub fn train_next(skills: &[SkillStanding], limit: usize) -> Vec<&SkillStanding>
{
    let mut left: Vec<&SkillStanding> = skills.iter().filter(|skill| return skill.now.is_some() && !skill.is_done()).collect();
    left.sort_by_key(|skill| {
        let soonest = skill.soonest_need();
        return (soonest.is_none(), soonest.or(skill.seconds_left).unwrap_or(u64::MAX));
    });
    left.truncate(limit);
    return left;
}
