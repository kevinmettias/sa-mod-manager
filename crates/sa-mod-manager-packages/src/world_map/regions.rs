//! Progress by region: the cities and counties that the items of a checklist lie
//! in, and how much of each category is done there.

use std::collections::BTreeMap;

/// The name for what lies in no region, such as something out at sea.
pub const ELSEWHERE: &str = "Elsewhere";

/// The name a region goes by, also when it is none.
#[must_use]
pub fn region_name(region: Option<&str>) -> &str
{
    return region.unwrap_or(ELSEWHERE);
}

/// How much of something is done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Tally
{
    pub done: usize,
    pub total: usize,
}

impl Tally
{
    pub fn count(&mut self, is_done: bool)
    {
        self.total = self.total.saturating_add(1);
        self.done = self.done.saturating_add(usize::from(is_done));
    }

    #[must_use]
    pub fn left(&self) -> usize
    {
        return self.total.saturating_sub(self.done);
    }

    /// Whether there is something and all of it is done.
    #[must_use]
    pub fn is_complete(&self) -> bool
    {
        return self.total > 0 && self.done >= self.total;
    }
}

/// What is done in each region, category by category.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionTallies<'a>
{
    by_region: BTreeMap<&'a str, BTreeMap<&'a str, Tally>>,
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
        }
        return tallies;
    }

    /// The regions, the one with the most items first and what lies in none last.
    #[must_use]
    pub fn regions(&self) -> Vec<&'a str>
    {
        let mut regions: Vec<&str> = self.by_region.keys().copied().collect();
        let rank = |region: &str| return (region == ELSEWHERE, usize::MAX.saturating_sub(self.region(region).total));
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
        return sum(self.by_region.values().filter_map(|categories| return categories.get(category)));
    }

    #[must_use]
    pub fn cell(&self, region: &str, category: &str) -> Tally
    {
        return self.by_region.get(region).and_then(|categories| return categories.get(category)).copied().unwrap_or_default();
    }

    #[must_use]
    pub fn all(&self) -> Tally
    {
        return sum(self.by_region.values().flat_map(BTreeMap::values));
    }
}

fn sum<'t>(tallies: impl Iterator<Item = &'t Tally>) -> Tally
{
    return tallies.fold(Tally::default(), |all, tally| {
        return Tally { done: all.done.saturating_add(tally.done), total: all.total.saturating_add(tally.total) };
    });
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
        assert_eq!(tallies.category("tags"), Tally { done: 2, total: 4 });
        assert_eq!(tallies.region("Old Town"), Tally { done: 2, total: 3 });
        assert_eq!(tallies.region("Old Town").left(), 1);
        assert_eq!(tallies.all(), Tally { done: 3, total: 8 });
        assert_eq!(tallies.cell("Harbour", "tags"), Tally::default(), "nothing of it lies there");
        assert!(!tallies.cell("Harbour", "tags").is_complete());
    }
}
