//! The `progress.toml` schema (G8): categories, item definitions and the
//! game's own percentage, strictly parsed with no game knowledge.

use crate::adapter_codecs::CodecSet;
use crate::prelude::*;
use super::amounts::{AmountSchema, AmountSpec};
use super::applies::{AppliesWhen, Wording};
use super::campaign::{CampaignSchema, Campaigns};
use super::counts_while::CountsWhile;
use super::early::{Early, EarlySchema};
use super::field_rules::{FieldRule, FieldRuleSchema};
use super::mark_schema::{MarkRule, MarkSchema};
use super::game_gain::{Adds, AddsSchema, check_points};
use super::needed::{Needed, NeededSchema};
use super::state::StateSpec;
use super::state_schema::{StateSchema, resolve_states};
use super::steps::{StepsSchema, StepsSpec};
use super::achievements::AchievementTies;
use super::prices::Prices;
use super::skills::Skills;
use super::story::Story;

/// Optional numeric category weight.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Weight(pub(crate) f64);

impl<'de> Deserialize<'de> for Weight
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = toml::Value::deserialize(deserializer)?;
        if let Some(integer) = value.as_integer()
        {
            let parsed = integer.to_string().parse::<f64>().map_err(serde::de::Error::custom)?;
            return Ok(Weight(parsed));
        }
        if let Some(float) = value.as_float()
        {
            return Ok(Weight(float));
        }
        return Err(serde::de::Error::custom("weight must be a number"));
    }
}

/// One checklist item, with its stable id and display name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProgressItem
{
    pub id: String,
    pub name: String,
}

/// One validated progress category.
#[derive(Clone, Debug)]
pub struct ProgressCategory
{
    pub id: String,
    pub name: String,
    pub items: Vec<ProgressItem>,
    pub state: StateSpec,
    pub weight: f64,
    /// Each done item is one unit of the game's own progress field, so the
    /// done items of all such categories must add up to it.
    pub counts_toward_game_percent: bool,
    /// What the game's own 100% needs of the items.
    pub(super) needed: Needed,
    /// What the category adds to the game's own percentage, and when.
    pub(super) adds: Option<Adds>,
    /// The file beside the save that holds the states, when it is not the save.
    pub companion: Option<String>,
    /// The items, by index, that a game may not have. They are left out of the
    /// checklist of a save that has no record of them.
    pub optional: BTreeSet<usize>,
    /// The items, by index, that are done in steps.
    pub(super) steps: BTreeMap<usize, StepsSpec>,
    /// The items, by index, that the game counts up to.
    pub(super) amounts: BTreeMap<usize, AmountSpec>,
    /// The saves the category is for, when several games share the format.
    pub when: Option<AppliesWhen>,
    /// When its items count, where a save can hold them before that.
    pub(super) counts_while: Option<CountsWhile>,
    /// How its items are marked in the save.
    pub(super) mark: MarkRule,
    /// The items, by index, that are marked in a way of their own.
    pub(super) item_marks: BTreeMap<usize, MarkRule>,
    /// What happens when its items are done before the story offers them.
    pub(super) early: Early,
    /// The items, by index, of which something else is said.
    pub(super) item_early: BTreeMap<usize, Early>,
}

impl ProgressCategory
{
    pub(super) fn mark_rule(&self, index: usize) -> &MarkRule
    {
        return self.item_marks.get(&index).unwrap_or(&self.mark);
    }

    pub(super) fn early_of(&self, index: usize) -> Early
    {
        return self.item_early.get(&index).unwrap_or(&self.early).clone();
    }

    pub(super) fn mark_rules(&self) -> impl Iterator<Item = &MarkRule>
    {
        return std::iter::once(&self.mark).chain(self.item_marks.values());
    }
}

