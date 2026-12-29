//! Where the items of the Saints Row 2 checklist are, read from the game's
//! placement files and tables.
//!
//! A codec that finds nothing refuses with the reason. An empty answer would
//! leave a checklist without places on the map and nobody would know why.

use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::volition::read_effective_file;
use sa_mod_manager_volition_codecs::saints_row_2::{
    CITY_FILE, CITY_PLACE_CODEC, CITY_PLACE_FILES, DIVERSION_CODEC, DIVERSION_FILES, HOOD_TABLE, Navpoint, PICKUPS, PLACEMENT_FILES, PlacementFile, START_PLACES,
    StartPlaces, TERRITORY_CODEC, city_places, diversion_places, territory_places,
};
use serde_json::{Value, json};

/// What one position codec reads.
#[derive(Clone, Copy)]
pub(crate) enum Places
{
    /// Collectibles: the entries of one placement file.
    Placed(&'static PlacementFile),
    /// Things to do, by where they start.
    Started(&'static StartPlaces),
    Territories,
    /// Diversions, by where the game puts what they need. One has several places.
    Diversions,
}

impl Places
{
    /// Where everything of the checklist stands that has a place of its own.
    pub(crate) fn of_all_items() -> impl Iterator<Item = Self>
    {
        return PLACEMENT_FILES.iter().map(Self::Placed).chain(START_PLACES.iter().map(Self::Started));
    }

    fn of(codec_id: &str) -> Self
    {
        if let Some(source) = PLACEMENT_FILES.iter().chain([&PICKUPS]).find(|source| return source.codec_id == codec_id)
        {
            return Self::Placed(source);
        }
        if let Some(source) = START_PLACES.iter().find(|source| return source.codec_id == codec_id)
        {
            return Self::Started(source);
        }
        if codec_id == TERRITORY_CODEC
        {
            return Self::Territories;
        }
        if codec_id == DIVERSION_CODEC
        {
            return Self::Diversions;
        }
        let known: Vec<&str> = PLACEMENT_FILES
            .iter()
            .map(|source| return source.codec_id)
            .chain(START_PLACES.iter().map(|source| return source.codec_id))
            .chain([TERRITORY_CODEC, DIVERSION_CODEC, PICKUPS.codec_id, CITY_PLACE_CODEC])
            .collect();
        refuse(format!("codec `{codec_id}` knows no places; the known ones are {}", known.join(", ")));
    }

    pub(crate) fn files(self) -> Vec<&'static str>
    {
        return match self
        {
            Self::Placed(source) => vec![source.file],
            Self::Started(source) =>
            {
                source.navpoints.iter().copied().chain(source.table.map(|table| return table.file)).collect()
            }
            Self::Territories => vec![CITY_FILE, HOOD_TABLE],
            Self::Diversions => DIVERSION_FILES.to_vec(),
        };
    }

    pub(crate) fn read(self) -> Vec<Navpoint>
    {
        return match self
        {
            Self::Placed(source) => source.parse(&read_effective_file(source.file)),
            Self::Started(source) =>
            {
                let table = source.table.map(|table| return read_effective_file(table.file));
                let navpoints: Vec<Vec<u8>> =
                    source.navpoints.iter().map(|file| return read_effective_file(file)).collect();
                source.parse(&navpoints, table.as_deref())
            }
            Self::Territories =>
            {
                territory_places(&read_effective_file(CITY_FILE), &read_effective_file(HOOD_TABLE))
            }
            Self::Diversions => diversion_places(read_effective_file),
        };
    }
}

pub(crate) fn source_identity(codec_id: &str) -> Value
{
    let mut bytes = Vec::new();
    let files = if codec_id == CITY_PLACE_CODEC { CITY_PLACE_FILES.to_vec() } else { Places::of(codec_id).files() };
    for file in files
    {
        bytes.extend(read_effective_file(file));
    }
    return json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&bytes) });
}

/// The places with their names, which are the checklist's item ids. A mod can
/// then add or leave out an entry without moving the others. A name that comes
/// again has further places for the same item, the best first.
pub(crate) fn marker_positions(codec_id: &str) -> Value
{
    if codec_id == CITY_PLACE_CODEC
    {
        return places_of_the_city();
    }
    let source = Places::of(codec_id);
    let places = source.read();
    if places.is_empty()
    {
        refuse(format!("codec `{codec_id}` found no place in `{}`", source.files().join("` and `")));
    }
    let positions: Vec<[f64; 2]> = places.iter().map(|place| return place.position).collect();
    let ids: Vec<&str> = places.iter().map(|place| return place.name.as_str()).collect();
    // The middle of a territory has the height of the floor of its hood, which may lie far
    // below the streets.
    let has_heights = match source
    {
        Places::Territories => false,
        Places::Placed(file) => !file.is_in_the_air,
        _ => true,
    };
    let heights: Vec<Option<f64>> = places.iter().map(|place| return has_heights.then_some(place.height)).collect();
    return json!({ "positions": positions, "ids": ids, "heights": heights });
}

/// What no checklist has, each with its kind for an id and with the name of the place.
fn places_of_the_city() -> Value
{
    let places = city_places(read_effective_file);
    if places.is_empty()
    {
        refuse(format!("codec `{CITY_PLACE_CODEC}` found no place in `{}`", CITY_PLACE_FILES.join("` and `")));
    }
    return json!({
        "positions": places.iter().map(|place| return place.position).collect::<Vec<_>>(),
        "ids": places.iter().map(|place| return place.kind).collect::<Vec<_>>(),
        "names": places.iter().map(|place| return place.name).collect::<Vec<_>>(),
    });
}
