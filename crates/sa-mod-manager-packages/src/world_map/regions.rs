//! Progress by region: the cities and counties that the items of a checklist lie
//! in, and how much of each category is done there.

use std::collections::BTreeMap;
use crate::progress::ProgressReport;
use super::model::MarkerState;

pub use super::tally::{Tally, tallies};

/// The name for what lies in no region, such as something out at sea.
pub const ELSEWHERE: &str = "Elsewhere";

/// The name for what has no known place at all.
pub const WITHOUT_PLACE: &str = "Without a place on the map";

/// The name a region goes by, also when it is none.
#[must_use]
pub fn region_name(region: Option<&str>) -> &str
{
    return region.unwrap_or(ELSEWHERE);
}

/// What is done in each region, category by category.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionTallies<'a>
{
    by_region: BTreeMap<&'a str, BTreeMap<&'a str, Tally>>,
    /// The same without the regions. What the save only counts can be told of
    /// all regions together, and not of each.
    everywhere: BTreeMap<&'a str, Tally>,
}

impl<'a> RegionTallies<'a>
{
    /// Count items that have a place: the region, the category, and whether it is done.
    pub fn of(items: impl IntoIterator<Item = (Option<&'a str>, &'a str, bool)>) -> Self
    {
        let mut tallies = Self::default();
        for (region, category, is_done) in items
        {
            let categories = tallies.by_region.entry(region_name(region)).or_default();
            categories.entry(category).or_default().count(is_done);
            tallies.everywhere.entry(category).or_default().count(is_done);
        }
        return tallies;
    }

    /// The same from the state of each item. A category that the save only counts
    /// is told by that count where one region has all of it.
    pub fn told_by(report: &ProgressReport, items: impl IntoIterator<Item = (Option<&'a str>, &'a str, MarkerState)>) -> Self
    {
        let mut by_region: BTreeMap<&str, Vec<(&str, MarkerState)>> = BTreeMap::new();
        for (region, category, state) in items
        {
            by_region.entry(region_name(region)).or_default().push((category, state));
        }
        return Self {
            everywhere: tallies(report, by_region.values().flatten().copied()),
            by_region: by_region.into_iter().map(|(region, items)| return (region, tallies(report, items))).collect(),
        };
    }

    /// The regions, the one with the most items first, and last what lies in none and what
    /// has no place.
    #[must_use]
    pub fn regions(&self) -> Vec<&'a str>
    {
        let mut regions: Vec<&str> = self.by_region.keys().copied().collect();
        let rank = |region: &str| return (region == WITHOUT_PLACE, region == ELSEWHERE, usize::MAX.saturating_sub(self.region(region).total));
        regions.sort_by_key(|region| return rank(region));
        return regions;
    }

    /// All categories of a region together.
    #[must_use]
    pub fn region(&self, region: &str) -> Tally
    {
        return sum(self.by_region.get(region).into_iter().flat_map(BTreeMap::values));
    }

    /// A category in all regions together.
    #[must_use]
    pub fn category(&self, category: &str) -> Tally
    {
        return self.everywhere.get(category).copied().unwrap_or_default();
    }

    #[must_use]
    pub fn cell(&self, region: &str, category: &str) -> Tally
    {
        return self.by_region.get(region).and_then(|categories| return categories.get(category)).copied().unwrap_or_default();
    }

    #[must_use]
    pub fn all(&self) -> Tally
    {
        return sum(self.everywhere.values());
    }
}

/// The same with names of its own, to be kept beside what it was counted from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptTallies
{
    by_region: BTreeMap<String, BTreeMap<String, Tally>>,
    everywhere: BTreeMap<String, Tally>,
}

impl KeptTallies
{
    #[must_use]
    pub fn of(tallies: &RegionTallies<'_>) -> Self
    {
        let named = |categories: &BTreeMap<&str, Tally>| return categories.iter().map(|(category, tally)| return ((*category).to_string(), *tally)).collect();
        return Self {
            by_region: tallies.by_region.iter().map(|(region, categories)| return ((*region).to_string(), named(categories))).collect(),
            everywhere: named(&tallies.everywhere),
        };
    }

    #[must_use]
    pub fn told(&self) -> RegionTallies<'_>
    {
        fn borrowed(categories: &BTreeMap<String, Tally>) -> BTreeMap<&str, Tally>
        {
            return categories.iter().map(|(category, tally)| return (category.as_str(), *tally)).collect();
        }
        return RegionTallies {
            by_region: self.by_region.iter().map(|(region, categories)| return (region.as_str(), borrowed(categories))).collect(),
            everywhere: borrowed(&self.everywhere),
        };
    }
}

fn sum<'t>(tallies: impl Iterator<Item = &'t Tally>) -> Tally
{
    return tallies.copied().fold(Tally::default(), Tally::and);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn sample() -> RegionTallies<'static>
    {
        return RegionTallies::of([
            (Some("Old Town"), "tags", true),
            (Some("Old Town"), "tags", true),
            (Some("Old Town"), "jumps", false),
            (Some("Harbour"), "jumps", true),
            (None, "jumps", false),
            (None, "jumps", false),
            (None, "tags", false),
            (None, "tags", false),
        ]);
    }

    #[test]
    fn the_region_with_the_most_comes_first_and_elsewhere_last()
    {
        assert_eq!(sample().regions(), ["Old Town", "Harbour", ELSEWHERE]);
        assert!(RegionTallies::of([]).regions().is_empty());
    }

    #[test]
    fn a_category_is_complete_in_one_region_and_open_in_all()
    {
        let tallies = sample();
        assert!(tallies.cell("Old Town", "tags").is_complete());
        assert_eq!(tallies.category("tags"), Tally { done: 2, missing: 2, unsure: 0, total: 4 });
        assert_eq!(tallies.region("Old Town"), Tally { done: 2, missing: 1, unsure: 0, total: 3 });
        assert_eq!(tallies.region("Old Town").left(), 1);
        assert_eq!(tallies.all(), Tally { done: 3, missing: 5, unsure: 0, total: 8 });
        assert_eq!(tallies.cell("Harbour", "tags"), Tally::default(), "nothing of it lies there");
        assert!(!tallies.cell("Harbour", "tags").is_complete());
    }
}
