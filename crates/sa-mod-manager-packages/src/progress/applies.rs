//! Which parts of a package's checklist one save uses. Several games can share
//! a save format; a field of the save then tells which of them wrote it.

use crate::save_layout::annotated::AnnotatedLayout;
use crate::prelude::*;
use super::schema::{GamePercent, ProgressCategory, ProgressItem, ProgressLayout};
use super::state::ConditionValue;

#[cfg(test)]
mod tests;

/// `when = { field = "<path>", equals = <value> }`: the part is for saves whose
/// field holds the value. A save without the field is another game's.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppliesWhen
{
    field: String,
    equals: ConditionValue,
}

impl AppliesWhen
{
    pub(super) fn holds(&self, annotated: &AnnotatedLayout) -> bool
    {
        return annotated
            .fields
            .iter()
            .find(|field| return field.path == self.field)
            .is_some_and(|field| return self.equals.matches(&field.value));
    }
}

/// `[[wording]]`: what items are called in the saves that `when` is for. A mod can give
/// something else for the same feat, and the save counts it at the same place.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Wording
{
    when: AppliesWhen,
    /// The other name of an item, by its `category/item`.
    names: BTreeMap<String, String>,
}

impl Wording
{
    /// Refuse a name that is empty, or for an item that the checklist does not have.
    pub(super) fn check(&self, categories: &[ProgressCategory]) -> Result<(), String>
    {
        for (key, name) in &self.names
        {
            if name.trim().is_empty()
            {
                return Err(format!("a `wording` has no name for `{key}`"));
            }
            let has_item = key.split_once('/').is_some_and(|(category, item)| {
                let category = categories.iter().find(|known| return known.id == category);
                return category.is_some_and(|known| return known.items.iter().any(|known| return known.id == item));
            });
            if !has_item
            {
                return Err(format!("a `wording` names `{key}`, which is no item"));
            }
        }
        return Ok(());
    }

    fn name_of(&mut self, category: &str, item: &ProgressItem) -> Option<String>
    {
        return self.names.remove(&format!("{category}/{}", item.id));
    }
}

impl ProgressLayout
{
    /// The files beside a save that hold a part of the checklist.
    pub fn companion_names(&self) -> BTreeSet<&str>
    {
        return self.categories.iter().filter_map(|category| return category.companion.as_deref()).collect();
    }

    /// The checklist for one save: only the categories and the times of the story that are
    /// for it, under the names that its game has for the items, and the completion figure
    /// its game keeps.
    pub fn for_save(mut self, annotated: &AnnotatedLayout) -> Self
    {
        let is_for_save = |when: &Option<AppliesWhen>| -> bool {
            return when.as_ref().is_none_or(|when| return when.holds(annotated));
        };
        self.categories.retain(|category| return is_for_save(&category.when));
        let wordings = std::mem::take(&mut self.wordings);
        for mut wording in wordings.into_iter().filter(|wording| return wording.when.holds(annotated))
        {
            for category in &mut self.categories
            {
                for item in &mut category.items
                {
                    item.name = wording.name_of(&category.id, item).unwrap_or_else(|| return std::mem::take(&mut item.name));
                }
            }
        }
        self.story = self.story.map(|story| return story.for_save(annotated));
        let figure = self
            .game_percents
            .iter()
            .find(|figure| return is_for_save(&figure.when))
            .cloned();
        self.use_game_percent(figure);
        return self;
    }

    pub(super) fn use_game_percent(&mut self, figure: Option<GamePercent>)
    {
        let (field, total_field, extract) = match figure
        {
            Some(figure) => (Some(figure.field), figure.total_field, figure.extract),
            None => (None, None, None),
        };
        self.game_percent_field = field;
        self.game_percent_total_field = total_field;
        self.game_percent_extract = extract;
    }
}
