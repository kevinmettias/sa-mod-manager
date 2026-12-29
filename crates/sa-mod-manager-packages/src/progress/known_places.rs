//! Where the checklist's items are in the game's world, by the game's own files.

use crate::save_layout::AnnotatedLayout;
use crate::world_map::{ChecklistPlaces, PlaceNumbers, PlayerPlace, district_in_words, nearest_player};
use super::schema::ProgressLayout;
use std::borrow::Cow;

/// Where an item is in the game's world.
#[derive(Clone, Debug, PartialEq)]
pub struct KnownPlace
{
    /// The district, by the name the game shows.
    pub area: Option<String>,
    /// The city or county that the district is a part of.
    pub region: Option<String>,
    /// The district beside it, where it lies outside every one.
    pub beside: Option<String>,
    /// How far it is from where the player is, or the nearest of those who can do it.
    pub distance: Option<f64>,
    /// Who that is, when it is not the one the game was saved with.
    pub near: Option<String>,
}

impl KnownPlace
{
    /// The district it is in, or the one beside it.
    #[must_use]
    pub fn district(&self) -> Option<&str>
    {
        return self.area.as_deref().or(self.beside.as_deref());
    }

    /// The same as it reads behind a name: `near Union Square` for what lies beside it.
    #[must_use]
    pub fn district_in_words(&self) -> Option<Cow<'_, str>>
    {
        return district_in_words(self.area.as_deref(), self.beside.as_deref());
    }
}

/// The items of a checklist where the game's files put them.
#[derive(Clone, Debug, Default)]
pub struct PlacedItems
{
    /// Category by category, one entry for each item.
    pub places: Vec<Vec<Option<KnownPlace>>>,
    /// Where that is: in the running game, or else where the save goes on.
    pub players: Vec<PlayerPlace>,
}

impl PlacedItems
{
    /// `live` is where the player is in a game that runs. The save says something else
    /// by then.
    pub fn of(places: &ChecklistPlaces, progress: &ProgressLayout, annotated: &AnnotatedLayout, live: Option<[f64; 2]>) -> Self
    {
        let players = match live
        {
            Some(world) => vec![PlayerPlace { name: None, world, area: None, is_start: false, is_home: false, is_played: true, is_live: true }],
            None => places.players(progress, annotated),
        };
        let by_item = places.by_item();
        let steps = progress.item_steps(annotated);
        let of_category = |category: &super::schema::ProgressCategory| {
            return category
                .items
                .iter()
                .map(|item| {
                    let mut marker = (*by_item.get(&(category.id.as_str(), item.id.as_str()))?).clone();
                    // The places may have been read with an earlier save.
                    marker.go_to_its_place(PlaceNumbers { steps: &steps, annotated });
                    let who_can = progress.story.as_ref().map(|story| return story.who_can(&category.id, &item.id)).unwrap_or_default();
                    marker.characters = who_can.into_iter().map(str::to_string).collect();
                    marker.begin_near(&players);
                    let (nearest, distance) = nearest_player(&players, &marker.characters, marker.world?).unzip();
                    let near = nearest.and_then(PlayerPlace::name_of_other).map(str::to_string);
                    return Some(KnownPlace { area: marker.area, region: marker.region, beside: marker.beside, distance, near });
                })
                .collect();
        };
        return Self { places: progress.categories.iter().map(of_category).collect(), players };
    }
}
