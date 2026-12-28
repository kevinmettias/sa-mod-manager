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

/// Such places as they are in the installed game.
#[derive(Clone, Debug, PartialEq)]
pub struct UsefulPlaces
{
    pub spec: UsefulPlacesSpec,
    pub places: Vec<[f64; 2]>,
}

impl UsefulPlaces
{
    pub fn serves(&self, marker: &MapMarker) -> bool
    {
        return self.spec.serves(&marker.category, &marker.item_id);
    }
}
