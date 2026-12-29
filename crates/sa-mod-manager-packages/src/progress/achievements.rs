//! `achievements.toml`: what of the checklist, and of the save beside it, the
//! achievements of the store ask for. So a locked achievement can say how far
//! the save is with it, and one that no save can tell says why.

mod schema;

use crate::prelude::*;
use crate::save_layout::annotated::{AnnotatedField, AnnotatedLayout};
use super::item_patterns::matches_pattern;
use super::report::{CategoryProgress, ProgressReport};
use super::schema::{ProgressCategory, ProgressLayout};
use super::steps::ItemSteps;
use super::story::item_key;

pub use self::schema::parse_achievements;

/// The numbers that this module counts with end here, so that they are exact in
/// a value of the save, which is a number with a point.
const LARGEST_COUNT: f64 = 9_007_199_254_740_992.0;

/// What a package says about the achievements of its game.
#[derive(Clone, Debug)]
pub struct AchievementTies
{
    ties: Vec<AchievementTie>,
    /// Why a save cannot tell, by achievement.
    untied: BTreeMap<String, String>,
}

/// What one achievement asks for.
#[derive(Clone, Debug)]
struct AchievementTie
{
    id: String,
    asks: Vec<Ask>,
    /// What is counted, such as `stunt jumps`.
    what: Option<String>,
    /// What it asks for besides, which the save does not show.
    also: Option<String>,
}

/// One thing that an achievement asks for.
#[derive(Clone, Debug)]
enum Ask
{
    /// The items of the checklist that the patterns name; all of them, or only so many.
    Items
    {
        patterns: Patterns,
        needed: Option<u64>,
    },
    /// Every value of the save that the patterns name has to be within the bound.
    Each
    {
        patterns: Patterns,
        bound: Bound,
    },
    /// The values of the save that the patterns name have to be this high together.
    Sum
    {
        patterns: Patterns,
        needed: u64,
    },
    /// The game's own completion figure has to be this high.
    GamePercent
    {
        needed: u64,
    },
}

/// What a value of the save has to be.
#[derive(Clone, Copy, Debug)]
enum Bound
{
    AtLeast(f64),
    /// What only gets higher, such as a time, is out of reach once it is above this.
    AtMost(f64),
}

impl Bound
{
    fn holds(self, value: f64) -> bool
    {
        return match self
        {
            Self::AtLeast(least) => value >= least,
            Self::AtMost(most) => value <= most,
        };
    }
}

/// The names of items or values, in which a `*` stands for any characters.
#[derive(Clone, Debug)]
struct Patterns(Vec<String>);

impl Patterns
{
    fn name(&self, key: &str) -> bool
    {
        return self.0.iter().any(|pattern| return matches_pattern(pattern, key));
    }
}

/// Something that an achievement still needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LeftForAchievement
{
    /// The item as `category/item`, or the path of the value in the save.
    pub key: String,
    pub name: String,
    /// How far the item is, where it takes more than one step. Of a value, whose name
    /// says what it is, they are not called anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<ItemSteps>,
}

impl LeftForAchievement
{
    /// The name, and how far it is: `Win the bets (3 of 10 bets)`.
    pub fn in_words(&self) -> String
    {
        return match self.steps.as_ref().and_then(ItemSteps::in_words)
        {
            Some(steps) => format!("{} ({})", self.name, steps.trim_end()),
            None => self.name.clone(),
        };
    }
}

/// How far a save is with one achievement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AchievementStanding
{
    pub id: String,
    pub done: u64,
    pub needed: u64,
    /// How many of those that are not counted as done the save has no word on.
    #[serde(skip_serializing_if = "is_none_unknown")]
    pub unknown: u64,
    /// What is counted, such as `stunt jumps`.
    pub what: String,
    /// What is left, where the save says which: it can keep a mere count.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<LeftForAchievement>,
    /// What it asks for besides, which the save does not show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub also: Option<String>,
}

// serde hands the field over by reference
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_none_unknown(unknown: &u64) -> bool
{
    return *unknown == 0;
}

