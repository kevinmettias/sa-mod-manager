//! The game's own marks on this map: which of its icons stands for which item,
//! and their pictures from the installed game.

mod icon_drawing;

use crate::adapter_codecs::CodecSet;
use crate::prelude::*;
use crate::progress::{item_key, matches_pattern};
use super::MapImage;
use sa_mod_manager_foundation::at_once::each_of;
use icon_drawing::PartSchema;
pub use icon_drawing::IconDrawing;

/// The pictures of the icons, by the names the game gives them, as large as the
/// game has them and with straight alpha.
pub type Icons = BTreeMap<String, MapImage>;

/// Which icon of the game stands for what.
#[derive(Clone, Debug, PartialEq)]
pub struct IconsSpec
{
    /// The codec that reads them from the installed game.
    pub codec: String,
    /// The mark of the player.
    pub player: Option<String>,
    /// By the id of a checklist category.
    pub categories: BTreeMap<String, String>,
    /// By the name of the one who gives something.
    pub people: BTreeMap<String, String>,
    pub items: Vec<ItemIcon>,
    /// Icons drawn anew, by the names of the small ones that they stand for.
    pub drawings: BTreeMap<String, IconDrawing>,
}

/// An icon that some items have of their own.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemIcon
{
    pub icon: String,
    /// Patterns of `category/item`, as in `story.toml`.
    pub items: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct IconsSchema
{
    codec: String,
    player: Option<String>,
    #[serde(default)]
    categories: BTreeMap<String, String>,
    #[serde(default)]
    people: BTreeMap<String, String>,
    #[serde(default)]
    items: Vec<ItemIcon>,
    #[serde(default)]
    drawings: BTreeMap<String, Vec<PartSchema>>,
}

pub(super) fn parse_icons(schema: IconsSchema) -> Result<IconsSpec, AppError>
{
    let wrong = |reason: String| return AppError::Usage(format!("world-map.toml icons {reason}"));
    let mut drawings = BTreeMap::new();
    for (name, parts) in schema.drawings
    {
        let drawing = IconDrawing::of(parts).map_err(|reason| return wrong(format!("draw `{name}` with {reason}")))?;
        drawings.insert(name, drawing);
    }
    let icons = IconsSpec {
        codec: schema.codec,
        player: schema.player,
        categories: schema.categories,
        people: schema.people,
        items: schema.items,
        drawings,
    };
    if icons.codec.is_empty()
    {
        return Err(wrong("need a `codec`".to_string()));
    }
    if let Some(name) = icons.names().into_iter().find(|name| return name.trim().is_empty() || name.chars().any(char::is_uppercase))
    {
        return Err(wrong(format!("have the name `{name}`; a codec gives the names in lower case")));
    }
    if let Some(item) = icons.items.iter().find(|item| return item.items.is_empty())
    {
        return Err(wrong(format!("have `{}` for no items", item.icon)));
    }
    if let Some(name) = icons.drawings.keys().find(|name| return !icons.names().contains(name.as_str()))
    {
        return Err(wrong(format!("draw `{name}`, which stands for nothing")));
    }
    return Ok(icons);
}

impl IconsSpec
{
    /// Every icon that the package uses, each once.
    pub fn names(&self) -> BTreeSet<&str>
    {
        let of_items = self.items.iter().map(|item| return &item.icon);
        let all = self.player.iter().chain(self.categories.values()).chain(self.people.values()).chain(of_items);
        return all.map(String::as_str).collect();
    }

    /// The icons of the game, with the drawing in the place of each small one that has one.
    fn drawn_anew(&self, mut icons: Icons) -> Icons
    {
        let is_small = |name: &String| return icons.get(name).is_some_and(IconDrawing::stands_for);
        let drawings: Vec<(&String, &IconDrawing)> = self.drawings.iter().filter(|(name, _)| return is_small(name)).collect();
        let pictures = each_of(&drawings, |(name, drawing)| return ((*name).clone(), drawing.picture()));
        icons.extend(pictures);
        return icons;
    }

    /// The icon of an item: its own, that of the one who gives it or that of its
    /// category, the first of them that `icons` has.
    pub fn icon_of<'a>(&'a self, icons: &Icons, category: &str, item: &str, person: Option<&str>) -> Option<&'a str>
    {
        return self.icons_for(category, item, person).into_iter().find(|name| return icons.contains_key(*name));
    }

    /// The icons that stand for an item, the closest to it first.
    pub fn icons_for<'a>(&'a self, category: &str, item: &str, person: Option<&str>) -> Vec<&'a str>
    {
        let key = item_key(category, item);
        let is_named = |own: &&ItemIcon| return own.items.iter().any(|pattern| return matches_pattern(pattern, &key));
        let of_item = self.items.iter().filter(is_named).map(|own| return &own.icon);
        let of_person = person.and_then(|person| return self.people.get(person));
        return of_item.chain(of_person).chain(self.categories.get(category)).map(String::as_str).collect();
    }

    /// What it names that the package does not have. The items are only told when
    /// the checklist says which there are, and the people when the story does.
    pub(crate) fn unknown_names(&self, categories: &[String], items: Option<&[String]>, people: Option<&[String]>) -> Vec<String>
    {
        let strange = |known: &[String], name: &String| return !known.contains(name);
        let mut unknown = Vec::new();
        unknown.extend(self.categories.keys().filter(|id| return strange(categories, id)).map(|id| return format!("the category `{id}`")));
        if let Some(people) = people
        {
            unknown.extend(self.people.keys().filter(|name| return strange(people, name)).map(|name| return format!("the person `{name}`")));
        }
        if let Some(items) = items
        {
            let patterns = self.items.iter().flat_map(|own| return &own.items);
            let empty = patterns.filter(|pattern| return !items.iter().any(|item| return matches_pattern(pattern, item)));
            unknown.extend(empty.map(|pattern| return format!("the item `{pattern}`")));
        }
        return unknown;
    }
}

/// Read the icons a map uses from the game at `install_root`. One the game does not
/// have is left out, and a small one that the package has drawn anew is that drawing.
pub fn read_icons(spec: &IconsSpec, codecs: &CodecSet, install_root: &Path) -> Result<Icons, AppError>
{
    let names: Vec<&str> = spec.names().into_iter().collect();
    let icons = codecs.map_icons(&spec.codec, install_root, Some(&names))?;
    let icons = icons.ok_or_else(|| return AppError::Usage(format!("codec `{}` gives none for this install", spec.codec)))?;
    return Ok(spec.drawn_anew(icons));
}

/// What to tell about the icons that the package names and the game does not have.
pub(super) fn missing_icons(spec: &IconsSpec, icons: &Icons) -> Option<String>
{
    let missing: Vec<&str> = spec.names().into_iter().filter(|name| return !icons.contains_key(*name)).collect();
    return (!missing.is_empty()).then(|| return format!("Icons this game does not have: {}", missing.join(", ")));
}

#[cfg(test)]
mod tests;
