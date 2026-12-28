//! What a category adds to the game's own percentage. The games weigh their
//! content: in one a single race is worth nothing and the ninth two percent,
//! in another each of 42 missions is worth the same.

use crate::prelude::*;
use super::needed::Needed;
use super::report::{CategoryProgress, ProgressReport, percent_text};
use super::schema::{ProgressCategory, ProgressItem, ProgressLayout};
use super::story::StoryStanding;

/// The whole of the game's own percentage.
const ALL: f64 = 100.0;
/// What the points of a package may be off by, being written with decimals.
const ROUNDING: f64 = 0.001;
/// What the game's own figure may be off by: some games drop the decimals.
const FIGURE_ROUNDING: f64 = 1.0;
/// How many of the best steps are named on one line.
const NAMED_STEPS: usize = 3;

/// `adds_to_game_percent = { points = 5, together = … }` of a category.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AddsSchema
{
    /// Percent of the game's own figure, for all the game needs of the category.
    points: f64,
    /// Left out, each item adds its part. `true`: nothing is added before the
    /// last. A list: the items whose ids start alike are added at once.
    together: Option<TogetherSchema>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum TogetherSchema
{
    All(bool),
    ByPrefix(Vec<String>),
}

/// How the points of a category are given.
#[derive(Clone, Debug)]
pub(super) struct Adds
{
    points: f64,
    given: Given,
}

#[derive(Clone, Debug)]
enum Given
{
    WithEach,
    AtTheEnd,
    /// The items of each part, by their places in the category.
    InParts(Vec<Vec<usize>>),
}

impl Adds
{
    pub(super) fn resolve(schema: &AddsSchema, items: &[ProgressItem], needed: &Needed) -> Result<Self, String>
    {
        if !schema.points.is_finite() || schema.points <= 0.0 || schema.points > ALL
        {
            return Err(format!("adds {} to the game's percentage, which cannot be", schema.points));
        }
        if !needed.names_any()
        {
            return Err("adds to the game's percentage, so it needs `needed_for_game_percent`".to_string());
        }
        let given = match &schema.together
        {
            None | Some(TogetherSchema::All(false)) => Given::WithEach,
            Some(TogetherSchema::All(true)) => Given::AtTheEnd,
            Some(TogetherSchema::ByPrefix(prefixes)) => Given::InParts(parts_of(prefixes, items, needed)?),
        };
        return Ok(Self { points: schema.points, given });
    }
}

/// The needed items under each prefix. Every one of them belongs to one part.
fn parts_of(prefixes: &[String], items: &[ProgressItem], needed: &Needed) -> Result<Vec<Vec<usize>>, String>
{
    let mut parts = vec![Vec::new(); prefixes.len()];
    for (index, item) in items.iter().enumerate().filter(|(index, _)| return needed.names(*index))
    {
        let mut own = prefixes.iter().zip(&mut parts).filter(|(prefix, _)| return item.id.starts_with(prefix.as_str()));
        let (Some((_, part)), None) = (own.next(), own.next()) else
        {
            return Err(format!("does not say with one prefix which items `{}` is added together with", item.id));
        };
        part.push(index);
    }
    if let Some((prefix, _)) = prefixes.iter().zip(&parts).find(|(_, part)| return part.is_empty())
    {
        return Err(format!("adds the items `{prefix}…` together and has none"));
    }
    return Ok(parts);
}

/// Beside a name stands what an item adds together with this many others at the most.
const FEW_OTHERS: usize = 4;

/// What the next step in a category adds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct NextGain
{
    /// How many more items it takes.
    pub items: usize,
    pub percent: f64,
    /// Whether every item that is left adds this much.
    pub is_each: bool,
}

impl NextGain
{
    /// What one of these items is worth: `0.53% of the game's 100%`, or where it adds
    /// that only with others, `2% of the game's 100%, with 3 more`.
    pub fn of_one_in_words(&self) -> String
    {
        let whole = format!("{}% of the game's 100%", percent_text(self.percent));
        return match self.items.saturating_sub(1)
        {
            0 => whole,
            others => format!("{whole}, with {others} more"),
        };
    }

    /// The same beside a name: `+0.53%` or `+2% with 3 more`. Nothing where it takes
    /// so many others that the one item says little about it.
    pub fn of_one_in_brief(&self) -> Option<String>
    {
        let whole = format!("+{}%", percent_text(self.percent));
        return match self.items.saturating_sub(1)
        {
            0 => Some(whole),
            others if others <= FEW_OTHERS => Some(format!("{whole} with {others} more")),
            _ => None,
        };
    }
}

/// What the categories of a checklist, and the items that are left in them, are
/// worth in the game's own percentage. It holds only what is worth something.
#[derive(Clone, Debug, Default)]
pub struct Gains
{
    categories: BTreeMap<String, GameGain>,
    /// By category and item.
    items: BTreeMap<String, BTreeMap<String, NextGain>>,
}

impl Gains
{
    pub fn of_category(&self, category: &str) -> Option<&GameGain>
    {
        return self.categories.get(category);
    }

    /// Nothing for an item that is done or that the game does not need.
    pub fn of_item(&self, category: &str, item: &str) -> Option<&NextGain>
    {
        return self.items.get(category)?.get(item);
    }
}

/// What one category is worth in the game's own percentage.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct GameGain
{
    /// For all of it.
    pub percent: f64,
    /// What the save has of that.
    pub reached: f64,
    /// Nothing when all of it is reached.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<NextGain>,
}

impl GameGain
{
    fn with_each(percent: f64, done: usize, total: usize) -> Self
    {
        let each = percent / count(total.max(1));
        let next = (done < total).then_some(NextGain { items: 1, percent: each, is_each: true });
        return Self { percent, reached: each * count(done.min(total)), next };
    }

    fn at_the_end(percent: f64, done: usize, total: usize) -> Self
    {
        let left = total.saturating_sub(done);
        let next = (left > 0).then_some(NextGain { items: left, percent, is_each: false });
        return Self { percent, reached: if left == 0 { percent } else { 0.0 }, next };
    }

    fn in_parts(percent: f64, left_of_parts: &[usize]) -> Self
    {
        let each = percent / count(left_of_parts.len().max(1));
        let complete = left_of_parts.iter().filter(|left| return **left == 0).count();
        let nearest = left_of_parts.iter().copied().filter(|left| return *left > 0).min();
        return Self {
            percent,
            reached: each * count(complete),
            next: nearest.map(|items| return NextGain { items, percent: each, is_each: false }),
        };
    }

    /// What can still be reached.
    pub fn left(&self) -> f64
    {
        return (self.percent - self.reached).max(0.0);
    }

    /// What can still be reached, such as "13.37%"; nothing when all of it is.
    pub fn left_in_words(&self) -> Option<String>
    {
        return (self.left() > ROUNDING).then(|| return format!("{}%", percent_text(self.left())));
    }

    /// `13.9% of the game's 100%: 12.3% reached, each adds 0.53%`.
    pub fn in_words(&self) -> String
    {
        let whole = format!("{}% of the game's 100%", percent_text(self.percent));
        let reached = match (self.left() > ROUNDING, self.reached > ROUNDING)
        {
            (false, _) => return format!("{whole}, all of it reached"),
            (true, false) => "nothing reached yet".to_string(),
            (true, true) => format!("{}% reached", percent_text(self.reached)),
        };
        let steps: Vec<String> = std::iter::once(reached).chain(self.next_in_words()).collect();
        return format!("{whole}: {}", steps.join(", "));
    }

    /// The next step in words, such as "each adds 0.7%" or "3 more add 2%".
    pub fn next_in_words(&self) -> Option<String>
    {
        let next = self.next?;
        let percent = percent_text(next.percent);
        return Some(match (next.is_each, next.items)
        {
            (true, _) => format!("each adds {percent}%"),
            (false, 1) => format!("1 more adds {percent}%"),
            (false, items) => format!("{items} more add {percent}%"),
        });
    }
}

fn count(items: usize) -> f64
{
    return f64::from(u32::try_from(items).unwrap_or(u32::MAX));
}

impl ProgressCategory
{
    /// `awards` is how many points the game counts in all, for the categories
    /// whose items are such points.
    fn game_gain(&self, report: &CategoryProgress, awards: usize) -> Option<GameGain>
    {
        let part = self.needed_part(report)?;
        if self.counts_toward_game_percent
        {
            return Some(GameGain::with_each(ALL * count(part.total) / count(awards.max(1)), part.done, part.total));
        }
        let adds = self.adds.as_ref()?;
        return Some(match &adds.given
        {
            Given::WithEach => GameGain::with_each(adds.points, part.done, part.total),
            Given::AtTheEnd => GameGain::at_the_end(adds.points, part.done, part.total),
            Given::InParts(parts) =>
            {
                let left: Vec<usize> = parts.iter().map(|part| return left_of(part, report).count()).collect();
                GameGain::in_parts(adds.points, &left)
            }
        });
    }

    /// The step that each item which is left is part of, by its id. What is added
    /// in parts goes by the part of the item, which need not be the nearest one.
    fn gains_of_items(&self, gain: &GameGain, report: &CategoryProgress) -> BTreeMap<String, NextGain>
    {
        let Some(next) = gain.next else
        {
            return BTreeMap::new();
        };
        let steps: Vec<(usize, NextGain)> = match &self.adds
        {
            Some(Adds { given: Given::InParts(parts), .. }) => parts
                .iter()
                .flat_map(|part| {
                    let items = left_of(part, report).count();
                    return left_of(part, report).map(move |index| return (index, NextGain { items, ..next }));
                })
                .collect(),
            _ =>
            {
                let needed: Vec<usize> = (0..self.items.len()).filter(|index| return self.needed.names(*index)).collect();
                left_of(&needed, report).map(|index| return (index, next)).collect()
            }
        };
        let named = steps.into_iter().filter_map(|(index, step)| return Some((self.items.get(index)?.id.clone(), step)));
        return named.filter(|(id, _)| return self.is_listed(report, id)).collect();
    }

    /// The same with the next step the story allows now; nothing when it allows
    /// none. What is added in parts goes on with the part that has the fewest
    /// items left, of those of which nothing is shut.
    fn gain_open_now(&self, gain: GameGain, report: &CategoryProgress, story: Option<&StoryStanding>) -> Option<GameGain>
    {
        let next = gain.next?;
        let is_open = |index: &usize| {
            let standing = self.items.get(*index).and_then(|item| return story?.of(&self.id, &item.id));
            return standing.is_none_or(|standing| return !standing.availability.is_shut());
        };
        if let Some(Adds { given: Given::InParts(parts), .. }) = &self.adds
        {
            let open = parts.iter().filter(|part| return left_of(part, report).all(|index| return is_open(&index)));
            let items = open.map(|part| return left_of(part, report).count()).filter(|left| return *left > 0).min()?;
            return Some(GameGain { next: Some(NextGain { items, ..next }), ..gain });
        }
        let needed: Vec<usize> = (0..self.items.len()).filter(|index| return self.needed.names(*index)).collect();
        let is_listed = |index: &usize| return self.items.get(*index).is_some_and(|item| return self.is_listed(report, &item.id));
        let open = left_of(&needed, report).filter(is_listed).filter(is_open).count();
        return (open >= next.items).then_some(gain);
    }
}

/// Which of these items, named by their places in the category, the save does
/// not say are done.
fn left_of(items: &[usize], report: &CategoryProgress) -> impl Iterator<Item = usize>
{
    let is_left = move |index: &usize| return report.item_states.get(*index).copied().flatten() != Some(true);
    return items.iter().copied().filter(is_left);
}

impl ProgressLayout
{
    /// What each category is worth in the game's own percentage, in the order
    /// of the categories; nothing for one that adds nothing to it.
    pub fn game_gains(&self, report: &ProgressReport) -> Vec<Option<GameGain>>
    {
        let both = || return self.categories.iter().zip(&report.categories);
        let awards = both().filter(|(category, _)| return category.counts_toward_game_percent).map(|(_, report)| return report.total).sum();
        return both().map(|(category, report)| return category.game_gain(report, awards)).collect();
    }

    /// The same by name, with what each item that is left is part of.
    pub fn gains(&self, report: &ProgressReport) -> Gains
    {
        let mut gains = Gains::default();
        let parts = self.categories.iter().zip(&report.categories).zip(self.game_gains(report));
        for ((category, report), gain) in parts
        {
            let Some(gain) = gain else
            {
                continue;
            };
            gains.items.insert(category.id.clone(), category.gains_of_items(&gain, report));
            gains.categories.insert(category.id.clone(), gain);
        }
        return gains;
    }

    /// The gains of the categories, where they make up the whole 100%.
    pub fn whole_of_gains(&self, report: &ProgressReport) -> Option<Vec<Option<GameGain>>>
    {
        let gains = self.game_gains(report);
        let whole: f64 = gains.iter().flatten().map(|gain| return gain.percent).sum();
        return ((whole - ALL).abs() < ROUNDING).then_some(gains);
    }

    /// Whether the game gives some of its items more than others, which makes
    /// its own figure another one than the share of the items done.
    pub fn weighs_items(&self) -> bool
    {
        return self.categories.iter().any(|category| return category.adds.is_some());
    }

    /// The game's own percentage as the checklist adds up to, when it is clearly
    /// another one than the save holds. A game writes its figure when it saves,
    /// so that of an edited save can be an old one.
    pub fn other_game_percent(&self, report: &ProgressReport) -> Option<f64>
    {
        let stored = report.game_percent.as_ref()?.as_f64()?;
        let reached: f64 = self.whole_of_gains(report)?.iter().flatten().map(|gain| return gain.reached).sum();
        return ((reached - stored).abs() > FIGURE_ROUNDING).then_some(reached);
    }

    /// The steps of [`Self::best_gains`] on one line, such as "Minigames, each
    /// adds 1.25%; Story missions, each adds 0.7%".
    pub fn best_gains_in_words(&self, report: &ProgressReport) -> Option<String>
    {
        let steps: Vec<String> = self
            .best_gains(report, NAMED_STEPS)
            .into_iter()
            .filter_map(|(category, gain)| return Some(format!("{}, {}", category.name, gain.next_in_words()?)))
            .collect();
        return (!steps.is_empty()).then(|| return steps.join("; "));
    }

    /// The steps that add the most for each item they take, best first: at most
    /// `limit`, and only those the story allows now. Nothing where every item
    /// is worth the same.
    pub fn best_gains<'r>(&self, report: &'r ProgressReport, limit: usize) -> Vec<(&'r CategoryProgress, GameGain)>
    {
        if !self.weighs_items()
        {
            return Vec::new();
        }
        let mut best: Vec<(&CategoryProgress, GameGain, f64)> = self
            .categories
            .iter()
            .zip(&report.categories)
            .zip(self.game_gains(report))
            .filter_map(|((category, saved), gain)| {
                let gain = category.gain_open_now(gain?, saved, report.story.as_ref())?;
                let next = gain.next?;
                return Some((saved, gain, next.percent / count(next.items.max(1))));
            })
            .collect();
        best.sort_by(|(_, _, one), (_, _, other)| return other.total_cmp(one));
        return best.into_iter().take(limit).map(|(category, gain, _)| return (category, gain)).collect();
    }
}

/// The points of all categories one save can use come to 100 at the most.
pub(super) fn check_points(categories: &[ProgressCategory]) -> Result<(), String>
{
    for one in categories.iter().filter(|category| return category.adds.is_some())
    {
        let same_save = |category: &&ProgressCategory| return category.when.is_none() || category.when == one.when;
        let points: f64 = categories
            .iter()
            .filter(same_save)
            .filter_map(|category| return category.adds.as_ref())
            .map(|adds| return adds.points)
            .sum();
        if points > ALL + ROUNDING
        {
            return Err(format!("the categories of one save add {points} to the game's percentage"));
        }
        if categories.iter().filter(same_save).any(|category| return category.counts_toward_game_percent)
        {
            return Err(format!(
                "category `{}` adds points of its own to a percentage that counts items",
                one.id
            ));
        }
    }
    return Ok(());
}
