//! Where the things of the checklist are to be had that have no place of their own: the
//! shop that sells a shirt.

use std::collections::BTreeMap;
use crate::capabilities::progress::{Availability, ItemStanding, ProgressLayout, ProgressReport, ShoppingList};
use crate::capabilities::world_map::measures::distance_in_words;
use crate::capabilities::world_map::useful_places::UsefulPlacesSpec;

/// The first place, by its name on the map, that has each item.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct VenueGoods
{
    names: Vec<String>,
    /// By category and item, which of the `names`.
    has: BTreeMap<String, BTreeMap<String, usize>>,
    /// By name, where the nearest one is, once the game's files were read.
    nearest: BTreeMap<String, NearVenue>,
}

/// The nearest place of a name: `Ganton, 640 m`, and how far that is.
#[derive(Clone, Debug, PartialEq)]
struct NearVenue
{
    words: String,
    away: f64,
}

/// How much farther than the nearest shop one may be that has more to buy, in the
/// units of the map.
const SHORT_DETOUR: f64 = 300.0;

/// So many of these shops, the first of which is worth a visit most: of those that are
/// about equally near the one where the money is enough for the most.
pub(crate) fn worth_a_visit(mut open: Vec<OpenVenue<'_>>, most: usize) -> Vec<OpenVenue<'_>>
{
    let mut chosen = Vec::new();
    while let Some(nearest) = open.first().map(|shop| return shop.away).filter(|_| return chosen.len() < most)
    {
        let near = open.iter().enumerate().take_while(|(_, shop)| return shop.away <= nearest + SHORT_DETOUR);
        let best = near.max_by_key(|(at, shop)| return (shop.within_reach(), std::cmp::Reverse(*at))).map_or(0, |(at, _)| return at);
        chosen.push(open.remove(best));
    }
    return chosen;
}

/// A place where something can be bought now.
#[derive(Clone, Debug)]
pub(crate) struct OpenVenue<'c>
{
    pub(crate) name: &'c str,
    /// The category and the item of the first thing that is left there.
    pub(crate) first: (&'c str, &'c str),
    /// How many things can be bought there now.
    pub(crate) things: usize,
    /// What they cost, where the package says so.
    pub(crate) costs: Option<ShoppingList>,
    /// Where the nearest one is, and how far.
    pub(crate) place: &'c str,
    pub(crate) away: f64,
}

impl OpenVenue<'_>
{
    /// How many of its things the money is enough for. What has no price, or is paid with
    /// money that nobody knows of, counts as if it were.
    pub(crate) fn within_reach(&self) -> usize
    {
        let Some((list, reach)) = self.costs.as_ref().and_then(|list| return Some((list, list.within_reach()?))) else
        {
            return self.things;
        };
        return self.things.saturating_sub(list.things).saturating_add(reach);
    }
}

impl VenueGoods
{
    /// What the places have that the map lists for themselves.
    pub(crate) fn of(places: &[UsefulPlacesSpec], progress: &ProgressLayout) -> Self
    {
        let listed: Vec<&UsefulPlacesSpec> = places.iter().filter(|places| return places.listed_under.is_some()).collect();
        let mut goods = Self { names: listed.iter().map(|places| return places.name.clone()).collect(), has: BTreeMap::new(), nearest: BTreeMap::new() };
        for category in &progress.categories
        {
            let sold = category.items.iter().filter_map(|item| {
                let first = listed.iter().position(|places| return places.serves(&category.id, &item.id))?;
                return Some((item.id.clone(), first));
            });
            let sold: BTreeMap<String, usize> = sold.collect();
            if !sold.is_empty()
            {
                goods.has.insert(category.id.clone(), sold);
            }
        }
        return goods;
    }

    /// Take over where the nearest of each is: its name, the district and the distance.
    pub(crate) fn take_nearest(&mut self, nearest: Vec<(String, Option<String>, f64)>, is_in_metres: bool)
    {
        let words = nearest.into_iter().filter_map(|(name, district, away)| {
            let parts: Vec<String> = [district, distance_in_words(away, is_in_metres)].into_iter().flatten().collect();
            return (!parts.is_empty()).then(|| return (name, NearVenue { words: parts.join(", "), away }));
        });
        self.nearest = words.collect();
    }

    /// Where the nearest place of this name is.
    pub(crate) fn nearest(&self, name: &str) -> Option<&str>
    {
        return self.nearest.get(name).map(|near| return near.words.as_str());
    }

    /// Where something can be bought now, the nearest first. Without a story nobody knows
    /// what is for sale, and without a player nothing is near.
    pub(crate) fn open_now<'c>(&'c self, report: &'c ProgressReport) -> Vec<OpenVenue<'c>>
    {
        let Some(story) = &report.story else
        {
            return Vec::new();
        };
        let mut left: BTreeMap<usize, Vec<(&str, &str, &ItemStanding)>> = BTreeMap::new();
        for category in &report.categories
        {
            let Some(sold) = self.has.get(&category.id) else
            {
                continue;
            };
            for item in &category.missing_items
            {
                let standing = story.of(&category.id, &item.id).filter(|standing| return matches!(standing.availability, Availability::Now { .. }));
                if let Some((venue, standing)) = sold.get(&item.id).zip(standing)
                {
                    left.entry(*venue).or_default().push((category.id.as_str(), item.id.as_str(), standing));
                }
            }
        }
        let open = left.into_iter().filter_map(|(venue, things)| {
            let name = self.names.get(venue)?;
            let near = self.nearest.get(name)?;
            let (category, item, _) = things.first()?;
            let prices = things.iter().filter_map(|(_, _, standing)| return Some((standing.facts.price.as_ref()?, true)));
            return Some(OpenVenue {
                name,
                first: (category, item),
                things: things.len(),
                costs: ShoppingList::of(prices),
                place: &near.words,
                away: near.away,
            });
        });
        let mut open: Vec<OpenVenue<'c>> = open.collect();
        open.sort_by(|one, other| return one.away.total_cmp(&other.away));
        return open;
    }

    /// Where this is to be had.
    pub(crate) fn place_for(&self, category: &str, item: &str) -> Option<&str>
    {
        let name = self.has.get(category)?.get(item)?;
        return self.names.get(*name).map(String::as_str);
    }

    /// Whether anything of this category is to be had somewhere.
    pub(crate) fn has_category(&self, category: &str) -> bool
    {
        return self.has.contains_key(category);
    }

    /// The one place that has all of these.
    pub(crate) fn place_for_all<'i>(&self, mut items: impl Iterator<Item = (&'i str, &'i str)>) -> Option<&str>
    {
        let (category, item) = items.next()?;
        let place = self.place_for(category, item)?;
        return items.all(|(category, item)| return self.place_for(category, item) == Some(place)).then_some(place);
    }
}

#[cfg(test)]
pub(crate) mod tests
{
    use super::*;
    use crate::capabilities::progress::Price;

    /// Shops that have these items of the category `clothes`.
    pub(crate) fn shops(goods: &[(&str, &[&str])]) -> VenueGoods
    {
        let names = goods.iter().map(|(name, _)| return (*name).to_string()).collect();
        let items = goods.iter().enumerate().flat_map(|(index, (_, items))| return items.iter().map(move |item| return ((*item).to_string(), index)));
        return VenueGoods { names, has: BTreeMap::from([("clothes".to_string(), items.collect())]), nearest: BTreeMap::new() };
    }

    #[test]
    fn a_list_leads_to_a_shop_only_when_the_shop_has_all_of_it()
    {
        let shops = shops(&[("Binco", &["cap", "vest"]), ("Zip", &["scarf"])]);
        let all = |items: &[&'static str]| return shops.place_for_all(items.iter().map(|item| return ("clothes", *item))).map(str::to_string);
        assert_eq!(all(&["cap", "vest"]).as_deref(), Some("Binco"));
        assert_eq!(all(&["cap", "scarf"]), None, "two shops");
        assert_eq!(all(&["cap", "crown"]), None, "nobody sells a crown");
        assert_eq!(all(&[]), None);
        assert!(shops.has_category("clothes") && !shops.has_category("tags"));
    }

    #[test]
    fn the_nearest_shop_is_told_by_its_district_and_how_far_it_is()
    {
        let mut shops = shops(&[("Binco", &["cap"]), ("Zip", &["scarf"])]);
        shops.take_nearest(vec![("Binco".to_string(), Some("Ganton".to_string()), 640.0)], true);
        assert_eq!((shops.nearest("Binco"), shops.nearest("Zip")), (Some("Ganton, 640 m"), None));
        shops.take_nearest(vec![("Zip".to_string(), None, 640.0)], false);
        assert_eq!(shops.nearest("Zip"), None, "neither a name nor a length that means anything");
    }

    #[test]
    fn a_shop_with_more_to_buy_is_worth_a_short_detour()
    {
        let shop = |name, things, away| return OpenVenue { name, first: ("clothes", "cap"), things, costs: None, place: "", away };
        let open = || return vec![shop("Snack", 1, 200.0), shop("Binco", 50, 250.0), shop("Zip", 50, 260.0), shop("Victim", 90, 900.0)];
        let names = |most| return worth_a_visit(open(), most).iter().map(|shop| return shop.name).collect::<Vec<_>>();
        assert_eq!(names(1), ["Binco"], "of two alike the nearer one");
        assert_eq!(names(2), ["Binco", "Zip"]);
        assert_eq!(names(9), ["Binco", "Zip", "Snack", "Victim"], "a long way is no detour");
        // Everything is dear in one of them.
        let price = |costs: u64| return Price { costs, held: Some(100), stashed: None, holder: None, sign: "$".to_string() };
        let prices = [price(90), price(500), price(700)];
        let dear = OpenVenue { costs: ShoppingList::of(prices.iter().map(|price| return (price, true))), ..shop("Dear", 4, 210.0) };
        assert_eq!(dear.within_reach(), 2, "one of the three with a price, and the one without");
        let cheap = shop("Cheap", 3, 220.0);
        assert_eq!(worth_a_visit(vec![dear, cheap], 1).first().map(|shop| return shop.name), Some("Cheap"));
    }
}