/// The validated progress data for one package.
#[derive(Clone, Debug)]
pub struct ProgressLayout
{
    pub game_percent_field: Option<String>,
    pub game_percent_total_field: Option<String>,
    pub game_percent_extract: Option<GamePercentExtract>,
    pub categories: Vec<ProgressCategory>,
    /// The stories of a game that has several.
    pub(super) campaigns: Campaigns,
    /// Where the save has the name its game shows for it.
    pub(super) save_name: Option<SaveNameSchema>,
    /// Where the save has how long it was played.
    pub(super) play_time: Option<PlayTimeSchema>,
    /// What an item marked done does not bring with it, for the user to read.
    pub mark_note: Option<String>,
    /// What the fields of a save have to be to each other.
    pub(super) field_rules: Vec<FieldRule>,
    /// Other names of the items, for some of the saves.
    pub(super) wordings: Vec<Wording>,
    /// Every declared completion figure. The three fields above hold the first
    /// one until [`ProgressLayout::for_save`] picks the save's own.
    pub(super) game_percents: Vec<GamePercent>,
    /// When the items can be done, in a package that has a `story.toml`.
    pub(super) story: Option<Story>,
    /// How to train the skills, in a package that has a `skills.toml`.
    pub(super) skills: Option<Skills>,
    /// What the items cost, in a package that has a `prices.toml`.
    pub(super) prices: Option<Prices>,
    /// What the achievements of the store ask for, in a package that has an
    /// `achievements.toml`.
    pub achievements: Option<AchievementTies>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamePercentExtract
{
    Percent,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProgressFile
{
    /// One table, or an array of tables whose `when` tells them apart.
    game_percent: Option<toml::Value>,
    #[serde(default, rename = "campaign")]
    campaigns: Vec<CampaignSchema>,
    save_name: Option<SaveNameSchema>,
    play_time: Option<PlayTimeSchema>,
    mark_note: Option<String>,
    #[serde(default, rename = "category")]
    categories: Vec<CategorySchema>,
    #[serde(default, rename = "field_rule")]
    field_rules: Vec<FieldRuleSchema>,
    #[serde(default, rename = "wording")]
    wordings: Vec<Wording>,
}

/// `[save_name]`: the text by which the player knows a save in a list.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SaveNameSchema
{
    pub(super) field: String,
    /// The name ends before the last place of this text, where the field goes
    /// on with something else.
    pub(super) before: Option<String>,
}

/// `[play_time]`: how long the game was played up to a save.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlayTimeSchema
{
    pub(super) field: String,
    pub(super) unit: PlayTimeUnit,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) enum PlayTimeUnit
{
    #[serde(rename = "s")]
    Seconds,
    #[serde(rename = "ms")]
    Milliseconds,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GamePercentSchema
{
    field: String,
    /// The figure that means 100%, when `field` holds points and not a percentage.
    total_field: Option<String>,
    #[serde(default)]
    extract: Option<String>,
    pub(super) when: Option<AppliesWhen>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CategorySchema
{
    id: String,
    name: String,
    items: Option<ItemsSchema>,
    #[serde(default, rename = "item")]
    listed_items: Vec<ItemSchema>,
    state: Option<StateSchema>,
    weight: Option<Weight>,
    #[serde(default)]
    counts_toward_game_percent: bool,
    needed_for_game_percent: Option<NeededSchema>,
    adds_to_game_percent: Option<AddsSchema>,
    companion: Option<String>,
    when: Option<AppliesWhen>,
    counts_while: Option<CountsWhile>,
    mark: Option<MarkSchema>,
    early: Option<EarlySchema>,
    /// What the `steps` of its items have in common.
    steps: Option<StepsSchema>,
    /// The same rule for each item that has none of its own.
    amount: Option<AmountSchema>,
}

/// One item listed by hand, with its own state when the category's state does
/// not place it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemSchema
{
    id: String,
    name: String,
    state: Option<StateSchema>,
    #[serde(default)]
    optional: bool,
    /// Whether the game's own 100% needs it, when that is not as the category says.
    needed_for_game_percent: Option<bool>,
    mark: Option<MarkSchema>,
    early: Option<EarlySchema>,
    steps: Option<StepsSchema>,
    amount: Option<AmountSchema>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ItemsSchema
{
    pub(super) count: Option<usize>,
    pub(super) id_format: Option<String>,
    pub(super) name_format: Option<String>,
    pub(super) from: Option<String>,
    pub(super) codec: Option<String>,
    pub(super) file: Option<String>,
    pub(super) prefix: Option<String>,
}

#[cfg(any(test, feature = "test-support"))]
pub fn parse_progress(text: &str) -> Result<ProgressLayout, AppError>
{
    return parse_progress_with_codecs(text, None, None);
}

pub fn parse_progress_with_codecs(
    text: &str,
    codecs: Option<&CodecSet>,
    install_root: Option<&Path>,
) -> Result<ProgressLayout, AppError>
{
    let parsed: ProgressFile = toml::from_str(text)
        .map_err(|err| AppError::Usage(format!("invalid progress.toml: {err}")))?;
    if parsed.categories.is_empty() && parsed.game_percent.is_none()
    {
        return Err(AppError::Usage(
            "progress.toml declares no [[category]] entries".to_string(),
        ));
    }
    let game_percents = match parsed.game_percent
    {
        Some(declared) => validate_game_percents(declared)?,
        None => Vec::new(),
    };
    let mut seen_ids = BTreeSet::new();
    let mut categories = Vec::with_capacity(parsed.categories.len());
    for schema in parsed.categories
    {
        let category = validate_category(&schema, &mut seen_ids, codecs, install_root)?;
        if category.counts_toward_game_percent && game_percents.is_empty()
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{}` counts toward a `game_percent` that is not declared",
                category.id
            )));
        }
        if category.needed.names_any() && game_percents.is_empty()
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{}` is needed for a `game_percent` that is not declared",
                category.id
            )));
        }
        categories.push(category);
    }
    check_points(&categories).map_err(|reason| return AppError::Usage(format!("progress.toml: {reason}")))?;
    let field_rules = parsed
        .field_rules
        .iter()
        .map(|rule| return rule.resolve(&categories).map_err(|reason| return AppError::Usage(format!("progress.toml: {reason}"))))
        .collect::<Result<Vec<FieldRule>, AppError>>()?;
    for wording in &parsed.wordings
    {
        wording.check(&categories).map_err(|reason| return AppError::Usage(format!("progress.toml: {reason}")))?;
    }
    let first = game_percents.first().cloned();
    let mut layout = ProgressLayout {
        game_percent_field: None,
        game_percent_total_field: None,
        game_percent_extract: None,
        categories,
        campaigns: Campaigns::parse(parsed.campaigns)?,
        save_name: parsed.save_name,
        play_time: parsed.play_time,
        mark_note: parsed.mark_note,
        field_rules,
        wordings: parsed.wordings,
        game_percents,
        story: None,
        skills: None,
        prices: None,
        achievements: None,
    };
    layout.use_game_percent(first);
    return Ok(layout);
}

/// One validated completion figure of the game's own.
#[derive(Clone, Debug)]
pub(super) struct GamePercent
{
    pub(super) field: String,
    pub(super) total_field: Option<String>,
    pub(super) extract: Option<GamePercentExtract>,
    pub(super) when: Option<AppliesWhen>,
}

fn validate_game_percents(declared: toml::Value) -> Result<Vec<GamePercent>, AppError>
{
    let entries = match declared
    {
        toml::Value::Array(entries) => entries,
        single => vec![single],
    };
    return entries
        .into_iter()
        .map(|entry| {
            let schema = GamePercentSchema::deserialize(entry)
                .map_err(|err| return AppError::Usage(format!("invalid progress.toml: game_percent: {err}")))?;
            return validate_game_percent(schema);
        })
        .collect();
}

fn validate_game_percent(schema: GamePercentSchema) -> Result<GamePercent, AppError>
{
    if schema.field.is_empty()
    {
        return Err(AppError::Usage(
            "progress.toml `game_percent.field` is empty".to_string(),
        ));
    }
    if schema.total_field.as_ref().is_some_and(String::is_empty)
    {
        return Err(AppError::Usage(
            "progress.toml `game_percent.total_field` is empty".to_string(),
        ));
    }
    let extract = match schema.extract.as_deref()
    {
        None => None,
        Some("percent") => Some(GamePercentExtract::Percent),
        Some(other) =>
        {
            return Err(AppError::Usage(format!(
                "progress.toml `game_percent.extract` has unsupported value `{other}`"
            )));
        }
    };
    if extract.is_some() && schema.total_field.is_some()
    {
        return Err(AppError::Usage(
            "progress.toml `game_percent` cannot set both `extract` and `total_field`".to_string(),
        ));
    }
    return Ok(GamePercent {
        field: schema.field,
        total_field: schema.total_field,
        extract,
        when: schema.when,
    });
}

fn validate_category(
    schema: &CategorySchema,
    seen_ids: &mut BTreeSet<String>,
    codecs: Option<&CodecSet>,
    install_root: Option<&Path>,
) -> Result<ProgressCategory, AppError>
{
    if schema.id.is_empty() || schema.name.is_empty()
    {
        return Err(AppError::Usage(
            "progress.toml category needs a non-empty id and name".to_string(),
        ));
    }
    if !seen_ids.insert(schema.id.clone())
    {
        return Err(AppError::Usage(format!(
            "progress.toml duplicate category id `{}`",
            schema.id
        )));
    }
    let items = match (&schema.items, schema.listed_items.is_empty())
    {
        (Some(items), true) =>
        {
            super::items::build_items(&schema.id, items, codecs, install_root)?
        }
        (None, false) => listed_items(schema)?,
        _ =>
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{}` needs either `items` or [[category.item]] entries",
                schema.id
            )));
        }
    };
    let item_states = if schema.listed_items.is_empty()
    {
        vec![None; items.len()]
    }
    else
    {
        schema.listed_items.iter().map(|item| item.state.clone()).collect()
    };
    let state = resolve_states(&schema.id, schema.state.as_ref(), &item_states)?;
    if matches!(state, StateSpec::ByHand)
    {
        if schema.companion.is_some()
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{}` takes a `by_hand` state or a `companion`, and not both",
                schema.id
            )));
        }
        if schema.counts_toward_game_percent || schema.needed_for_game_percent.is_some() || schema.adds_to_game_percent.is_some()
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{}` cannot count toward or need the game's own figure: the save does not record its items",
                schema.id
            )));
        }
    }
    let optional = optional_items(schema, &state)?;
    let (mark, item_marks) = mark_rules(schema, &state)?;
    if let Some(companion) = &schema.companion
        && !is_plain_file_name(companion)
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` needs a plain file name as `companion`, not `{companion}`",
            schema.id
        )));
    }
    let own_needs: Vec<Option<bool>> = if schema.listed_items.is_empty()
    {
        vec![None; items.len()]
    }
    else
    {
        schema.listed_items.iter().map(|item| return item.needed_for_game_percent).collect()
    };
    let needed = Needed::resolve(schema.needed_for_game_percent, schema.counts_toward_game_percent, &own_needs)
        .map_err(|reason| return AppError::Usage(format!("progress.toml category `{}` {reason}", schema.id)))?;
    let adds = schema
        .adds_to_game_percent
        .as_ref()
        .map(|adds| return Adds::resolve(adds, &items, &needed))
        .transpose()
        .map_err(|reason| return AppError::Usage(format!("progress.toml category `{}` {reason}", schema.id)))?;
    schema
        .counts_while
        .as_ref()
        .map_or(Ok(()), |rule| return rule.check(schema.counts_toward_game_percent))
        .map_err(|reason| return AppError::Usage(format!("progress.toml category `{}` {reason}", schema.id)))?;
    let (early, item_early) = early_rules(schema)
        .map_err(|reason| return AppError::Usage(format!("progress.toml category `{}` {reason}", schema.id)))?;
    let weight = schema.weight.map_or(1.0, |weight| weight.0);
    if weight.total_cmp(&0.0) == std::cmp::Ordering::Less
    {
        return Err(AppError::Usage(format!(
            "progress.toml category `{}` has a negative weight",
            schema.id
        )));
    }
    let amounts = item_amounts(schema, &state)
        .map_err(|reason| return AppError::Usage(format!("progress.toml category `{}` {reason}", schema.id)))?;
    return Ok(ProgressCategory {
        id: schema.id.clone(),
        name: schema.name.clone(),
        items,
        state,
        amounts,
        weight,
        counts_toward_game_percent: schema.counts_toward_game_percent,
        needed,
        adds,
        companion: schema.companion.clone(),
        when: schema.when.clone(),
        counts_while: schema.counts_while.clone(),
        optional,
        steps: item_steps(schema)?,
        mark,
        item_marks,
        early,
        item_early,
    });
}

