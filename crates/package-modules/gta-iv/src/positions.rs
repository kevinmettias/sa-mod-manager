//! Where the items of GTA IV's checklists are, read from the game's scripts.
//!
//! A codec that finds nothing refuses with the reason. An empty answer would
//! leave a checklist without places on the map and nobody would know why.

use sa_mod_manager_wasm_codec_guest::GameFolder;
use sa_mod_manager_wasm_codec_guest::answers::{files_identity, parts_identity};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_rage_codecs::CodecError;
use sa_mod_manager_rage_codecs::gta_iv::{
    self, Choice, Edition, ItemPlaces, Scripts, activities, cab_jobs, characters, city_places, city_things, odd_jobs, pickups,
    police_cars, script_positions, story_missions,
};
use sa_mod_manager_rage_codecs::FileSource;
use serde_json::{Value, json};

type Reader = fn(&Scripts<'_, GameFolder>) -> Result<ItemPlaces, CodecError>;

/// The one codec that reads the map's archives. No script says where police cars
/// are parked.
const POLICE_CARS_CODEC: &str = "gta-iv.vigilante-positions";

/// The codecs that read the map files of a story and not its scripts.
const CITY_THING_CODECS: [(&str, Edition); 3] = [
    ("gta-iv.city-thing-positions", Edition::Base),
    ("gta-iv.tlad-city-thing-positions", Edition::LostAndDamned),
    ("gta-iv.tbogt-city-thing-positions", Edition::BalladOfGayTony),
];

fn city_things_of(codec_id: &str) -> Option<Edition>
{
    return CITY_THING_CODECS.iter().find(|(id, _)| return *id == codec_id).map(|(_, edition)| return *edition);
}

/// What each codec reads, by its id between `gta-iv.` and `-positions`.
const BASE_READERS: &[(&str, Reader)] = &[
    ("story-mission", story_missions::story_missions),
    ("race", odd_jobs::races),
    ("minigame", activities::minigames),
    ("exotic-export", odd_jobs::exotic_exports),
    ("assassination", odd_jobs::assassinations),
    ("friend-activity", activities::friend_activities),
    ("random-character", characters::random_characters),
    ("random-character-met", characters::random_characters_met),
    ("girlfriend", characters::girlfriends),
    ("drug-delivery", odd_jobs::drug_deliveries),
    ("car-theft", odd_jobs::car_thefts),
    ("stunt-jump", script_positions::stunt_jumps),
    ("pigeon", script_positions::pigeons),
    ("most-wanted", script_positions::most_wanted),
    ("taxi-job", cab_jobs::cab_jobs),
    ("helicopter-tour", script_positions::helicopter_tours),
    ("bridge", script_positions::bridges),
    ("feat", activities::feats),
    ("pickup", pickups::pickups),
    ("city-place", city_places::city_places),
];

const LOST_AND_DAMNED_READERS: &[(&str, Reader)] = &[
    ("tlad-story-mission", story_missions::lost_and_damned_missions),
    ("tlad-bike-theft", odd_jobs::bike_thefts),
    ("tlad-dirty-laundry", odd_jobs::dirty_laundry),
    ("tlad-minigame", activities::lost_and_damned_minigames),
    ("tlad-friend-activity", activities::lost_and_damned_friend_activities),
    ("tlad-random-character", characters::lost_and_damned_characters),
    ("tlad-seagull", script_positions::seagulls),
    ("tlad-gang-war", odd_jobs::gang_wars),
    ("tlad-bike-race", odd_jobs::bike_races),
    ("tlad-stunt-jump", script_positions::stunt_jumps),
    ("tlad-helicopter-tour", script_positions::helicopter_tours),
    ("tlad-bridge", script_positions::bridges),
    ("tlad-feat", activities::lost_and_damned_feats),
    ("tlad-pickup", pickups::pickups),
    ("tlad-city-place", city_places::city_places),
];

const GAY_TONY_READERS: &[(&str, Reader)] = &[
    ("tbogt-story-mission", story_missions::gay_tony_missions),
    ("tbogt-full-score", story_missions::gay_tony_scores),
    ("tbogt-club-management", activities::club_shifts),
    ("tbogt-minigame", activities::gay_tony_minigames),
    ("tbogt-friend-activity", activities::gay_tony_friend_activities),
    ("tbogt-random-character", characters::gay_tony_characters),
    ("tbogt-seagull", script_positions::seagulls),
    ("tbogt-drug-war", odd_jobs::drug_wars),
    ("tbogt-triathlon", activities::triathlons),
    ("tbogt-base-jump", odd_jobs::base_jumps),
    ("tbogt-stunt-jump", script_positions::stunt_jumps),
    ("tbogt-helicopter-tour", script_positions::helicopter_tours),
    ("tbogt-bridge", script_positions::bridges),
    ("tbogt-feat", activities::gay_tony_feats),
    ("tbogt-booty-call", activities::booty_calls),
    ("tbogt-pickup", pickups::pickups),
    ("tbogt-city-place", city_places::city_places),
];

const EDITIONS: [(Edition, &[(&str, Reader)]); 3] = [
    (Edition::Base, BASE_READERS),
    (Edition::LostAndDamned, LOST_AND_DAMNED_READERS),
    (Edition::BalladOfGayTony, GAY_TONY_READERS),
];

fn reader(codec_id: &str) -> (Edition, Reader)
{
    let wanted = codec_id
        .strip_prefix("gta-iv.")
        .and_then(|rest| return rest.strip_suffix("-positions"))
        .unwrap_or(codec_id);
    for (edition, readers) in EDITIONS
    {
        if let Some((_, read)) = readers.iter().find(|(name, _)| return *name == wanted)
        {
            return (edition, *read);
        }
    }
    let known: Vec<String> = EDITIONS
        .iter()
        .flat_map(|(_, readers)| return readers.iter())
        .map(|(name, _)| return format!("gta-iv.{name}-positions"))
        .chain([POLICE_CARS_CODEC.to_string()])
        .chain(CITY_THING_CODECS.iter().map(|(id, _)| return (*id).to_string()))
        .collect();
    refuse(format!(
        "codec `{codec_id}` names no kind of place; the known ones are {}",
        known.join(", ")
    ));
}

pub(crate) fn source_identity(codec_id: &str) -> Value
{
    if codec_id == POLICE_CARS_CODEC
    {
        let telling = police_cars::police_car_sources(&GameFolder).unwrap_or_else(|reason| refuse(reason));
        let parts: Vec<&[u8]> = telling.iter().map(Vec::as_slice).collect();
        return parts_identity(&parts);
    }
    if let Some(edition) = city_things_of(codec_id)
    {
        // The archives take gigabytes, so only their lengths count.
        let files = city_things::city_thing_files(&GameFolder, edition).unwrap_or_else(|reason| refuse(reason));
        let lengths = files.archives.iter().map(|path| return GameFolder.file_len(path).unwrap_or_else(|reason| refuse(reason)));
        let lengths: Vec<u64> = lengths.flatten().collect();
        return json!({ "identity": format!("{} {lengths:?}", files_identity(&files.lists)) });
    }
    let (edition, _) = reader(codec_id);
    let source =
        gta_iv::position_source(&GameFolder, edition).unwrap_or_else(|reason| refuse(reason));
    return files_identity(&[source]);
}

pub(crate) fn marker_positions(codec_id: &str) -> Value
{
    if codec_id == POLICE_CARS_CODEC
    {
        return answer(police_cars::police_cars(&GameFolder).unwrap_or_else(|reason| refuse(reason)));
    }
    if let Some(edition) = city_things_of(codec_id)
    {
        return answer(city_things::city_things(&GameFolder, edition).unwrap_or_else(|reason| refuse(reason)));
    }
    let (edition, read) = reader(codec_id);
    let places = Scripts::open(&GameFolder, edition)
        .and_then(|scripts| return read(&scripts))
        .unwrap_or_else(|reason| refuse(reason));
    return answer(places);
}

fn answer(places: ItemPlaces) -> Value
{
    return match places
    {
        ItemPlaces::Listed(positions) => json!({ "positions": positions }),
        ItemPlaces::Raised(places) =>
        {
            let (positions, heights): (Vec<[f64; 2]>, Vec<Option<f64>>) = places.into_iter().unzip();
            json!({ "positions": positions, "heights": heights })
        }
        ItemPlaces::Spans(spans) =>
        {
            let (positions, ends): (Vec<[f64; 2]>, Vec<[f64; 2]>) = spans.into_iter().map(|span| return (span.start, span.end)).unzip();
            json!({ "positions": positions, "ends": ends })
        }
        ItemPlaces::Named(items) =>
        {
            let (ids, positions): (Vec<String>, Vec<[f64; 2]>) = items.into_iter().unzip();
            json!({ "positions": positions, "ids": ids })
        }
        ItemPlaces::Chosen(choices) => chosen(&choices),
        ItemPlaces::Told(told) => json!({
            "positions": told.iter().map(|spot| return spot.place).collect::<Vec<_>>(),
            "ids": told.iter().map(|spot| return spot.kind).collect::<Vec<_>>(),
            "heights": told.iter().map(|spot| return spot.height).collect::<Vec<_>>(),
            "names": told.iter().map(|spot| return spot.name.as_ref()).collect::<Vec<_>>(),
            "notes": told.iter().map(|spot| return spot.note.as_deref()).collect::<Vec<_>>(),
        }),
    };
}

/// Several places for one item, each with the number that the save chooses it by.
fn chosen(choices: &[Choice]) -> Value
{
    let mut answer = json!({
        "positions": choices.iter().map(|choice| return choice.place).collect::<Vec<_>>(),
        "ids": choices.iter().map(|choice| return choice.id.as_str()).collect::<Vec<_>>(),
        "choices": choices.iter().map(|choice| return choice.number).collect::<Vec<_>>(),
    });
    if choices.iter().any(|choice| return choice.end.is_some())
        && let Some(fields) = answer.as_object_mut()
    {
        let ends: Vec<Option<[f64; 2]>> = choices.iter().map(|choice| return choice.end).collect();
        fields.insert("ends".to_string(), json!(ends));
    }
    return answer;
}