impl AchievementStanding
{
    /// Whether the save has everything that it can show of the achievement.
    pub fn is_met(&self) -> bool
    {
        return self.done >= self.needed;
    }

    /// What takes one item that is counted is as far as that item: 3 of 10 bets
    /// says more than 0 of 1. A time and a share stay with the item, which has words for them.
    fn counted_by_its_only_item(mut self) -> Self
    {
        if self.needed != 1 || self.unknown > 0
        {
            return self;
        }
        if let [only] = self.left.as_mut_slice()
            && let Some(steps) = only.steps.take_if(|steps| {
                let has_own_words = steps.called.is_empty() || steps.is_time() || steps.is_percent();
                return steps.done < steps.count && !has_own_words;
            })
        {
            self.done = as_count(steps.done);
            self.needed = as_count(steps.count);
            self.what = steps.called;
        }
        return self;
    }
}

/// How far one [`Ask`] is.
#[derive(Default)]
struct Reached
{
    done: u64,
    needed: u64,
    unknown: u64,
    left: Vec<LeftForAchievement>,
}

impl AchievementTies
{
    /// Every achievement that the package says something about.
    pub fn ids(&self) -> impl Iterator<Item = &str>
    {
        return self.ties.iter().map(|tie| return tie.id.as_str()).chain(self.untied.keys().map(String::as_str));
    }

    /// The achievements that a save can tell something about.
    pub fn tied_ids(&self) -> impl Iterator<Item = &str>
    {
        return self.ties.iter().map(|tie| return tie.id.as_str());
    }

    /// The names of the values that the achievements ask the save for.
    #[cfg(test)]
    pub(super) fn names_of_values(&self) -> Vec<&str>
    {
        let asks = self.ties.iter().flat_map(|tie| return &tie.asks);
        return asks
            .filter_map(|ask| match ask
            {
                Ask::Each { patterns, .. } | Ask::Sum { patterns, .. } => Some(&patterns.0),
                Ask::Items { .. } | Ask::GamePercent { .. } => None,
            })
            .flatten()
            .map(String::as_str)
            .collect();
    }

    /// Why no save can tell how far the player is with an achievement.
    pub fn reason_untied(&self, id: &str) -> Option<&str>
    {
        return self.untied.get(id).map(String::as_str);
    }

    /// How far one save is with each achievement. What belongs to another story
    /// of the game than the save's is left out.
    pub fn in_save(
        &self,
        progress: &ProgressLayout,
        annotated: &AnnotatedLayout,
        report: &ProgressReport,
    ) -> Vec<AchievementStanding>
    {
        let lists = progress
            .categories
            .iter()
            .filter_map(|category| {
                return report.categories.iter().find(|shown| return shown.id == category.id).map(|shown| return (category, shown));
            })
            .collect();
        let save = CheckedSave {
            lists,
            steps: &report.steps,
            fields: &annotated.fields,
            game_percent: report.game_percent.as_ref().and_then(percent_of),
        };
        return self.ties.iter().filter_map(|tie| return tie.in_save(&save)).collect();
    }
}

/// The save as an achievement looks at it.
struct CheckedSave<'a>
{
    /// Each category of the checklist that applies to the save, with its result.
    lists: Vec<(&'a ProgressCategory, &'a CategoryProgress)>,
    /// How far the items are that take more than one step.
    steps: &'a BTreeMap<String, ItemSteps>,
    fields: &'a [AnnotatedField],
    game_percent: Option<u64>,
}

