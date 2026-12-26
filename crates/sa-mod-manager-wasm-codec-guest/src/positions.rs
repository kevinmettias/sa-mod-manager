//! Marker positions: which reader answers each `*-positions` codec.
//!
//! A codec that finds nothing refuses with the reason. An empty answer would
//! leave a checklist without places on the map and nobody would know why.

use serde_json::{Value, json};

use super::failure::refuse;
use super::{
    GuestFileSource, contained_file_sha256, read_effective_file, read_relative_file,
    unknown_operation,
};
use sa_mod_manager_rage_codecs::{CodecError, gta_iv};
use sa_mod_manager_volition_codecs::saints_row_2::{Navpoint, PLACEMENT_FILES, PlacementFile};

const CODEC_SUFFIX: &str = "-positions";

type GtaIvReader = fn(&GuestFileSource) -> Result<Vec<[f64; 2]>, CodecError>;

const GTA_IV_READERS: [(&str, GtaIvReader); 3] = [
    ("gta-iv.stunt-jump-positions", gta_iv::stunt_jump_positions::<GuestFileSource>),
    ("gta-iv.pigeon-positions", gta_iv::pigeon_positions::<GuestFileSource>),
    ("gta-iv.most-wanted-positions", gta_iv::most_wanted_positions::<GuestFileSource>),
];

enum Operation
{
    Identity,
    Positions,
}

/// Answer a position codec's operation; `None` when the id is not a position
/// codec of a game this module knows.
pub(super) fn handle(codec_id: &str, operation: &str) -> Option<Value>
{
    let (namespace, name) = codec_id.split_once('.')?;
    if !name.ends_with(CODEC_SUFFIX)
    {
        return None;
    }
    let answer = match namespace
    {
        "gta-sa" => gta_sa,
        "gta-iv" => gta_iv,
        "saints-row-2" => saints_row_2,
        _ => return None,
    };
    let operation = match operation
    {
        "source_identity" => Operation::Identity,
        "marker_positions" => Operation::Positions,
        _ => unknown_operation(codec_id, operation),
    };
    return Some(answer(codec_id, &operation));
}

fn gta_sa(codec_id: &str, operation: &Operation) -> Value
{
    let read = |path: &str| return read_relative_file(path);
    return match operation
    {
        Operation::Identity =>
        {
            let sources = sa_mod_manager_gta_sa_codec::position_sources(codec_id, &read)
                .unwrap_or_else(|reason| refuse(reason));
            files_identity(&sources)
        }
        Operation::Positions =>
        {
            let positions = sa_mod_manager_gta_sa_codec::marker_positions(codec_id, &read)
                .unwrap_or_else(|reason| refuse(reason));
            json!({ "positions": positions })
        }
    };
}

fn gta_iv(codec_id: &str, operation: &Operation) -> Value
{
    let Some((_, read)) = GTA_IV_READERS.iter().find(|(id, _)| return *id == codec_id) else
    {
        unknown_positions(codec_id, GTA_IV_READERS.map(|(id, _)| return id).as_slice());
    };
    return match operation
    {
        Operation::Identity =>
        {
            let source = gta_iv::position_source(&GuestFileSource)
                .unwrap_or_else(|reason| refuse(reason));
            files_identity(&[source])
        }
        Operation::Positions =>
        {
            let positions = read(&GuestFileSource).unwrap_or_else(|reason| refuse(reason));
            json!({ "positions": positions })
        }
    };
}

fn saints_row_2(codec_id: &str, operation: &Operation) -> Value
{
    let Some(source) = PLACEMENT_FILES.iter().find(|source| return source.codec_id == codec_id)
    else
    {
        let known = PLACEMENT_FILES.map(|source| return source.codec_id);
        unknown_positions(codec_id, known.as_slice());
    };
    let bytes = read_effective_file(source.file);
    return match operation
    {
        Operation::Identity =>
        {
            json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&bytes) })
        }
        Operation::Positions => named_positions(source, &source.parse(&bytes)),
    };
}

/// The places with their names, which are the checklist's item ids. A mod can
/// then add or leave out an entry without moving the others.
fn named_positions(source: &PlacementFile, places: &[Navpoint]) -> Value
{
    if places.is_empty()
    {
        refuse(format!(
            "`{}` has no `{}` entry whose name starts with `{}`",
            source.file, source.entry, source.prefix
        ));
    }
    let positions: Vec<[f64; 2]> = places.iter().map(|place| return place.position).collect();
    let ids: Vec<&str> = places.iter().map(|place| return place.name.as_str()).collect();
    return json!({ "positions": positions, "ids": ids });
}

fn unknown_positions(codec_id: &str, known: &[&str]) -> !
{
    refuse(format!(
        "codec `{codec_id}` names no collectible; the known ones are {}",
        known.join(", ")
    ));
}

/// Identity of the files a codec reads: the one file's hash, or the hash of all
/// their hashes.
fn files_identity(paths: &[String]) -> Value
{
    let hashes: Vec<String> = paths
        .iter()
        .map(|path| {
            return contained_file_sha256(path).unwrap_or_else(|| {
                refuse(format!("the game folder has no readable `{path}`"))
            });
        })
        .collect();
    let identity = match hashes.as_slice()
    {
        [only] => only.clone(),
        _ => sa_mod_manager_content_identity::sha256_bytes(hashes.join(" ").as_bytes()),
    };
    return json!({ "identity": identity });
}
