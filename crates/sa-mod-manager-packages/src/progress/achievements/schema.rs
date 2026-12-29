//! The `achievements.toml` file, strictly parsed. Every pattern has to name an
//! item of the checklist, and every achievement stands in it once.

use crate::prelude::*;
use super::{AchievementTie, AchievementTies, Ask, Bound, Patterns};
use super::super::schema::ProgressLayout;
use super::super::story::item_key;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AchievementsFile
{
    #[serde(default, rename = "achievement")]
    achievements: Vec<AchievementSchema>,
    #[serde(default)]
    untied: Vec<UntiedSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AchievementSchema
{
    id: String,
    #[serde(default)]
    items: Vec<ItemsSchema>,
    #[serde(default)]
    fields: Vec<FieldsSchema>,
    game_percent: Option<u64>,
    what: Option<String>,
    also: Option<String>,
}

/// One pattern, or several that count together.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum PatternsSchema
{
    One(String),
    Several(Vec<String>),
}

impl PatternsSchema
{
    /// The patterns, or nothing when one is empty or there is none.
    fn read(self) -> Option<Patterns>
    {
        let patterns = match self
        {
            Self::One(pattern) => vec![pattern],
            Self::Several(patterns) => patterns,
        };
        let is_usable = !patterns.is_empty() && patterns.iter().all(|pattern| return !pattern.trim().is_empty());
        return is_usable.then_some(Patterns(patterns));
    }
}

/// A pattern, or patterns with how many of their items are enough.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ItemsSchema
{
    All(String),
    Some(EnoughSchema),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnoughSchema
{
    of: PatternsSchema,
    needed: u64,
}

/// Values of the save, of which each has to be so high or all together.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldsSchema
{
    of: PatternsSchema,
    each: Option<f64>,
    at_most: Option<f64>,
    sum: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UntiedSchema
{
    ids: Vec<String>,
    why: String,
}

/// Read a package's `achievements.toml` for its checklist.
pub fn parse_achievements(text: &str, progress: &ProgressLayout) -> Result<AchievementTies, AppError>
{
    let file: AchievementsFile = toml::from_str(text).map_err(|err| return invalid(&err.to_string()))?;
    if file.achievements.is_empty() && file.untied.is_empty()
    {
        return Err(invalid("it declares neither an [[achievement]] nor an [[untied]] table"));
    }
    let mut seen = BTreeSet::new();
    let mut ties = Vec::with_capacity(file.achievements.len());
    for achievement in file.achievements
    {
        if !seen.insert(achievement.id.clone())
        {
            return Err(invalid(&format!("it has `{}` twice", achievement.id)));
        }
        ties.push(read_tie(achievement, progress)?);
    }
    let mut untied = BTreeMap::new();
    for group in file.untied
    {
        if group.ids.is_empty() || group.why.trim().is_empty()
        {
            return Err(invalid("an [[untied]] table needs `ids`, and `why` no save can tell"));
        }
        for id in group.ids
        {
            if id.trim().is_empty() || !seen.insert(id.clone())
            {
                return Err(invalid(&format!("it has `{id}` twice, or without a name")));
            }
            untied.insert(id, group.why.clone());
        }
    }
    return Ok(AchievementTies { ties, untied });
}

fn invalid(reason: &str) -> AppError
{
    return AppError::Usage(format!("achievements.toml: {reason}"));
}

fn read_tie(achievement: AchievementSchema, progress: &ProgressLayout) -> Result<AchievementTie, AppError>
{
    let AchievementSchema { id, items, fields, game_percent, what, also } = achievement;
    let refuse = |reason: &str| return invalid(&format!("`{id}` {reason}"));
    if id.trim().is_empty()
    {
        return Err(invalid("an achievement needs an `id`"));
    }
    if items.is_empty() && fields.is_empty() && game_percent.is_none()
    {
        return Err(refuse("needs `items`, `fields` or `game_percent`; what no save can tell belongs in an [[untied]] table"));
    }
    let is_blank = |text: &Option<String>| return text.as_ref().is_some_and(|text| return text.trim().is_empty());
    if is_blank(&what) || is_blank(&also)
    {
        return Err(refuse("has an empty `what` or `also`"));
    }
    let mut asks = Vec::with_capacity(items.len().saturating_add(fields.len()));
    let mut categories: BTreeSet<&str> = BTreeSet::new();
    for schema in items
    {
        let (patterns, needed) = match schema
        {
            ItemsSchema::All(pattern) => (PatternsSchema::One(pattern), None),
            ItemsSchema::Some(enough) => (enough.of, Some(enough.needed)),
        };
        let patterns = patterns.read().ok_or_else(|| return refuse("has an empty name among its `items`"))?;
        for pattern in &patterns.0
        {
            if named_items(&Patterns(vec![pattern.clone()]), progress).is_empty()
            {
                return Err(refuse(&format!("names `{pattern}`, which the checklist does not have")));
            }
        }
        let named = named_items(&patterns, progress);
        let count = named.values().fold(0u64, |all, count| return all.saturating_add(*count));
        if needed.is_some_and(|needed| return needed == 0 || needed > count)
        {
            return Err(refuse(&format!("needs a number of `{}` from 1 to {count}", patterns.0.join("`, `"))));
        }
        categories.extend(named.into_keys());
        asks.push(Ask::Items { patterns, needed });
    }
    let has_figures = !fields.is_empty() || game_percent.is_some();
    for schema in fields
    {
        asks.push(read_values(schema).ok_or_else(|| {
            return refuse("needs `of` in each of its `fields`, and one of `each`, `at_most` and a `sum` above 0");
        })?);
    }
    if let Some(needed) = game_percent
    {
        if needed == 0 || needed > 100
        {
            return Err(refuse("needs a `game_percent` from 1 to 100"));
        }
        asks.push(Ask::GamePercent { needed });
    }
    if what.is_none() && (has_figures || categories.len() > 1)
    {
        return Err(refuse("needs `what` to say what is counted, as it is not the items of one category"));
    }
    return Ok(AchievementTie { id, asks, what, also });
}

fn read_values(schema: FieldsSchema) -> Option<Ask>
{
    let patterns = schema.of.read()?;
    return match (schema.each, schema.at_most, schema.sum)
    {
        (Some(least), None, None) if least.is_finite() => Some(Ask::Each { patterns, bound: Bound::AtLeast(least) }),
        (None, Some(most), None) if most.is_finite() => Some(Ask::Each { patterns, bound: Bound::AtMost(most) }),
        (None, None, Some(needed)) if needed > 0 => Some(Ask::Sum { patterns, needed }),
        _ => None,
    };
}

/// How many items the patterns name in each category that has one.
fn named_items<'a>(patterns: &Patterns, progress: &'a ProgressLayout) -> BTreeMap<&'a str, u64>
{
    let mut named: BTreeMap<&str, u64> = BTreeMap::new();
    for category in &progress.categories
    {
        for item in &category.items
        {
            if patterns.name(&item_key(&category.id, &item.id))
            {
                let count = named.entry(category.id.as_str()).or_default();
                *count = count.saturating_add(1);
            }
        }
    }
    return named;
}
