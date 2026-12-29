//! Where to eat, drink, play and buy: the places that the game itself marks on its map,
//! and that no checklist has.
//! Sources and checks: `docs/formats/gta-iv-save.md`, "Places in the city".

use std::collections::BTreeSet;

use crate::{CodecError, FileSource};

use super::item_places::{ItemPlaces, Told};
use super::scripts::Scripts;
use super::world_tables::{MapIcon, WorldTables};

/// Each icon with the id of its kind and what one such place is called.
const KINDS: [(MapIcon, &str, &str); 22] = [
    (MapIcon::Bowling, "bowling", "Bowling alley"),
    (MapIcon::Pool, "pool", "Pool"),
    (MapIcon::Darts, "darts", "Darts"),
    (MapIcon::AirHockey, "air-hockey", "Air hockey"),
    (MapIcon::ArmWrestling, "arm-wrestling", "Arm wrestling"),
    (MapIcon::Golf, "golf", "Golf"),
    (MapIcon::CageFight, "cage-fight", "Cage fights"),
    (MapIcon::Bar, "bar", "Bar"),
    (MapIcon::Club, "club", "Club"),
    (MapIcon::ClubOfTheStory, "club", "Maisonette 9"),
    (MapIcon::StripClub, "strip-club", "Strip club"),
    (MapIcon::Comedy, "show", "Comedy club"),
    (MapIcon::Cabaret, "show", "Cabaret"),
    (MapIcon::HelicopterTours, "helicopter-tours", "Helicopter tours"),
    (MapIcon::InternetCafe, "internet-cafe", "Internet café"),
    (MapIcon::BurgerShot, "burger-shot", "Burger Shot"),
    (MapIcon::CluckinBell, "cluckin-bell", "Cluckin' Bell"),
    (MapIcon::Diner, "restaurant", "Restaurant"),
    (MapIcon::GunShop, "gun-shop", "Gun shop"),
    (MapIcon::SprayShop, "spray-shop", "Pay 'n' Spray"),
    (MapIcon::CarWash, "car-wash", "Car wash"),
    (MapIcon::FireStation, "fire-station", "Fire station"),
];

/// The clothes shops share an icon and differ by the number of the shop, which goes up in
/// this order in every edition.
const CLOTHES: [(&str, &str); 3] = [("russian-shop", "Russian Shop"), ("modo", "Modo"), ("perseus", "Perseus")];

/// Every place that the edition marks on its map, under its kind.
///
/// # Errors
///
/// When its scripts cannot be read, or mark no place.
pub fn city_places<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let tables = WorldTables::read(scripts)?;
    let clothes = tables.all_with(MapIcon::Clothes);
    let shops: BTreeSet<i32> = clothes.iter().map(|place| return place.shop).collect();
    let mut told = Vec::new();
    for ((kind, name), shop) in CLOTHES.into_iter().zip(shops)
    {
        let own = clothes.iter().filter(|place| return place.shop == shop);
        told.extend(own.map(|place| return Told { kind, place: place.place, height: place.height, name: name.into(), note: None }));
    }
    for (icon, kind, name) in KINDS
    {
        told.extend(tables.all_with(icon).into_iter().map(|place| return Told { kind, place: place.place, height: place.height, name: name.into(), note: None }));
    }
    if told.is_empty()
    {
        return Err(CodecError::new("the game's scripts mark no place on the map"));
    }
    return Ok(ItemPlaces::Told(told));
}