/// What `early` says for the category, and for the items with their own.
fn early_rules(schema: &CategorySchema) -> Result<(Early, BTreeMap<usize, Early>), String>
{
    let resolve = |early: &Option<EarlySchema>| return early.as_ref().map(EarlySchema::resolve).transpose();
    let mut items = BTreeMap::new();
    for (index, item) in schema.listed_items.iter().enumerate()
    {
        if let Some(early) = resolve(&item.early)?
        {
            items.insert(index, early);
        }
    }
    return Ok((resolve(&schema.early)?.unwrap_or_default(), items));
}

/// The items that are done in steps.
fn item_steps(schema: &CategorySchema) -> Result<BTreeMap<usize, StepsSpec>, AppError>
{
    let mut found = BTreeMap::new();
    for (index, item) in schema.listed_items.iter().enumerate()
    {
        let Some(steps) = &item.steps else
        {
            continue;
        };
        let steps = steps.resolve(schema.steps.as_ref()).map_err(|reason| {
            return AppError::Usage(format!("progress.toml category `{}` item `{}`: {reason}", schema.id, item.id));
        })?;
        found.insert(index, steps);
    }
    if schema.steps.is_some() && found.is_empty()
    {
        return Err(AppError::Usage(format!("progress.toml category `{}` has `steps`, and none of its items has", schema.id)));
    }
    return Ok(found);
}

