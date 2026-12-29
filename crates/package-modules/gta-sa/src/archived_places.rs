//! Places that are read from the game's archives as well as from its files: the
//! vehicles of the jobs and others that are parked, the houses that can be broken into, and what there is to do.

use sa_mod_manager_gta_sa_codec::{
    ACTIVITY_CODEC, ArchivedSources, BURGLARY_HOUSE_CODEC, CodecError, MAIN_ARCHIVE, MarkerPositions, PARKED_VEHICLE_CODEC,
    VEHICLE_JOB_CODEC, activity_positions, activity_sources, burglary_house_positions, burglary_house_sources,
    parked_vehicle_positions, parked_vehicle_sources, vehicle_job_positions, vehicle_job_sources,
};
use sa_mod_manager_wasm_codec_guest::answers::files_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{read_range_exact, read_relative_file};
use serde_json::{Value, json};

use crate::positions::listed;

type ReadFile<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;
type ReadArchive<'a> = &'a dyn Fn(u64, usize) -> Option<Vec<u8>>;
type Read<Found> = fn(ReadFile<'_>, ReadArchive<'_>) -> Result<Found, CodecError>;

/// How one of these codecs answers.
pub(crate) struct ArchivedPlaces
{
    codec: &'static str,
    sources: Read<ArchivedSources>,
    positions: Read<MarkerPositions>,
}

const CODECS: [ArchivedPlaces; 4] = [
    ArchivedPlaces { codec: PARKED_VEHICLE_CODEC, sources: parked_vehicle_sources, positions: parked_vehicle_positions },
    ArchivedPlaces { codec: VEHICLE_JOB_CODEC, sources: vehicle_job_sources, positions: vehicle_job_positions },
    ArchivedPlaces { codec: BURGLARY_HOUSE_CODEC, sources: burglary_house_sources, positions: burglary_house_positions },
    ArchivedPlaces {
        codec: ACTIVITY_CODEC,
        sources: |read, _| return activity_sources(read, &read_range_exact),
        positions: |read, _| return activity_positions(read, &read_range_exact),
    },
];

/// The codec with this id; `None` for one that needs no archive.
pub(crate) fn archived_places(codec_id: &str) -> Option<&'static ArchivedPlaces>
{
    return CODECS.iter().find(|places| return places.codec == codec_id);
}

impl ArchivedPlaces
{
    /// Identity of the files, and of what is taken from the archive: hashing all of
    /// the archive would take far longer than reading that.
    pub(crate) fn source_identity(&self) -> Value
    {
        let sources = (self.sources)(&read_relative_file, &read_archive).unwrap_or_else(|reason| refuse(reason));
        let files = files_identity(&sources.files).to_string();
        let everything = [files.as_bytes(), sources.archived.as_slice()].concat();
        return json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&everything) });
    }

    pub(crate) fn marker_positions(&self) -> Value
    {
        return listed((self.positions)(&read_relative_file, &read_archive).unwrap_or_else(|reason| refuse(reason)));
    }
}

fn read_archive(offset: u64, length: usize) -> Option<Vec<u8>>
{
    return read_range_exact(MAIN_ARCHIVE, offset, length);
}
