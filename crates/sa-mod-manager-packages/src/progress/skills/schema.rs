//! The `skills.toml` file, strictly parsed. Every skill, every level that is
//! asked for and everything that opens a way has to be an item of the checklist.

use crate::prelude::*;
use super::{ItemRef, Pace, Rank, Skill, Skills, Wanted, Way};
use super::super::schema::ProgressLayout;
use super::super::state::{ItemState, StateSpec};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillsFile
{
    #[serde(default, rename = "skill")]
    skills: Vec<SkillSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillSchema
{
    /// `category/item`: the item that is done at the highest level.
    item: String,
    #[serde(default)]
    group: String,
    good_for: Option<String>,
    #[serde(default)]
    ranks: Vec<RankSchema>,
    #[serde(default)]
    wanted: Vec<WantedSchema>,
    #[serde(default, rename = "way")]
    ways: Vec<WaySchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RankSchema
{
    at: f64,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WantedSchema
{
    level: f64,
    item: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WaySchema
{
    #[serde(rename = "do")]
    what: String,
    place: Option<String>,
    note: Option<String>,
    /// Points each time, …
    gain: Option<f64>,
    /// … which is every so many seconds, …
    every: Option<f64>,
    /// … or each hit, throw or lap, so many of them a minute.
    each: Option<String>,
    a_minute: Option<f64>,
    /// The seconds of a way that gives everything at once, at its end.
    takes: Option<f64>,
    /// The points of such a way when it does not lead to a fixed level.
    gives: Option<f64>,
    up_to: Option<f64>,
    #[serde(default)]
    after: Vec<String>,
    #[serde(default)]
    until: Vec<String>,
}

/// Read a package's `skills.toml` for its checklist.
pub fn parse_skills(text: &str, progress: &ProgressLayout) -> Result<Skills, AppError>
{
    let file: SkillsFile = toml::from_str(text).map_err(|err| return invalid(&err.to_string()))?;
    if file.skills.is_empty()
    {
        return Err(invalid("it declares no [[skill]] table"));
    }
    let mut seen = BTreeSet::new();
    let mut skills = Vec::with_capacity(file.skills.len());
    for skill in file.skills
    {
        if !seen.insert(skill.item.clone())
        {
            return Err(invalid(&format!("`{}` is there twice", skill.item)));
        }
        let item = skill.item.clone();
        skills.push(read_skill(skill, progress).map_err(|reason| return invalid(&format!("`{item}` {reason}")))?);
    }
    return Ok(Skills { skills });
}

fn invalid(reason: &str) -> AppError
{
    return AppError::Usage(format!("skills.toml: {reason}"));
}

fn read_skill(skill: SkillSchema, progress: &ProgressLayout) -> Result<Skill, String>
{
    let item = read_reference(&skill.item, progress)?;
    let name = progress.name_of(&item);
    let (path, max) = level_of(&item, progress)
        .ok_or("needs an item whose state is a `field` with the highest level as `at_least`")?;
    let is_level = |level: f64| return level.is_finite() && level > 0.0 && level <= max;
    if skill.ranks.iter().any(|rank| return !is_level(rank.at) || rank.name.trim().is_empty())
        || !skill.ranks.is_sorted_by(|left, right| return left.at < right.at)
    {
        return Err(format!("needs `ranks` with a name each, from the lowest up and at most at {max}"));
    }
    let mut wanted = Vec::with_capacity(skill.wanted.len());
    for asked in skill.wanted
    {
        if !is_level(asked.level)
        {
            return Err(format!("cannot be wanted at {}: it goes up to {max}", asked.level));
        }
        wanted.push(Wanted { level: asked.level, item: read_reference(&asked.item, progress)? });
    }
    if skill.ways.is_empty()
    {
        return Err("needs at least one [[skill.way]]".to_string());
    }
    let references = |list: &[String]| {
        return list.iter().map(|text| return read_reference(text, progress)).collect::<Result<Vec<ItemRef>, String>>();
    };
    let mut ways = Vec::with_capacity(skill.ways.len());
    for way in skill.ways
    {
        let up_to = way.up_to.unwrap_or(max);
        if !is_level(up_to)
        {
            return Err(format!("cannot be trained up to {up_to}: it goes up to {max}"));
        }
        if way.what.trim().is_empty()
        {
            return Err("has a way without `do`".to_string());
        }
        ways.push(Way {
            pace: read_pace(&way)?,
            up_to,
            after: references(&way.after)?,
            until: references(&way.until)?,
            what: way.what,
            place: way.place,
            note: way.note,
        });
    }
    let ranks = skill.ranks.into_iter().map(|rank| return Rank { at: rank.at, name: rank.name }).collect();
    return Ok(Skill { item, name, group: skill.group, path, max, good_for: skill.good_for, ranks, wanted, ways });
}

/// The field that holds the level of a skill, and the highest one.
fn level_of(item: &ItemRef, progress: &ProgressLayout) -> Option<(String, f64)>
{
    let category = progress.categories.iter().find(|category| return category.id == item.category)?;
    let index = category.items.iter().position(|known| return known.id == item.item)?;
    let StateSpec::PerItem { states, .. } = &category.state else
    {
        return None;
    };
    let ItemState::Field { path, condition } = states.get(index)? else
    {
        return None;
    };
    let max = condition.at_least.as_ref()?.as_f64()?;
    return (category.companion.is_none() && max.is_finite() && max > 0.0).then(|| return (path.clone(), max));
}

fn read_reference(text: &str, progress: &ProgressLayout) -> Result<ItemRef, String>
{
    let named = text.split_once('/').map(|(category, item)| {
        return ItemRef { category: category.to_string(), item: item.to_string() };
    });
    return named
        .filter(|item| return progress.item_at(item).is_some())
        .ok_or_else(|| return format!("names `{text}`, which the checklist does not have"));
}

fn read_pace(way: &WaySchema) -> Result<Pace, String>
{
    let positive = |number: Option<f64>| return number.filter(|number| return number.is_finite() && *number > 0.0);
    if way.gives.is_some() && (way.takes.is_none() || positive(way.gives).is_none())
    {
        return Err(format!("has the way `{}` whose `gives` needs `takes` and some points", way.what));
    }
    let pace = match (way.gain, way.every, way.each.as_ref(), way.a_minute, way.takes)
    {
        (Some(_), Some(_), None, None, None) => positive(way.gain)
            .zip(positive(way.every))
            .map(|(gain, seconds)| return Pace::Steady { gain, seconds, each: None }),
        (Some(_), None, Some(each), Some(_), None) => positive(way.gain)
            .zip(positive(way.a_minute))
            .filter(|_| return !each.trim().is_empty())
            .map(|(gain, a_minute)| return Pace::Steady { gain, seconds: 60.0 / a_minute, each: Some(each.clone()) }),
        (None, None, None, None, Some(_)) => positive(way.takes).map(|seconds| return Pace::Once { seconds, gives: way.gives }),
        (None, None, None, None, None) => Some(Pace::Unknown),
        _ => None,
    };
    return pace.ok_or_else(|| {
        return format!(
            "has the way `{}` with half a pace: give `gain` and `every` seconds, `gain`, `each` and `a_minute`, `takes` seconds, or nothing where it is not known",
            way.what
        );
    });
}
