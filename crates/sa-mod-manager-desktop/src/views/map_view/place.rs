//! One place on the map: every item that is there. The levels of an activity or
//! the cars a chop shop wants share one.

use super::super::super::window::ShownMap;
use crate::capabilities::progress::common_name;
use crate::capabilities::world_map::tally::Tally;
use crate::capabilities::world_map::{MapMarker, MarkerState};

pub(super) struct Place<'a>
{
    /// The items with their places in the model's list, in its order.
    pub(super) items: Vec<(usize, &'a MapMarker)>,
    tally: Tally,
}

impl<'a> Place<'a>
{
    /// The place of `marker`. An item without a position is alone.
    pub(super) fn of(map: &'a ShownMap, marker: &'a MapMarker) -> Self
    {
        let items: Vec<(usize, &MapMarker)> = map
            .model
            .markers
            .iter()
            .enumerate()
            .filter(|(_, other)| {
                return std::ptr::eq(*other, marker) || (marker.world.is_some() && other.world == marker.world);
            })
            .collect();
        let tally = map.model.tally(items.iter().map(|(_, item)| return *item));
        return Self { items, tally };
    }

    /// `marker` by itself, whatever else is at its place.
    pub(super) fn alone(map: &'a ShownMap, marker: &'a MapMarker) -> Self
    {
        let items = map.model.markers.iter().enumerate().filter(|(_, other)| return std::ptr::eq(*other, marker)).collect();
        return Self { items, tally: map.model.tally(std::iter::once(marker)) };
    }

    /// What the items' names have in common, or who gives all of them, or the
    /// name of `marker`.
    pub(super) fn name(&self, marker: &'a MapMarker) -> &'a str
    {
        let names: Vec<&str> = self.items.iter().map(|(_, item)| return item.item_name.as_str()).collect();
        return common_name(&names).or_else(|| return self.giver()).unwrap_or(&marker.item_name);
    }

    /// The one person who gives everything here.
    fn giver(&self) -> Option<&'a str>
    {
        let mut people = self.items.iter().map(|(_, item)| return item.person.as_deref());
        let first = people.next().flatten()?;
        return people.all(|person| return person == Some(first)).then_some(first).filter(|_| return self.is_shared());
    }

    pub(super) fn is_shared(&self) -> bool
    {
        return self.items.len() > 1;
    }

    pub(super) fn is_of_one_category(&self) -> bool
    {
        let mut categories = self.items.iter().map(|(_, item)| return &item.category);
        let first = categories.next();
        return categories.all(|category| return Some(category) == first);
    }

    /// How many of its items are in this state. The save may tell how many are
    /// done without a word on which, and that is told here as well.
    pub(super) fn count(&self, state: MarkerState) -> usize
    {
        if state == MarkerState::Done
        {
            return self.tally.done;
        }
        return self.items.iter().filter(|(_, item)| return item.state == state).count();
    }

    /// `3 of 6 done`, or that nobody can tell.
    pub(super) fn summary(&self) -> String
    {
        return self.tally.in_words();
    }
}

#[cfg(test)]
mod tests;
