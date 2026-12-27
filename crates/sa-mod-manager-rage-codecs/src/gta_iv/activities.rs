//! Where minigames are played and where friends can be taken.
//!
//! Most can be done at several places. The item gets the first of them, which
//! is open from the start of the game or early in it.

use crate::{CodecError, FileSource};
use crate::script::Operand;

use super::item_places::{ItemPlaces, all_at, named};
use super::script_places::{Point, constant_point};
use super::scripts::Scripts;
use super::world_tables::{MapIcon, WorldTables};

const DINERS: &[MapIcon] = &[MapIcon::BurgerShot, MapIcon::CluckinBell, MapIcon::Diner];
const SHOWS: &[MapIcon] = &[MapIcon::Cabaret, MapIcon::Comedy];
/// `GET_INTERIOR_AT_COORDS`: a position, then where to keep the interior.
const INTERIOR_AT: u32 = 0x2921_6610;
const CLUB_SHIFTS: usize = 8;
/// In the order of their rows in the game's table of places.
const TRIATHLONS: [&str; 3] =
    ["tbogt-triathlon-boabo", "tbogt-triathlon-charge_island", "tbogt-triathlon-alderney"];

type Activities = &'static [(&'static str, &'static [MapIcon])];

const LOST_AND_DAMNED_MINIGAMES: Activities = &[
    ("tlad-pool", &[MapIcon::Pool]),
    ("tlad-darts", &[MapIcon::Darts]),
    ("tlad-air_hockey", &[MapIcon::AirHockey]),
    ("tlad-arm_wrestling", &[MapIcon::ArmWrestling]),
];

const GAY_TONY_MINIGAMES: Activities = &[
    ("tbogt-pool", &[MapIcon::Pool]),
    ("tbogt-darts", &[MapIcon::Darts]),
    ("tbogt-air_hockey", &[MapIcon::AirHockey]),
    ("tbogt-golf", &[MapIcon::Golf]),
    ("tbogt-champagne", &[MapIcon::Club]),
    ("tbogt-dancing", &[MapIcon::Club]),
    ("tbogt-cage_fighting", &[MapIcon::CageFight]),
];

const FRIENDS: Activities = &[
    ("friend-jacob-darts", &[MapIcon::Darts]),
    ("friend-jacob-drinking", &[MapIcon::Bar]),
    ("friend-jacob-eating", DINERS),
    ("friend-jacob-pool", &[MapIcon::Pool]),
    ("friend-jacob-show", SHOWS),
    ("friend-jacob-strip_club", &[MapIcon::StripClub]),
    ("friend-brucie-bowling", &[MapIcon::Bowling]),
    ("friend-brucie-drinking", &[MapIcon::Bar]),
    ("friend-brucie-eating", DINERS),
    ("friend-brucie-show", SHOWS),
    ("friend-brucie-strip_club", &[MapIcon::StripClub]),
    ("friend-packie-bowling", &[MapIcon::Bowling]),
    ("friend-packie-darts", &[MapIcon::Darts]),
    ("friend-packie-drinking", &[MapIcon::Bar]),
    ("friend-packie-pool", &[MapIcon::Pool]),
    ("friend-packie-show", SHOWS),
    ("friend-packie-strip_club", &[MapIcon::StripClub]),
];

const LOST_AND_DAMNED_FRIENDS: Activities = &[
    ("tlad-terry_and_clay-airhockey", &[MapIcon::AirHockey]),
    ("tlad-terry_and_clay-darts", &[MapIcon::Darts]),
    ("tlad-terry_and_clay-drinking", &[MapIcon::Bar]),
    ("tlad-terry_and_clay-eating", DINERS),
    ("tlad-terry_and_clay-pool", &[MapIcon::Pool]),
    ("tlad-terry_and_clay-show", SHOWS),
    ("tlad-terry_and_clay-strip_club", &[MapIcon::StripClub]),
];

const GAY_TONY_FRIENDS: Activities = &[
    ("tbogt-armando_and_henrique-airhockey", &[MapIcon::AirHockey]),
    ("tbogt-armando_and_henrique-darts", &[MapIcon::Darts]),
    ("tbogt-armando_and_henrique-drinking", &[MapIcon::Bar]),
    ("tbogt-armando_and_henrique-eating", DINERS),
    ("tbogt-armando_and_henrique-golf", &[MapIcon::Golf]),
    ("tbogt-armando_and_henrique-pool", &[MapIcon::Pool]),
    ("tbogt-armando_and_henrique-strip_club", &[MapIcon::StripClub]),
];

fn placed(tables: &WorldTables, activities: Activities) -> Vec<(&'static str, Option<Point>)>
{
    return activities.iter().map(|(id, icons)| return (*id, tables.first_with(icons))).collect();
}

pub fn minigames<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let tables = WorldTables::read(scripts)?;
    return named(
        "minigames",
        [
            ("pool", tables.first_with(&[MapIcon::Pool])),
            ("bowling", tables.first_with(&[MapIcon::Bowling])),
            ("darts", tables.first_with(&[MapIcon::Darts])),
            ("qub3d", arcade(scripts)),
        ],
    );
}

/// QUB3D has no icon. Its script knows the insides of the places it can be
/// played in; the machine stands in the last of them.
fn arcade<S: FileSource>(scripts: &Scripts<'_, S>) -> Option<Point>
{
    let script = scripts.script("puzzle.sco").ok()?;
    return script
        .native_calls(INTERIOR_AT)
        .filter_map(|(_, arguments): (_, &[Operand])| return constant_point(arguments))
        .last();
}

pub fn lost_and_damned_minigames<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return named("minigames", placed(&WorldTables::read(scripts)?, LOST_AND_DAMNED_MINIGAMES));
}

pub fn gay_tony_minigames<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return named("minigames", placed(&WorldTables::read(scripts)?, GAY_TONY_MINIGAMES));
}

pub fn friend_activities<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    let mut places = placed(&WorldTables::read(scripts)?, FRIENDS);
    places.push(("friend-brucie-boating", scripts.first_blip("boating.sco")));
    places.push(("friend-brucie-helicopter", scripts.first_blip("helicopter.sco")));
    return named("activities with friends", places);
}

pub fn lost_and_damned_friend_activities<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return named(
        "activities with friends",
        placed(&WorldTables::read(scripts)?, LOST_AND_DAMNED_FRIENDS),
    );
}

pub fn gay_tony_friend_activities<S: FileSource>(
    scripts: &Scripts<'_, S>,
) -> Result<ItemPlaces, CodecError>
{
    return named(
        "activities with friends",
        placed(&WorldTables::read(scripts)?, GAY_TONY_FRIENDS),
    );
}

/// All shifts start at the door of the club.
pub fn club_shifts<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    return all_at("tbogt_club_management", CLUB_SHIFTS, scripts.first_blip("clubsecurity.sco"));
}

/// The starts of the triathlons, in the order the game puts them on the map.
pub fn triathlons<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let starts = WorldTables::read(scripts)?.all_with(MapIcon::Triathlon);
    if starts.len() != TRIATHLONS.len()
    {
        return Err(CodecError::new(format!("the map has {} triathlons, not three", starts.len())));
    }
    return named("triathlons", TRIATHLONS.into_iter().zip(starts.into_iter().map(Some)));
}