impl AchievementTie
{
    fn in_save(&self, save: &CheckedSave<'_>) -> Option<AchievementStanding>
    {
        let mut all = Reached::default();
        for ask in &self.asks
        {
            let reached = ask.in_save(save)?;
            all.done = all.done.saturating_add(reached.done);
            all.needed = all.needed.saturating_add(reached.needed);
            all.unknown = all.unknown.saturating_add(reached.unknown);
            all.left.extend(reached.left);
        }
        let what = match &self.what
        {
            Some(what) => what.clone(),
            None => self.category_name(save)?,
        };
        let mut left = all.left;
        for item in left.iter_mut().filter(|item| return item.steps.is_none())
        {
            item.steps = save.steps.get(&item.key).cloned();
        }
        let standing = AchievementStanding {
            id: self.id.clone(),
            done: all.done,
            needed: all.needed,
            unknown: all.unknown,
            what,
            left,
            also: self.also.clone(),
        };
        return Some(standing.counted_by_its_only_item());
    }

    /// The name of the one category that the achievement is about, as it is
    /// written in the middle of a sentence.
    fn category_name(&self, save: &CheckedSave<'_>) -> Option<String>
    {
        let (category, _) = save.lists.iter().find(|(category, _)| {
            return self.asks.iter().any(|ask| return ask.names_item_of(category));
        })?;
        let mut letters = category.name.chars();
        let first = letters.next()?;
        let rest = letters.as_str();
        let is_abbreviation = rest.chars().next().is_some_and(char::is_uppercase);
        return Some(if is_abbreviation { category.name.clone() } else { format!("{}{rest}", first.to_lowercase()) });
    }
}

impl Ask
{
    fn names_item_of(&self, category: &ProgressCategory) -> bool
    {
        let Self::Items { patterns, .. } = self else
        {
            return false;
        };
        return category.items.iter().any(|item| return patterns.name(&item_key(&category.id, &item.id)));
    }

    /// How far the save is with it, or nothing when the save has no such item or
    /// value at all.
    fn in_save(&self, save: &CheckedSave<'_>) -> Option<Reached>
    {
        return match self
        {
            Self::Items { patterns, needed } => items_in_save(patterns, *needed, &save.lists),
            Self::Each { patterns, bound } => values_in_save(patterns, *bound, save.fields),
            Self::Sum { patterns, needed } => sum_in_save(patterns, *needed, save.fields),
            Self::GamePercent { needed } => save.game_percent.map(|percent| {
                return Reached { done: percent.min(*needed), needed: *needed, unknown: 0, left: Vec::new() };
            }),
        };
    }
}

fn items_in_save(
    patterns: &Patterns,
    enough: Option<u64>,
    lists: &[(&ProgressCategory, &CategoryProgress)],
) -> Option<Reached>
{
    let mut reached = Reached::default();
    let mut is_named = false;
    for (category, shown) in lists
    {
        let named: Vec<bool> = category
            .items
            .iter()
            .map(|item| return patterns.name(&item_key(&category.id, &item.id)))
            .collect();
        if !named.contains(&true)
        {
            continue;
        }
        is_named = true;
        add_category(&mut reached, category, shown, &named);
    }
    if !is_named
    {
        return None;
    }
    if let Some(enough) = enough
    {
        reached.needed = enough;
        reached.done = reached.done.min(enough);
        reached.unknown = reached.unknown.min(enough.saturating_sub(reached.done));
    }
    if reached.done >= reached.needed
    {
        reached.left.clear();
    }
    return Some(reached);
}

/// Count the named items of one category.
fn add_category(reached: &mut Reached, category: &ProgressCategory, shown: &CategoryProgress, named: &[bool])
{
    // A save that keeps a mere count does not say which items are done, but of
    // all of them it says how many.
    if !named.contains(&false)
    {
        reached.done = reached.done.saturating_add(as_count(shown.done));
        reached.unknown = reached.unknown.saturating_add(as_count(shown.unknown));
        reached.needed = reached.needed.saturating_add(as_count(shown.total));
        reached.left.extend(shown.missing_items.iter().map(|item| {
            return LeftForAchievement { key: item_key(&category.id, &item.id), name: item.name.clone(), steps: None };
        }));
        return;
    }
    let is_mere_count = shown.count.is_some() && shown.missing_items.is_empty() && shown.missing > 0;
    for (index, item) in category.items.iter().enumerate()
    {
        let is_left_out = shown.left_out_items.iter().any(|left_out| return left_out.id == item.id);
        if named.get(index) != Some(&true) || is_left_out
        {
            continue;
        }
        reached.needed = reached.needed.saturating_add(1);
        match shown.item_states.get(index).copied().flatten().filter(|_| return !is_mere_count)
        {
            Some(true) => reached.done = reached.done.saturating_add(1),
            Some(false) =>
            {
                let key = item_key(&category.id, &item.id);
                reached.left.push(LeftForAchievement { key, name: item.name.clone(), steps: None });
            }
            None => reached.unknown = reached.unknown.saturating_add(1),
        }
    }
}

fn values_in_save(patterns: &Patterns, bound: Bound, fields: &[AnnotatedField]) -> Option<Reached>
{
    let mut reached = Reached::default();
    for field in fields.iter().filter(|field| return patterns.name(&field.path))
    {
        reached.needed = reached.needed.saturating_add(1);
        match field.value.as_f64()
        {
            Some(value) if bound.holds(value) => reached.done = reached.done.saturating_add(1),
            Some(value) =>
            {
                let name = name_of_value(patterns, field);
                let (name, steps) = match bound
                {
                    Bound::AtLeast(least) => (name, steps_of_value(value, least)),
                    Bound::AtMost(most) =>
                    {
                        (format!("{name} ({}, and it may be {} at most)", whole(value.ceil()), whole(most)), None)
                    }
                };
                reached.left.push(LeftForAchievement { key: field.path.clone(), name, steps });
            }
            None => reached.unknown = reached.unknown.saturating_add(1),
        }
    }
    return Some(reached).filter(|reached| return reached.needed > 0);
}

/// How far a value is that has to be so high. Its name says what it is.
fn steps_of_value(value: f64, at_least: f64) -> Option<ItemSteps>
{
    let [done, count] = [value, at_least].map(|figure| return usize::try_from(whole(figure)).ok());
    return Some(ItemSteps { called: String::new(), done: done?, count: count?, next: None });
}

fn sum_in_save(patterns: &Patterns, needed: u64, fields: &[AnnotatedField]) -> Option<Reached>
{
    let mut values = fields.iter().filter(|field| return patterns.name(&field.path)).peekable();
    values.peek()?;
    // A value below zero is a debt, or how the save says that it has none.
    let sum: f64 = values.filter_map(|field| return field.value.as_f64()).map(|value| return value.max(0.0)).sum();
    return Some(Reached { done: whole(sum).min(needed), needed, unknown: 0, left: Vec::new() });
}

/// A figure without what stands behind the point.
pub(super) fn whole(figure: f64) -> u64
{
    // cast: allow a whole number that is not negative and that the type holds exactly
    return figure.max(0.0).floor().min(LARGEST_COUNT) as u64;
}

/// The game's own figure, which some saves keep inside a text.
fn percent_of(figure: &serde_json::Value) -> Option<u64>
{
    return figure.as_f64().or_else(|| return figure.as_str()?.trim().parse().ok()).map(whole);
}

/// What the star of a pattern stands for in the path of a value, as words. Of a
/// path written out it is the part that sets it apart from the others, and of the
/// only one how the save's layout describes it.
fn name_of_value(patterns: &Patterns, field: &AnnotatedField) -> String
{
    let part = patterns.0.iter().find_map(|pattern| {
        let (start, end) = pattern.split_once('*')?;
        return field.path.strip_prefix(start)?.strip_suffix(end).map(str::to_string);
    });
    return match part.or_else(|| return patterns.0.iter().find_map(|other| return what_differs(&field.path, other)))
    {
        Some(part) =>
        {
            let words = part.replace('_', " ");
            let mut letters = words.chars();
            let first: String = letters.next().map(|first| return first.to_uppercase().collect()).unwrap_or_default();
            format!("{first}{}", letters.as_str())
        }
        None => field.description.split([',', '.']).next().filter(|words| return !words.is_empty()).unwrap_or(&field.path).to_string(),
    };
}

/// The parts of `path` that `other`, a path of the same form, has otherwise.
fn what_differs(path: &str, other: &str) -> Option<String>
{
    if path == other || path.split('.').count() != other.split('.').count()
    {
        return None;
    }
    let differs = path.split('.').zip(other.split('.')).filter(|(own, theirs)| return own != theirs);
    return Some(differs.map(|(own, _)| return own).collect::<Vec<_>>().join(" "));
}

fn as_count(count: usize) -> u64
{
    return u64::try_from(count).unwrap_or(u64::MAX);
}
