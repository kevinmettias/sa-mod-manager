//! Items that are not always at the same place: the game's files number the
//! places, and the save says which number counts, such as the next of several
//! meetings.

use crate::prelude::*;
use crate::progress::ItemSteps;
use crate::save_layout::AnnotatedLayout;
use super::MarkerPosition;
use super::model::StartPlace;
use super::places::found_by_id;

#[cfg(test)]
mod tests;

/// What tells the number of the place where an item is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChosenBy
{
    /// The step of the item that comes next, from 1.
    Step,
    /// Fields of the save. `{}` in a path is the item's place in its category, from 0.
    Fields
    {
        place: String,
        /// The number of the place whose end counts, when it is not that of `place`.
        end: Option<String>,
    },
}

impl ChosenBy
{
    fn of_item(&self, index: usize) -> Self
    {
        let path = |path: &String| return path.replace("{}", &index.to_string());
        return match self
        {
            Self::Step => Self::Step,
            Self::Fields { place, end } => Self::Fields { place: path(place), end: end.as_ref().map(path) },
        };
    }
}

#[derive(Clone, Debug, PartialEq)]
struct NumberedPlace
{
    /// The place without a number stands for the item until the save has one.
    number: Option<i64>,
    start: StartPlace,
    end: Option<[f64; 2]>,
}

/// All places that one item can have.
#[derive(Clone, Debug, PartialEq)]
pub struct NumberedPlaces
{
    chosen_by: ChosenBy,
    places: Vec<NumberedPlace>,
}

/// What a save says of where its items are.
#[derive(Clone, Copy)]
pub struct PlaceNumbers<'a>
{
    /// How far the items are that are done in steps, by their keys.
    pub steps: &'a BTreeMap<String, ItemSteps>,
    pub annotated: &'a AnnotatedLayout,
}

impl PlaceNumbers<'_>
{
    /// A field that holds a number of a place. Less than 0 means none.
    fn at(&self, path: &str) -> Option<i64>
    {
        let field = self.annotated.fields.iter().find(|field| return field.path == path)?;
        return field.value.as_i64().filter(|number| return *number >= 0);
    }
}

impl NumberedPlaces
{
    /// The places of every item of a category that has any, in checklist order.
    pub(super) fn of_items(
        chosen_by: &ChosenBy,
        ids: &[&str],
        positions: &[MarkerPosition],
        is_shared: bool,
    ) -> Vec<Option<Self>>
    {
        let mut by_id: BTreeMap<&str, Vec<NumberedPlace>> = BTreeMap::new();
        for position in positions
        {
            if let Some(id) = position.id.as_deref()
            {
                let start = StartPlace { world: position.world, area: None, region: None, end: None };
                by_id.entry(id).or_default().push(NumberedPlace { number: position.number, start, end: position.end });
            }
        }
        return ids
            .iter()
            .enumerate()
            .map(|(index, id)| {
                let places = found_by_id(&by_id, id, is_shared)?.clone();
                return Some(Self { chosen_by: chosen_by.of_item(index), places });
            })
            .collect();
    }

    pub(super) fn starts_mut(&mut self) -> impl Iterator<Item = &mut StartPlace>
    {
        return self.places.iter_mut().map(|place| return &mut place.start);
    }

    /// Where the item with this key is in a save, and where it ends. Nothing when
    /// the save has no number and every place has one.
    pub(super) fn chosen(&self, key: &str, numbers: PlaceNumbers<'_>) -> Option<(StartPlace, Option<[f64; 2]>)>
    {
        let numbered = |number: i64| return self.places.iter().find(|place| return place.number == Some(number));
        let (place, end) = match &self.chosen_by
        {
            ChosenBy::Step =>
            {
                let step = numbers.steps.get(key).and_then(|steps| return i64::try_from(steps.number()).ok());
                (step.and_then(numbered), None)
            }
            ChosenBy::Fields { place, end } => (numbers.at(place).and_then(numbered), end.as_ref()),
        };
        let Some(place) = place else
        {
            let unnumbered = self.places.iter().find(|place| return place.number.is_none())?;
            return Some((unnumbered.start.clone(), unnumbered.end));
        };
        let end = match end
        {
            None => place.end,
            Some(end) => numbers.at(end).and_then(numbered).and_then(|place| return place.end),
        };
        return Some((place.start.clone(), end));
    }
}
