//! Where the items of the checklist are, read from the install's own mission
//! script and map files. Sources and proof: `docs/formats/gta-sa-progress.md`,
//! "Positions".

mod activities;
mod archived_placements;
mod burglary;
mod entrances;
mod landmarks;
mod level;
mod parked_cars;
mod parked_vehicles;
mod pickups;
mod placed_objects;
mod races;
mod reward_vehicles;
mod script;
mod services;
mod shops;
mod starts;
mod vehicle_jobs;

use crate::CodecError;
pub use activities::{ACTIVITY_CODEC, activity_positions, activity_sources};
pub use burglary::{BURGLARY_HOUSE_CODEC, burglary_house_positions, burglary_house_sources};
use entrances::ENTRANCE_CODEC;
use level::{LEVEL_FILE, LevelFile};
pub(crate) use level::{ZONE_FILE, Zone, placement_rows, placement_sources, zones};
pub use parked_vehicles::{PARKED_VEHICLE_CODEC, parked_vehicle_positions, parked_vehicle_sources};
use pickups::PICKUP_CODEC;
use entrances::flat;
use script::{
    ADD_STUNT_JUMP, CREATE_HORSESHOE, CREATE_OYSTER, CREATE_SNAPSHOT, Command, Script,
};
use services::SERVICE_CODEC;
use starts::Strand;
pub use vehicle_jobs::{VEHICLE_JOB_CODEC, vehicle_job_positions, vehicle_job_sources};

const SCRIPT_FILE: &str = "data/script/main.scm";
/// The scripts the game loads when they are needed. The archive keeps them
/// uncompressed, so they are read like the main file.
const STREAMED_SCRIPTS: &str = "data/script/script.img";

/// Reads a whole install file by its path from the game folder; `None` when it
/// is missing or unreadable.
pub(crate) type ReadFile<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

/// The world positions behind one position codec.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkerPositions
{
    pub positions: Vec<[f64; 2]>,
    /// The checklist item at each position. Empty when the positions are in
    /// checklist order, because the game numbers the items and names none.
    pub ids: Vec<String>,
    /// How high each position lies, where the files say so. Empty when they never do.
    pub heights: Vec<Option<f64>>,
    /// Where the item at each position ends: the landing of a stunt jump. `None`
    /// for an item that ends where it begins. Empty when the items have no end.
    pub ends: Vec<Option<[f64; 2]>>,
    /// What the player calls each position. Empty when they have no names of their
    /// own.
    pub names: Vec<Option<String>>,
    /// What there is to know of each position. Empty when there is nothing.
    pub notes: Vec<Option<String>>,
}

/// What the places of a codec that reads the archive come from, to notice when it
/// changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchivedSources
{
    pub files: Vec<String>,
    /// What the codec takes from the game's archive. All of it is too much to read
    /// for that.
    pub archived: Vec<u8>,
}

/// One checklist item and its place.
#[derive(Clone, Debug, PartialEq)]
struct Marker
{
    id: String,
    place: [f64; 2],
}

impl Marker
{
    fn new(id: impl Into<String>, place: [f64; 2]) -> Self
    {
        return Self {
            id: id.into(),
            place,
        };
    }
}

/// A place that is no item of the checklist: something to do, a door, a pickup.
#[derive(Clone, Debug, PartialEq)]
struct Spot
{
    /// What it is one of.
    id: &'static str,
    place: [f64; 2],
    height: Option<f64>,
    end: Option<[f64; 2]>,
    name: Option<String>,
    note: Option<String>,
}

