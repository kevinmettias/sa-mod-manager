//! Where the checklist's items are in the game's world, by the game's own files.

use crate::save_layout::AnnotatedLayout;
use crate::world_map::{ChecklistPlaces, PlaceNumbers, PlayerPlace};
use super::schema::ProgressLayout;

/// Where an item is in the game's world.
#[derive(Clone, Debug, PartialEq)]
pub struct KnownPlace
{
    /// The district, by the name the game shows.
    pub area: Option<String>,
    /// The city or county that the district is a part of.
    pub region: Option<String>,
    /// How far it is from where the player is.
    pub distance: Option<f64>,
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
                    marker.begin_near(&players);
                    let distance = distance_to_nearest(&players, marker.world?);
                    return Some(KnownPlace { area: marker.area, region: marker.region, distance });
                })
                .collect();
        };
        return Self { places: progress.categories.iter().map(of_category).collect(), players };
    }
}

fn distance_to_nearest(players: &[PlayerPlace], [x, y]: [f64; 2]) -> Option<f64>
{
    return players
        .iter()
        .map(|player| {
            let [across, along] = player.world;
            return (x - across).hypot(y - along);
        })
        .min_by(f64::total_cmp);
}
