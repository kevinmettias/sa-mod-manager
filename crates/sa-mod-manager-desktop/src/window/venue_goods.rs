//! Where the things of the checklist are to be had that have no place of their own: the
//! shop that sells a shirt.

use std::collections::BTreeMap;
use crate::capabilities::progress::ProgressLayout;
use crate::capabilities::world_map::useful_places::UsefulPlacesSpec;

/// The first place, by its name on the map, that has each item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct VenueGoods
{
    names: Vec<String>,
    /// By category and item, which of the `names`.
    has: BTreeMap<String, BTreeMap<String, usize>>,
}

impl VenueGoods
{
    /// What the places have that the map lists for themselves.
    pub(crate) fn of(places: &[UsefulPlacesSpec], progress: &ProgressLayout) -> Self
    {
        let listed: Vec<&UsefulPlacesSpec> = places.iter().filter(|places| return places.listed_under.is_some()).collect();
        let mut goods = Self { names: listed.iter().map(|places| return places.name.clone()).collect(), has: BTreeMap::new() };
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

    /// Shops that have these items of the category `clothes`.
    pub(crate) fn shops(goods: &[(&str, &[&str])]) -> VenueGoods
    {
        let names = goods.iter().map(|(name, _)| return (*name).to_string()).collect();
        let items = goods.iter().enumerate().flat_map(|(index, (_, items))| return items.iter().map(move |item| return ((*item).to_string(), index)));
        return VenueGoods { names, has: BTreeMap::from([("clothes".to_string(), items.collect())]) };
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
}
