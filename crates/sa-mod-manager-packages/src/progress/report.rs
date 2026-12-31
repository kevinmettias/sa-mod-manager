//! Evaluating a progress layout against an annotated save and producing the
//! per-category and overall checklist report.

use crate::save_layout::annotated::{AnnotatedLayout, UsedPackage};
use crate::prelude::*;
use super::campaign::Campaign;
use super::companions::Companions;
use super::marks::ManualMarks;
use super::prices::Prices;
use super::save_fields::{ElementIndexKey, SaveFields};
use super::save_states::{Recorded, SaveStates, save_states, withhold_unconfirmed_awards};
use super::schema::{GamePercentExtract, PlayTimeUnit, ProgressCategory, ProgressItem, ProgressLayout};
use super::state::{ItemState, StateSpec};
use super::steps::ItemSteps;
use super::skills::SkillStanding;
use super::story::{Story, StoryStanding};

/// One category's checklist result.
#[derive(Clone, Debug, Serialize)]
pub struct CategoryProgress
{
    pub id: String,
    pub name: String,
    pub done: usize,
    pub missing: usize,
    pub unknown: usize,
    pub total: usize,
    pub percent: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unknown_reason: Option<String>,
    /// What the save holds that does not count yet, and why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_counted: Option<String>,
    pub missing_items: Vec<ProgressItem>,
    pub unknown_items: Vec<ProgressItem>,
    /// The optional items the save has no record of. No figure counts them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left_out_items: Vec<ProgressItem>,
    /// The items, by id, that the save has no word on and the user marked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marked_by_hand: Vec<String>,
    /// One state per declared item; an item left out has none.
    #[serde(skip)]
    pub item_states: Vec<Option<bool>>,
}

/// The whole checklist report for one save.
#[derive(Clone, Debug, Serialize)]
pub struct ProgressReport
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package: Option<UsedPackage>,
    /// Why all of this may be wrong, for a save that does not match itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_doubt: Option<&'static str>,
    /// Why what the game counts itself is not told: its own number is another one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count_doubt: Option<String>,
    pub game_percent: Option<serde_json::Value>,
    /// Which story the save belongs to, in a game that has several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub campaign: Option<Campaign>,
    /// What the game calls the save, when the package says where it stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_name: Option<String>,
    /// How long the game was played up to this save, when the package says
    /// where that stands.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub played_seconds: Option<u64>,
    pub true_percent_by_item: f64,
    pub true_percent_by_category: f64,
    pub categories: Vec<CategoryProgress>,
    /// How far the items are that are done in steps, by category and item.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub steps: BTreeMap<String, ItemSteps>,
    /// What can be done at this point of the story, when the package says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub story: Option<StoryStanding>,
    /// What can be trained, and how, when the package says.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<SkillStanding>,
}

/// Evaluate every category of `progress` against one annotated save alone. A
/// category that reads a file beside the save has only unknown items.
pub fn evaluate_progress(
    progress: &ProgressLayout,
    annotated: &AnnotatedLayout,
    marks: &ManualMarks,
) -> ProgressReport
{
    return evaluate_with_companions(progress, annotated, &Companions::default(), marks);
}

impl ProgressReport
{
    /// Whether what is said of an item is the user's own word: once the save has
    /// one, an older mark no longer counts.
    #[must_use]
    pub fn is_marked_by_hand(&self, category: &str, item: &str) -> bool
    {
        let report = self.categories.iter().find(|report| return report.id == category);
        return report.is_some_and(|report| return report.marked_by_hand.iter().any(|marked| return marked == item));
    }

    /// The game's own percentage as people read it: two decimals at most.
    pub fn game_percent_text(&self) -> Option<String>
    {
        let value = self.game_percent.as_ref()?;
        return Some(match value.as_f64()
        {
            Some(number) => percent_text(number),
            None => value.to_string(),
        });
    }

    /// How long the game was played up to the save: `7 h 41 min`.
    pub fn played_text(&self) -> Option<String>
    {
        const MINUTE: u64 = 60;
        let minutes = self.played_seconds?.checked_div(MINUTE)?;
        let (hours, minutes) = (minutes.checked_div(MINUTE)?, minutes.checked_rem(MINUTE)?);
        return Some(if hours == 0 { format!("{minutes} min") } else { format!("{hours} h {minutes} min") });
    }
}

/// A percentage as people read it: two decimals at most.
pub(super) fn percent_text(percent: f64) -> String
{
    return format!("{percent:.2}").trim_end_matches('0').trim_end_matches('.').to_string();
}

