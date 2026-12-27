//! Where the vehicles of the jobs are found, read from the install's scripts and
//! map files and from its archive.

use sa_mod_manager_gta_sa_codec::{MAIN_ARCHIVE, vehicle_job_positions, vehicle_job_sources};
use sa_mod_manager_wasm_codec_guest::answers::files_identity;
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::{read_range_exact, read_relative_file};
use serde_json::{Value, json};

use crate::positions::listed;

fn read_archive(offset: u64, length: usize) -> Option<Vec<u8>>
{
    return read_range_exact(MAIN_ARCHIVE, offset, length);
}

/// Identity of the files, and of the parked cars in the archive: hashing all of
/// the archive would take far longer than reading them.
pub(crate) fn source_identity() -> Value
{
    let sources = vehicle_job_sources(&read_relative_file, &read_archive).unwrap_or_else(|reason| refuse(reason));
    let files = files_identity(&sources.files).to_string();
    let everything = [files.as_bytes(), sources.archived.as_slice()].concat();
    return json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&everything) });
}

pub(crate) fn marker_positions() -> Value
{
    let found = vehicle_job_positions(&read_relative_file, &read_archive).unwrap_or_else(|reason| refuse(reason));
    return listed(found);
}
