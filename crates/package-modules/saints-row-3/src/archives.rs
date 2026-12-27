//! The archives this game keeps its files in: packfiles (`.vpp_pc`).

use sa_mod_manager_wasm_codec_guest::archive_format::{self, ArchiveFormat};
use sa_mod_manager_volition_codecs::packfile_rewrite::{is_packfile, list_packfile, plan_packfile_edits};
use serde_json::Value;

const FORMATS: &[ArchiveFormat] = &[ArchiveFormat {
    recognises: is_packfile,
    list: |archive| return list_packfile(&mut archive.reader),
    plan: |archive, edits| return plan_packfile_edits(&mut archive.reader, edits),
    remove: None,
}];

pub(super) fn answer(request: &Value) -> Value
{
    return archive_format::answer(request, FORMATS);
}