/// Evaluate every category of `progress` against one annotated save and the
/// files read from beside it.
pub(super) fn evaluate_with_companions(
    progress: &ProgressLayout,
    annotated: &AnnotatedLayout,
    companions: &Companions,
    marks: &ManualMarks,
) -> ProgressReport
{
    let fields = SaveFields::new(annotated, &searched_arrays(progress, None));
    let beside: BTreeMap<&str, SaveFields<'_>> = companions
        .read()
        .map(|(name, layout)| {
            return (name, SaveFields::new(layout, &searched_arrays(progress, Some(name))));
        })
        .collect();
    let mut evaluated: Vec<SaveStates> = progress
        .categories
        .iter()
        .map(|category| {
            let Some(name) = category.companion.as_deref() else
            {
                return save_states(category, &fields);
            };
            return match beside.get(name)
            {
                Some(fields) => save_states(category, fields),
                None => SaveStates::unknown(category, companions.reason_unread(name)),
            };
        })
        .collect();
    let count_doubt = withhold_unconfirmed_awards(progress, &fields, &mut evaluated);
    let categories: Vec<CategoryProgress> = progress
        .categories
        .iter()
        .zip(evaluated)
        .map(|(category, states)| return category_progress(category, states, marks))
        .collect();
    let mut done_total = 0usize;
    let mut item_total = 0usize;
    let mut category_fraction_sum = 0.0f64;
    let mut category_weight_sum = 0.0f64;
    for category in &categories
    {
        done_total = done_total.saturating_add(category.done);
        item_total = item_total.saturating_add(category.total);
        let weight = progress
            .categories
            .iter()
            .find(|definition| definition.id == category.id)
            .map_or(1.0, |definition| definition.weight);
        let fraction = done_ratio(category.done, category.total);
        category_fraction_sum += fraction * weight;
        category_weight_sum += weight;
    }
    let true_percent_by_item = progress_percent(done_total, item_total);
    let true_percent_by_category = if category_weight_sum.total_cmp(&0.0) == std::cmp::Ordering::Equal
    {
        0.0
    }
    else
    {
        (category_fraction_sum / category_weight_sum) * 100.0
    };
    let game_percent = game_percent(progress, &fields);
    let steps = progress.steps_in(|category| {
        return match category.companion.as_deref()
        {
            Some(name) => beside.get(name),
            None => Some(&fields),
        };
    });
    let mut story = progress
        .story
        .as_ref()
        .map(|story| return StoryStanding::new(story, progress, &categories, &story.event_states(&fields), &steps));
    let skills = progress.skill_standings(&fields, &categories, story.as_ref());
    if let Some(story) = &mut story
    {
        story.tell_the_time(progress.story.as_ref().and_then(|story| return story.time_in(&fields)));
        story.ask_for_training(&skills);
        story.ask_for_money(progress.prices.as_ref().map(|prices| return prices.in_save(&fields)).unwrap_or_default());
    }
    return ProgressReport {
        package: annotated.package.clone(),
        save_doubt: annotated.doubt(),
        count_doubt,
        game_percent,
        campaign: progress.campaign_of(annotated),
        save_name: save_name(progress, &fields),
        played_seconds: played_seconds(progress, &fields),
        true_percent_by_item,
        true_percent_by_category,
        categories,
        steps,
        story,
        skills,
    };
}

/// The array elements that the categories reading one file look up by value.
fn searched_arrays<'a>(
    progress: &'a ProgressLayout,
    companion: Option<&str>,
) -> BTreeSet<ElementIndexKey<'a>>
{
    // The events of the story and what a price asks for are read from the save itself.
    let events = progress.story.iter().filter(|_| return companion.is_none()).flat_map(Story::states);
    let prices = progress.prices.iter().filter(|_| return companion.is_none()).flat_map(Prices::states);
    return progress
        .categories
        .iter()
        .filter(|category| return category.companion.as_deref() == companion)
        .filter_map(|category| match &category.state
        {
            StateSpec::PerItem { states, .. } => Some(states),
            StateSpec::Count { .. } | StateSpec::ByHand => None,
        })
        .flatten()
        .chain(events)
        .chain(prices)
        .flat_map(ItemState::searched_arrays)
        .collect();
}

/// The game's own percentage: the field as stored, the figure inside its text,
/// or its share of the total field (never above 100).
fn game_percent(
    progress: &ProgressLayout,
    fields: &SaveFields<'_>,
) -> Option<serde_json::Value>
{
    let value = fields.value(progress.game_percent_field.as_deref()?)?;
    if let Some(total_field) = &progress.game_percent_total_field
    {
        let points = value.as_f64()?;
        let total = fields.value(total_field)?.as_f64()?;
        if total.total_cmp(&0.0) != std::cmp::Ordering::Greater
        {
            return None;
        }
        let percent = (points / total * 100.0).min(100.0);
        return Some(serde_json::Value::from((percent * 100.0).round() / 100.0));
    }
    return match progress.game_percent_extract
    {
        None => Some(value.clone()),
        Some(GamePercentExtract::Percent) => extract_percent(value).map(serde_json::Value::from),
    };
}

