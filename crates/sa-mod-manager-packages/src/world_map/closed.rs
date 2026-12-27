//! The parts of a game's world that the player had better keep out of at this
//! point of the story: roads barred, or police at once.

use crate::prelude::*;
use super::areas::is_inside;
use crate::progress::{ProgressLayout, ProgressReport};
use std::sync::Arc;

/// From this many wanted stars on the police is more than a nuisance.
const MANY_STARS: u8 = 3;

/// How bad it is to go there, the mildest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Danger
{
    /// A star or two, or somebody else than the police.
    Caution,
    /// Three stars or more at once.
    Police,
    /// The roads into it are barred too: the story has not opened it.
    Barred,
}

/// A checklist item that opens or closes an area.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Opening
{
    pub category: String,
    pub item: String,
    pub name: String,
}

/// One such part of the world.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClosedArea
{
    pub name: String,
    pub danger: Danger,
    /// The wanted stars the player has there at once.
    pub stars: u8,
    /// What closes it; nothing for one that is closed from the start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Opening>,
    /// What opens it; nothing for one that is always guarded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<Opening>,
    /// What else happens there: `Raiders shoot at once`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// It can have several parts.
    pub outlines: Vec<Vec<[f64; 2]>>,
    /// Where roads are barred.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub barriers: Vec<[f64; 2]>,
}

impl ClosedArea
{
    /// How bad it is to go to an area with these stars.
    pub(super) fn danger_of(stars: u8, is_barred: bool) -> Danger
    {
        return match (is_barred, stars)
        {
            (true, _) => Danger::Barred,
            (false, MANY_STARS..) => Danger::Police,
            (false, _) => Danger::Caution,
        };
    }

    /// Nothing in the story opens it.
    pub fn is_for_good(&self) -> bool
    {
        return self.until.is_none();
    }

    pub fn contains(&self, place: [f64; 2]) -> bool
    {
        return self.outlines.iter().any(|outline| return is_inside(outline, place));
    }

    /// What happens there: `4 wanted stars at once, roads barred`.
    pub fn effect_in_words(&self) -> String
    {
        let stars = match self.stars
        {
            0 => None,
            1 => Some("1 wanted star at once".to_string()),
            stars => Some(format!("{stars} wanted stars at once")),
        };
        let barred = (self.danger == Danger::Barred).then(|| return "roads barred".to_string());
        return stars.into_iter().chain(barred).chain(self.effect.clone()).collect::<Vec<_>>().join(", ");
    }

    /// How long that lasts: `until “The Green Sabre”`.
    pub fn end_in_words(&self) -> String
    {
        return self.until.as_ref().map_or_else(|| return "always".to_string(), |until| return format!("until “{}”", until.name));
    }

    /// Whether a save has it closed now. What it does not say of an item counts as
    /// not done.
    fn is_closed_in(&self, progress: &ProgressLayout, report: &ProgressReport) -> bool
    {
        let is_done = |wanted: &Opening| {
            let definition = progress.categories.iter().find(|category| return category.id == wanted.category);
            let index = definition.and_then(|definition| return definition.items.iter().position(|item| return item.id == wanted.item));
            let category = report.categories.iter().find(|category| return category.id == wanted.category);
            let state = index.zip(category).and_then(|(index, category)| return category.item_states.get(index).copied().flatten());
            return state == Some(true);
        };
        return self.after.as_ref().is_none_or(is_done) && !self.until.as_ref().is_some_and(is_done);
    }
}

/// Those of a map's closed areas that are closed in one save. The later ones are
/// drawn over the others: what never opens over what the story opens, the worst last.
pub fn closed_in(areas: &[Arc<ClosedArea>], progress: &ProgressLayout, report: &ProgressReport) -> Vec<Arc<ClosedArea>>
{
    let mut closed: Vec<Arc<ClosedArea>> =
        areas.iter().filter(|area| return area.is_closed_in(progress, report)).cloned().collect();
    closed.sort_by_key(|area| return (area.is_for_good(), area.danger));
    return closed;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn area(stars: u8, is_barred: bool) -> ClosedArea
    {
        return ClosedArea {
            name: "The mainland".to_string(),
            danger: ClosedArea::danger_of(stars, is_barred),
            stars,
            after: None,
            until: None,
            effect: None,
            note: None,
            outlines: vec![
                vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
                vec![[20.0, 0.0], [30.0, 0.0], [30.0, 10.0], [20.0, 10.0]],
            ],
            barriers: Vec::new(),
        };
    }

    #[test]
    fn an_area_in_two_parts_holds_what_is_in_either()
    {
        let area = area(4, true);
        assert!(area.contains([5.0, 5.0]) && area.contains([25.0, 5.0]));
        assert!(!area.contains([15.0, 5.0]));
    }

    #[test]
    fn barred_roads_are_worse_than_many_stars_and_those_than_a_few()
    {
        let dangers = [area(1, false), area(3, false), area(0, true)].map(|area| return area.danger);
        assert_eq!(dangers, [Danger::Caution, Danger::Police, Danger::Barred]);
        assert!(dangers.is_sorted());
    }

    #[test]
    fn it_is_told_what_happens_there_and_until_when()
    {
        assert_eq!(area(4, true).effect_in_words(), "4 wanted stars at once, roads barred");
        assert_eq!(area(1, false).effect_in_words(), "1 wanted star at once");
        let hunted = ClosedArea { effect: Some("raiders shoot at once".to_string()), ..area(0, false) };
        assert_eq!((hunted.effect_in_words().as_str(), hunted.danger), ("raiders shoot at once", Danger::Caution));
        assert_eq!(area(5, false).end_in_words(), "always");
        let until = Opening { category: "missions".to_string(), item: "bridge".to_string(), name: "The Bridge".to_string() };
        assert_eq!(ClosedArea { until: Some(until), ..area(4, true) }.end_in_words(), "until “The Bridge”");
    }
}