impl Spot
{
    fn new(id: &'static str, point: [f64; 3]) -> Self
    {
        return Self { height: height_of(point), ..Self::on_the_ground(id, flat(point)) };
    }

    /// One whose height is not known.
    const fn on_the_ground(id: &'static str, place: [f64; 2]) -> Self
    {
        return Self { id, place, height: None, end: None, name: None, note: None };
    }
}

/// The scripts give this height, or a lower one, to what the game is to put on the ground.
const ON_THE_GROUND: f64 = -99.0;

fn height_of([_, _, height]: [f64; 3]) -> Option<f64>
{
    return (height > ON_THE_GROUND).then_some(height);
}

fn listed_spots(spots: Vec<Spot>) -> MarkerPositions
{
    let mut listed = MarkerPositions::default();
    for spot in spots
    {
        listed.positions.push(spot.place);
        listed.heights.push(spot.height);
        listed.ids.push(spot.id.to_string());
        listed.ends.push(spot.end);
        listed.names.push(spot.name);
        listed.notes.push(spot.note);
    }
    return listed;
}

/// How the places of one checklist category are found.
enum Source
{
    /// Every call of a script command that creates one item, with the name of
    /// the items. The game numbers them in this order.
    Created(&'static Command, &'static str),
    /// The same for the stunt jumps, which have a landing as well.
    StuntJumps,
    GangTags,
    Starts(&'static [Strand]),
    /// The same with the scripts the game loads when they are needed.
    StreamedStarts(&'static [Strand]),
    Races,
    Gyms,
    ShootingRange,
    ExportBoard,
    Properties,
    Zones,
    Girlfriends,
    /// The vans that start the burglary job, with the garage each belongs to.
    Burglary,
    /// The vehicles that wait on the map from the moment an item is done.
    RewardVehicles,
    /// The doors of all buildings and interiors, in the order in which a save
    /// numbers them.
    Doors,
    /// The doors of the shops and the garages that tune cars, by the list of goods that
    /// each sells.
    Shops,
    /// The doors outside, each under what it is.
    Entrances,
    /// What lies on the map and comes back after it was taken.
    Pickups,
    /// Hospitals, police stations and the garages of the city.
    Services,
}

const CODECS: [(&str, Source); 30] = [
    ("gta-sa.tag-positions", Source::GangTags),
    ("gta-sa.snapshot-positions", Source::Created(&CREATE_SNAPSHOT, "snapshots")),
    ("gta-sa.horseshoe-positions", Source::Created(&CREATE_HORSESHOE, "horseshoes")),
    ("gta-sa.oyster-positions", Source::Created(&CREATE_OYSTER, "oysters")),
    ("gta-sa.stunt-jump-positions", Source::StuntJumps),
    ("gta-sa.los-santos-mission-positions", Source::Starts(starts::LOS_SANTOS)),
    ("gta-sa.badlands-mission-positions", Source::Starts(starts::BADLANDS)),
    ("gta-sa.san-fierro-mission-positions", Source::Starts(starts::SAN_FIERRO)),
    ("gta-sa.desert-mission-positions", Source::Starts(starts::DESERT)),
    ("gta-sa.las-venturas-mission-positions", Source::Starts(starts::LAS_VENTURAS)),
    ("gta-sa.return-mission-positions", Source::Starts(starts::RETURN)),
    ("gta-sa.race-positions", Source::Races),
    ("gta-sa.school-positions", Source::Starts(starts::SCHOOLS)),
    ("gta-sa.asset-positions", Source::StreamedStarts(starts::ASSETS)),
    ("gta-sa.challenge-positions", Source::Starts(starts::CHALLENGES)),
    ("gta-sa.gym-positions", Source::Gyms),
    ("gta-sa.shooting-range-positions", Source::ShootingRange),
    ("gta-sa.export-list-positions", Source::ExportBoard),
    ("gta-sa.property-positions", Source::Properties),
    ("gta-sa.territory-positions", Source::Zones),
    ("gta-sa.girlfriend-positions", Source::Girlfriends),
    ("gta-sa.school-medal-positions", Source::Starts(starts::SCHOOL_MEDALS)),
    ("gta-sa.triathlon-positions", Source::Starts(starts::TRIATHLONS)),
    ("gta-sa.burglary-positions", Source::Burglary),
    ("gta-sa.reward-vehicle-positions", Source::RewardVehicles),
    ("gta-sa.door-positions", Source::Doors),
    ("gta-sa.shop-positions", Source::Shops),
    (ENTRANCE_CODEC, Source::Entrances),
    (PICKUP_CODEC, Source::Pickups),
    (SERVICE_CODEC, Source::Services),
];

fn source(codec_id: &str) -> Result<&'static Source, CodecError>
{
    let known = CODECS.iter().find(|(id, _)| return *id == codec_id);
    let (_, source) = known.ok_or_else(|| {
        return CodecError::new(format!(
            "codec `{codec_id}` names no collectible or other item; the known ones are {}",
            CODECS.each_ref().map(|(id, _)| return *id).join(", ")
        ));
    })?;
    return Ok(source);
}

/// The world positions behind one position codec. Finding none is an error,
/// because the checklist has items to place.
pub fn marker_positions(codec_id: &str, read: ReadFile<'_>) -> Result<MarkerPositions, CodecError>
{
    let script = || return required(read, SCRIPT_FILE).map(Script::read);
    let markers = match source(codec_id)?
    {
        Source::Created(command, items) =>
        {
            let positions = created_positions(&script()?, command);
            if positions.is_empty()
            {
                return Err(creates_none(items));
            }
            return Ok(in_checklist_order(positions));
        }
        Source::StuntJumps => return stunt_jumps(&script()?),
        Source::GangTags => return level::tag_positions(read).map(in_checklist_order),
        Source::Doors => return level::door_positions(read).map(in_checklist_order),
        Source::Starts(strands) => starts::markers(&[script()?], strands),
        Source::StreamedStarts(strands) =>
        {
            let streamed = Script::read(required(read, STREAMED_SCRIPTS)?);
            starts::markers(&[script()?, streamed], strands)
        }
        Source::Races => races::markers(script()?),
        Source::Gyms => level::gyms(read)?,
        Source::ShootingRange => level::shooting_range(&script()?, read)?,
        Source::ExportBoard => landmarks::export_board(&script()?),
        Source::Properties => landmarks::properties(&script()?),
        Source::Zones => level::zone_markers(read)?,
        Source::Girlfriends => landmarks::girlfriends(&script()?),
        Source::RewardVehicles => reward_vehicles::markers(&script()?),
        Source::Shops => shops::markers(read)?,
        kind @ (Source::Entrances | Source::Pickups | Source::Services) =>
        {
            let spots = match kind
            {
                Source::Pickups => pickups::pickup_positions(read)?,
                Source::Services => services::service_positions(read)?,
                _ => entrances::entrance_positions(read)?,
            };
            return if spots.positions.is_empty() { Err(nothing_found(codec_id, read)?) } else { Ok(spots) };
        }
        Source::Burglary =>
        {
            let vans = burglary::starts(read)?;
            return if vans.positions.is_empty() { Err(nothing_found(codec_id, read)?) } else { Ok(vans) };
        }
    };
    if markers.is_empty()
    {
        return Err(nothing_found(codec_id, read)?);
    }
    return Ok(named(markers));
}

fn nothing_found(codec_id: &str, read: ReadFile<'_>) -> Result<CodecError, CodecError>
{
    let sources = quoted(&position_sources(codec_id, read)?);
    return Ok(CodecError::new(format!("codec `{codec_id}` finds none of its places in {sources}")));
}

fn named(markers: Vec<Marker>) -> MarkerPositions
{
    let (ids, positions) = markers.into_iter().map(|marker| return (marker.id, marker.place)).unzip();
    return MarkerPositions {
        positions,
        ids,
        ..MarkerPositions::default()
    };
}

fn in_checklist_order(points: Vec<[f64; 3]>) -> MarkerPositions
{
    return MarkerPositions {
        positions: points.iter().copied().map(flat).collect(),
        heights: points.into_iter().map(height_of).collect(),
        ..MarkerPositions::default()
    };
}

fn creates_none(items: &str) -> CodecError
{
    return CodecError::new(format!("`{SCRIPT_FILE}` creates no {items}"));
}

/// The first few files, by name.
fn quoted(files: &[String]) -> String
{
    const NAMED: usize = 3;
    let mut names: Vec<String> =
        files.iter().take(NAMED).map(|file| return format!("`{file}`")).collect();
    if files.len() > NAMED
    {
        names.push("the other map files".to_string());
    }
    return names.join(", ");
}

/// The install files the positions behind one codec come from.
pub fn position_sources(codec_id: &str, read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    let source = source(codec_id)?;
    if matches!(source, Source::Burglary)
    {
        return burglary::start_sources(read);
    }
    if matches!(source, Source::Entrances)
    {
        return entrances::entrance_sources(read);
    }
    if matches!(source, Source::Pickups)
    {
        return pickups::pickup_sources(read);
    }
    if matches!(source, Source::Services)
    {
        return services::service_sources(read);
    }
    let mut sources: Vec<String> = match source
    {
        Source::GangTags | Source::Gyms | Source::Doors => Vec::new(),
        Source::Zones => vec![ZONE_FILE.to_string()],
        Source::Shops => vec![shops::GOODS_FILE.to_string()],
        Source::StreamedStarts(_) => vec![SCRIPT_FILE.to_string(), STREAMED_SCRIPTS.to_string()],
        _ => vec![SCRIPT_FILE.to_string()],
    };
    if matches!(source, Source::GangTags | Source::Gyms | Source::ShootingRange | Source::Doors | Source::Shops)
    {
        let level = LevelFile::read(read)?;
        sources.push(LEVEL_FILE.to_string());
        if matches!(source, Source::GangTags)
        {
            sources.extend(level.definitions);
        }
        sources.extend(level.placements);
    }
    return Ok(sources);
}

pub(crate) fn required(read: ReadFile<'_>, path: &str) -> Result<Vec<u8>, CodecError>
{
    return read(path)
        .ok_or_else(|| return CodecError::new(format!("the game folder has no readable `{path}`")));
}

/// The place of every such call in the script, in script order.
fn created_positions(script: &Script, command: &Command) -> Vec<[f64; 3]>
{
    return script.calls(&[command]).iter().filter_map(|call| return script.point(call, 0)).collect();
}

/// The arguments of a stunt jump: the middle of the start box, half its size, and
/// the same of the landing box.
const JUMP_START: usize = 0;
const JUMP_LANDING: usize = 6;
const JUMP_LANDING_REACH: usize = 9;

/// Every stunt jump in script order, from the middle of the box it starts in to
/// the middle of the box the vehicle has to come down in. They have no height: that of
/// the boxes is in the air above the ramp.
fn stunt_jumps(script: &Script) -> Result<MarkerPositions, CodecError>
{
    let mut jumps = in_checklist_order(Vec::new());
    for call in script.calls(&[&ADD_STUNT_JUMP])
    {
        let (Some(start), Some(landing), Some(reach)) =
            (script.point(&call, JUMP_START), script.point(&call, JUMP_LANDING), script.point(&call, JUMP_LANDING_REACH))
        else
        {
            continue;
        };
        // One jump counts anywhere around its own start, so it leads nowhere.
        let ends_at_start = start
            .iter()
            .zip(landing)
            .zip(reach)
            .all(|((start, landing), reach)| return (start - landing).abs() <= reach);
        jumps.positions.push(flat(start));
        jumps.ends.push((!ends_at_start).then_some(flat(landing)));
    }
    if jumps.positions.is_empty()
    {
        return Err(creates_none("stunt jumps"));
    }
    return Ok(jumps);
}

#[cfg(test)]
mod tests;