/// The name the game shows for the save.
fn save_name(progress: &ProgressLayout, fields: &SaveFields<'_>) -> Option<String>
{
    let schema = progress.save_name.as_ref()?;
    let text = fields.value(&schema.field)?.as_str()?;
    let end = schema.before.as_deref().and_then(|before| return text.rfind(before)).unwrap_or(text.len());
    let name = text.get(..end)?.trim();
    return (!name.is_empty()).then(|| return name.to_string());
}

fn played_seconds(progress: &ProgressLayout, fields: &SaveFields<'_>) -> Option<u64>
{
    const MILLISECONDS: u64 = 1_000;
    let schema = progress.play_time.as_ref()?;
    let value = fields.value(&schema.field)?.as_u64()?;
    return match schema.unit
    {
        PlayTimeUnit::Seconds => Some(value),
        PlayTimeUnit::Milliseconds => value.checked_div(MILLISECONDS),
    };
}

fn category_progress(
    category: &ProgressCategory,
    evaluated: SaveStates,
    marks: &ManualMarks,
) -> CategoryProgress
{
    let total = evaluated.listed();
    let mut left_out_items = Vec::new();
    let mut listed_items = Vec::with_capacity(total);
    for (index, item) in category.items.iter().enumerate()
    {
        if evaluated.left_out.contains(&index)
        {
            left_out_items.push(item.clone());
        }
        else
        {
            listed_items.push((index, item));
        }
    }
    if evaluated.recorded != Recorded::ByItem
    {
        let done = evaluated.count.unwrap_or(0);
        let left = total.saturating_sub(done);
        let is_sure = evaluated.recorded == Recorded::AsCount && evaluated.count.is_some();
        let (missing, unknown) = if is_sure { (left, 0) } else { (0, left) };
        return CategoryProgress {
            id: category.id.clone(),
            name: category.name.clone(),
            done,
            missing,
            unknown,
            total,
            percent: progress_percent(done, total),
            count: evaluated.count,
            unknown_reason: evaluated.unknown_reason,
            not_counted: evaluated.not_counted,
            missing_items: Vec::new(),
            unknown_items: listed_items.into_iter().map(|(_, item)| return item.clone()).collect(),
            left_out_items,
            marked_by_hand: Vec::new(),
            item_states: evaluated.states,
        };
    }
    let mut done = 0usize;
    let mut missing_items = Vec::new();
    let mut unknown_items = Vec::new();
    let mut marked_by_hand = Vec::new();
    let mut item_states = evaluated.states;
    for (index, item) in listed_items
    {
        let Some(state) = item_states.get_mut(index) else
        {
            continue;
        };
        if state.is_none() && let Some(marked) = marks.get(&category.id, &item.id)
        {
            *state = Some(marked);
            marked_by_hand.push(item.id.clone());
        }
        match *state
        {
            Some(true) => done = done.saturating_add(1),
            Some(false) => missing_items.push(item.clone()),
            None => unknown_items.push(item.clone()),
        }
    }
    return CategoryProgress {
        id: category.id.clone(),
        name: category.name.clone(),
        done,
        missing: missing_items.len(),
        unknown: unknown_items.len(),
        total,
        percent: progress_percent(done, total),
        count: evaluated.count,
        unknown_reason: evaluated.unknown_reason,
        not_counted: evaluated.not_counted,
        missing_items,
        unknown_items,
        left_out_items,
        marked_by_hand,
        item_states,
    };
}

fn extract_percent(value: &serde_json::Value) -> Option<f64>
{
    let text = value.as_str()?;
    for (index, character) in text.char_indices()
    {
        if character != '%'
        {
            continue;
        }
        let prefix = text.get(..index)?;
        let mut start = prefix.len();
        for (offset, digit) in prefix.char_indices().rev()
        {
            let is_number = digit.is_ascii_digit() || digit == '.' || digit == '-';
            if !is_number
            {
                break;
            }
            start = offset;
        }
        let number = prefix.get(start..)?;
        if let Ok(parsed) = number.parse::<f64>()
        {
            if parsed.is_finite()
            {
                return Some(parsed);
            }
        }
    }
    return None;
}

fn done_ratio(done: usize, total: usize) -> f64
{
    if total == 0
    {
        return 0.0;
    }
    let numerator = f64::from(u32::try_from(done).unwrap_or(u32::MAX));
    let denominator = f64::from(u32::try_from(total).unwrap_or(u32::MAX));
    if denominator.total_cmp(&0.0) == std::cmp::Ordering::Equal
    {
        return 0.0;
    }
    return numerator / denominator;
}

pub(super) fn progress_percent(done: usize, total: usize) -> f64
{
    return done_ratio(done, total) * 100.0;
}