/// The items that the game counts up to.
fn item_amounts(schema: &CategorySchema, state: &StateSpec) -> Result<BTreeMap<usize, AmountSpec>, String>
{
    let states = match state
    {
        StateSpec::PerItem { states, .. } => states.as_slice(),
        StateSpec::Count { .. } | StateSpec::ByHand => &[],
    };
    if schema.amount.is_some() && schema.listed_items.is_empty()
    {
        return Err("has an `amount`, which needs items that are listed one by one".to_string());
    }
    let mut found = BTreeMap::new();
    for (index, item) in schema.listed_items.iter().enumerate()
    {
        let Some(amount) = item.amount.as_ref().or(schema.amount.as_ref()) else
        {
            continue;
        };
        if item.steps.is_some()
        {
            return Err(format!("item `{}` cannot have both `steps` and an `amount`", item.id));
        }
        found.insert(index, amount.resolve(states.get(index)).map_err(|reason| return format!("item `{}`: {reason}", item.id))?);
    }
    return Ok(found);
}

/// How the items are marked: the category's rule, and the items with their own.
fn mark_rules(
    schema: &CategorySchema,
    state: &StateSpec,
) -> Result<(MarkRule, BTreeMap<usize, MarkRule>), AppError>
{
    let states = match state
    {
        StateSpec::PerItem { states, .. } => states.as_slice(),
        StateSpec::Count { .. } | StateSpec::ByHand => &[],
    };
    let mut item_marks = BTreeMap::new();
    for (index, item) in schema.listed_items.iter().enumerate()
    {
        if let Some(mark) = &item.mark
        {
            let rule = mark.resolve(&schema.id)?;
            rule.check(&schema.id, states.get(index))?;
            item_marks.insert(index, rule);
        }
    }
    let Some(mark) = &schema.mark else
    {
        return Ok((MarkRule::default(), item_marks));
    };
    let rule = mark.resolve(&schema.id)?;
    if states.is_empty()
    {
        rule.check(&schema.id, None)?;
    }
    for (index, state) in states.iter().enumerate()
    {
        if !item_marks.contains_key(&index)
        {
            rule.check(&schema.id, Some(state))?;
        }
    }
    return Ok((rule, item_marks));
}

