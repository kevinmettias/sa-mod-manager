//! The barriers on the roads out of the open part of the map, read from the
//! install's archive.

use sa_mod_manager_gta_sa_codec::{MAIN_ARCHIVE, barrier_file, barrier_positions};
use sa_mod_manager_wasm_codec_guest::failure::refuse;
use sa_mod_manager_wasm_codec_guest::host_files::read_range_exact;
use serde_json::{Value, json};

fn read(offset: u64, length: usize) -> Option<Vec<u8>>
{
    return read_range_exact(MAIN_ARCHIVE, offset, length);
}

/// Identity of the placement file itself, not of the archive around it.
pub(crate) fn source_identity(codec_id: &str) -> Value
{
    let file = barrier_file(codec_id, &read).unwrap_or_else(|reason| refuse(reason));
    return json!({ "identity": sa_mod_manager_content_identity::sha256_bytes(&file) });
}

pub(crate) fn marker_positions(codec_id: &str) -> Value
{
    let positions = barrier_positions(codec_id, &read).unwrap_or_else(|reason| refuse(reason));
    return json!({ "positions": positions });
}
