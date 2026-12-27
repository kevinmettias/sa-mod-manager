//! Which parts of a package's checklist one save uses. Several games can share
//! a save format; a field of the save then tells which of them wrote it.

use crate::save_layout::annotated::AnnotatedLayout;
use crate::prelude::*;
use super::schema::{GamePercent, ProgressLayout};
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

impl ProgressLayout
{
    /// The files beside a save that hold a part of the checklist.
    pub fn companion_names(&self) -> BTreeSet<&str>
    {
        return self.categories.iter().filter_map(|category| return category.companion.as_deref()).collect();
    }

    /// The checklist for one save: only the categories that are for it, and
    /// the completion figure its game keeps.
    pub fn for_save(mut self, annotated: &AnnotatedLayout) -> Self
    {
        let is_for_save = |when: &Option<AppliesWhen>| -> bool {
            return when.as_ref().is_none_or(|when| return when.holds(annotated));
        };
        self.categories.retain(|category| return is_for_save(&category.when));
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
