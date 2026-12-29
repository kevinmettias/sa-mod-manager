//! Places that are no item of the checklist themselves but serve some: the houses a
//! burglar can rob. The map shows them together with such an item.

use crate::prelude::*;
use super::model::MapMarker;
use crate::progress::{item_key, matches_pattern};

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
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UsefulPlacesSchema
{
    name: String,
    items: Vec<String>,
    position: CodecSchema,
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CodecSchema
{
    codec: String,
}

pub(super) fn parse_useful_places(schema: UsefulPlacesSchema) -> Result<UsefulPlacesSpec, AppError>
{
    let is_blank = |text: &String| return text.trim().is_empty();
    if is_blank(&schema.name) || is_blank(&schema.position.codec) || schema.note.as_ref().is_some_and(is_blank)
    {
        return Err(AppError::Usage("world-map.toml has [[places]] with an empty name, codec or note".to_string()));
    }
    if schema.items.is_empty() || schema.items.iter().any(is_blank)
    {
        return Err(AppError::Usage(format!("world-map.toml places `{}` need `items` that they serve", schema.name)));
    }
    return Ok(UsefulPlacesSpec { name: schema.name, items: schema.items, codec: schema.position.codec, note: schema.note });
}

impl UsefulPlacesSpec
{
    pub(super) fn serves(&self, category: &str, item: &str) -> bool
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

#[cfg(test)]
mod tests
{
    use super::{UsefulPlace, UsefulPlaces, UsefulPlacesSpec};

    #[test]
    fn a_place_serves_the_items_that_the_codec_names_with_it_or_all()
    {
        let place = |x: f64, items: Option<&str>| return UsefulPlace { world: [x, 0.0], items: items.map(str::to_string) };
        let cars = UsefulPlaces {
            spec: UsefulPlacesSpec {
                name: "Cars".to_string(),
                items: vec!["missions/*".to_string()],
                codec: "demo.cars".to_string(),
                note: None,
            },
            places: vec![place(1.0, Some("missions/first")), place(2.0, Some("missions/*")), place(3.0, None), place(4.0, Some("races/loop"))],
        };
        let of = |category: &str, item: &str| return cars.serving(category, item).map(|[x, _]| return x).collect::<Vec<f64>>();
        assert_eq!(of("missions", "first"), [1.0, 2.0, 3.0]);
        assert_eq!(of("missions", "second"), [2.0, 3.0]);
        assert!(of("races", "loop").is_empty(), "the package names no races");
    }
}
