//! The archives this game keeps its files in: RAGE packages (`.rpf`).

use sa_mod_manager_wasm_codec_guest::archive_format::{self, ArchiveFormat};
use sa_mod_manager_rage_package::{is_rage_package, list_rage_package, plan_rage_package_edits};
use serde_json::Value;

const FORMATS: &[ArchiveFormat] = &[ArchiveFormat {
    recognises: is_rage_package,
    list: |archive| return list_rage_package(&mut archive.reader),
    plan: |archive, edits| return plan_rage_package_edits(&mut archive.reader, edits),
    remove: None,
}];

pub(super) fn answer(request: &Value) -> Value
{
    return archive_format::answer(request, FORMATS);
}