/// The items marked `optional`. Only a search by value can tell that a save
/// has no record of an item, so any other state is refused.
fn optional_items(
    schema: &CategorySchema,
    state: &StateSpec,
) -> Result<BTreeSet<usize>, AppError>
{
    let mut optional = BTreeSet::new();
    for (index, item) in schema.listed_items.iter().enumerate()
    {
        if !item.optional
        {
            continue;
        }
        if !state.can_lack_record(index)
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{}` item `{}` is `optional`, which needs a `where` state without `gone`",
                schema.id, item.id
            )));
        }
        optional.insert(index);
    }
    return Ok(optional);
}

/// Whether a declared name stays inside the folder it is looked up in.
fn is_plain_file_name(name: &str) -> bool
{
    return !name.trim_matches(['.', ' ']).is_empty() && !name.contains(['/', '\\', ':']);
}

fn listed_items(schema: &CategorySchema) -> Result<Vec<ProgressItem>, AppError>
{
    let mut items = Vec::with_capacity(schema.listed_items.len());
    for item in &schema.listed_items
    {
        if item.id.is_empty() || item.name.is_empty()
        {
            return Err(AppError::Usage(format!(
                "progress.toml category `{}` has an item without an id or name",
                schema.id
            )));
        }
        items.push(ProgressItem {
            id: item.id.clone(),
            name: item.name.clone(),
        });
    }
    return super::items::validate_items(&schema.id, items);
}
