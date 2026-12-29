//! Places that are no item of the checklist themselves but serve some: the houses a
//! burglar can rob, the shops that sell a shirt. The map shows them together with such an
//! item, and lists those for themselves that the package gives a heading.

use crate::prelude::*;
use super::model::{MapMarker, MarkerState};
use crate::progress::{ProgressLayout, ProgressReport, item_key, matches_pattern};

/// What the package says of such places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsefulPlacesSpec
{
    /// What they are, in the plural and as the user reads it: `Houses to rob`.
    pub name: String,
    /// Patterns of `category/item`, as in `story.toml`: the items they serve.
    pub items: Vec<String>,
    /// The codec that reads them from the installed game.
    pub codec: String,
    /// The names that the codec gives to those of its places that are meant. Without any all
    /// of them are.
    pub named: Vec<String>,
    /// The heading below which the map lists them for themselves, with what is left to do
    /// there: `Shops`. Without it they are seen only with an item that they serve.
    pub listed_under: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UsefulPlacesSchema
{
    name: String,
    items: Vec<String>,
    position: CodecSchema,
    listed_under: Option<String>,
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CodecSchema
{
    codec: String,
    #[serde(default)]
    named: Vec<String>,
}

pub(super) fn parse_useful_places(schema: UsefulPlacesSchema) -> Result<UsefulPlacesSpec, AppError>
{
    let is_blank = |text: &String| return text.trim().is_empty();
    let texts = [Some(&schema.name), Some(&schema.position.codec), schema.listed_under.as_ref(), schema.note.as_ref()];
    if texts.into_iter().flatten().chain(&schema.position.named).any(is_blank)
    {
        return Err(AppError::Usage("world-map.toml has [[places]] with an empty name, codec, heading or note".to_string()));
    }
    if schema.items.is_empty() || schema.items.iter().any(is_blank)
    {
        return Err(AppError::Usage(format!("world-map.toml places `{}` need `items` that they serve", schema.name)));
    }
    return Ok(UsefulPlacesSpec {
        name: schema.name,
        items: schema.items,
        codec: schema.position.codec,
        named: schema.position.named,
        listed_under: schema.listed_under,
        note: schema.note,
    });
}

impl UsefulPlacesSpec
{
    pub fn serves(&self, category: &str, item: &str) -> bool
    {
        let key = item_key(category, item);
        return self.items.iter().any(|pattern| return matches_pattern(pattern, &key));
    }

    /// The patterns that no item of the checklist fits.
    pub(crate) fn unknown_items<'s>(&'s self, items: &'s [String]) -> impl Iterator<Item = &'s String>
    {
        return self.items.iter().filter(|pattern| return !items.iter().any(|item| return matches_pattern(pattern, item)));
    }
}

/// One such place in the installed game.
#[derive(Clone, Debug, PartialEq)]
pub struct UsefulPlace
{
    pub world: [f64; 2],
    /// The pattern of the items that it serves, where the codec names them. Without it the
    /// place serves all items of its kind.
    pub items: Option<String>,
    /// What this one is called, where it has a name of its own.
    pub name: Option<String>,
    /// What there is to say of this one alone.
    pub note: Option<String>,
}

impl UsefulPlace
{
    /// A place that serves these items, or all of its kind.
    pub fn at(world: [f64; 2], items: Option<String>) -> Self
    {
        return Self { world, items, name: None, note: None };
    }
}

impl UsefulPlacesSpec
{
    /// Which of the places that the codec gives are meant, `world` and the name of each.
    pub(super) fn places(&self, given: impl Iterator<Item = ([f64; 2], Option<String>)>) -> Vec<UsefulPlace>
    {
        if self.named.is_empty()
        {
            return given.map(|(world, items)| return UsefulPlace::at(world, items)).collect();
        }
        let meant = given.filter(|(_, name)| return name.as_ref().is_some_and(|name| return self.named.contains(name)));
        return meant.map(|(world, _)| return UsefulPlace::at(world, None)).collect();
    }
}

/// Such places as they are in the installed game.
#[derive(Clone, Debug, PartialEq)]
pub struct UsefulPlaces
{
    pub spec: UsefulPlacesSpec,
    pub places: Vec<UsefulPlace>,
}

impl UsefulPlaces
{
    /// The places that serve this item.
    pub fn of(&self, marker: &MapMarker) -> impl Iterator<Item = [f64; 2]>
    {
        return self.serving(&marker.category, &marker.item_id);
    }

    fn serving(&self, category: &str, item: &str) -> impl Iterator<Item = [f64; 2]>
    {
        let key = item_key(category, item);
        let places = if self.spec.serves(category, item) { self.places.as_slice() } else { &[] };
        let is_for = move |place: &&UsefulPlace| return place.items.as_ref().is_none_or(|pattern| return matches_pattern(pattern, &key));
        return places.iter().filter(is_for).map(|place| return place.world);
    }
}

/// The places of one name that the map lists for themselves, such as the shops of one
/// chain, with the items that they serve as they are in a save.
#[derive(Clone, Debug)]
pub struct Venue
{
    /// Which of the model's useful places they are.
    pub kind: usize,
    /// What they serve, in the order of the checklist. None of it has a place of its own
    /// here, and what this save does not list is left out.
    pub goods: Vec<MapMarker>,
}

impl Venue
{
    /// The kinds that the package gives a heading, and that the game has somewhere.
    pub(super) fn all(kinds: &[UsefulPlaces], package: &str, progress: &ProgressLayout, report: &ProgressReport) -> Vec<Self>
    {
        let listed = kinds.iter().enumerate().filter(|(_, kind)| return kind.spec.listed_under.is_some() && !kind.places.is_empty());
        let venues = listed.map(|(index, kind)| {
            let served = progress.categories.iter().flat_map(|category| {
                let items = category.items.iter().filter(|item| return kind.spec.serves(&category.id, &item.id));
                return items.map(|item| return MapMarker::of_item(package, &category.id, item));
            });
            let mut goods: Vec<MapMarker> = served.collect();
            goods.iter_mut().for_each(|item| item.restate(progress, report));
            goods.retain(|item| return !item.is_left_out);
            return Self { kind: index, goods };
        });
        return venues.filter(|venue| return !venue.goods.is_empty()).collect();
    }

    pub fn has(&self, category: &str, item: &str) -> bool
    {
        return self.goods.iter().any(|known| return known.item_id == item && known.category == category);
    }

    /// How many of its goods the player has.
    pub fn done(&self) -> usize
    {
        return self.goods.iter().filter(|item| return item.state == MarkerState::Done).count();
    }
}

#[cfg(test)]
mod tests
{
    use super::{UsefulPlace, UsefulPlaces, UsefulPlacesSpec};

    #[test]
    fn a_place_serves_the_items_that_the_codec_names_with_it_or_all()
    {
        let place = |x: f64, items: Option<&str>| return UsefulPlace::at([x, 0.0], items.map(str::to_string));
        let cars = UsefulPlaces {
            spec: UsefulPlacesSpec {
                name: "Cars".to_string(),
                items: vec!["missions/*".to_string()],
                codec: "demo.cars".to_string(),
                named: Vec::new(),
                listed_under: None,
                note: None,
            },
            places: vec![place(1.0, Some("missions/first")), place(2.0, Some("missions/*")), place(3.0, None), place(4.0, Some("races/loop"))],
        };
        let of = |category: &str, item: &str| return cars.serving(category, item).map(|[x, _]| return x).collect::<Vec<f64>>();
        assert_eq!(of("missions", "first"), [1.0, 2.0, 3.0]);
        assert_eq!(of("missions", "second"), [2.0, 3.0]);
        assert!(of("races", "loop").is_empty(), "the package names no races");
    }

    #[test]
    fn of_a_codec_for_all_shops_a_kind_takes_those_with_its_name()
    {
        let mut spec = UsefulPlacesSpec {
            name: "Hats".to_string(),
            items: vec!["clothes/hat-*".to_string()],
            codec: "demo.shops".to_string(),
            named: vec!["hats".to_string()],
            listed_under: Some("Shops".to_string()),
            note: None,
        };
        let given = || return [([1.0, 0.0], Some("hats".to_string())), ([2.0, 0.0], Some("food".to_string()))].into_iter();
        assert_eq!(spec.places(given()), [UsefulPlace::at([1.0, 0.0], None)], "each serves all items of its kind");
        spec.named.clear();
        assert_eq!(spec.places(given()).len(), 2);
    }
}
