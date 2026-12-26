//! The `detect_game_version` operation: which build the executable is.

use sa_mod_manager_wasm_codec_guest::host_files::read_relative_file;
use sa_mod_manager_wasm_codec_guest::request::text as request_text;
use serde_json::{Value, json};

pub(crate) fn detect_game_version(request: &Value) -> Value
{
    let path = request_text(request, "path");
    let version = read_relative_file(path)
        .map(|bytes| sa_mod_manager_gta_sa_version::detect_game_version_bytes(&bytes))
        .unwrap_or(sa_mod_manager_gta_sa_version::GameVersion::Unreadable);
    let variant = sa_mod_manager_gta_sa_version::sa_variant(version);
    let id = match version
    {
        sa_mod_manager_gta_sa_version::GameVersion::Us10 => "us10",
        sa_mod_manager_gta_sa_version::GameVersion::Eu10 => "eu10",
        sa_mod_manager_gta_sa_version::GameVersion::Eu11 => "eu11",
        sa_mod_manager_gta_sa_version::GameVersion::Steam => "steam",
        sa_mod_manager_gta_sa_version::GameVersion::Unrecognized => "unrecognized",
        sa_mod_manager_gta_sa_version::GameVersion::Unreadable => "unreadable",
    };
    return json!({
        "version": {
            "id": id,
            "display": version.to_string(),
            "supported": version.is_cleo_supported(),
        },
        "variant": {
            "id": variant.id,
            "numeric": variant.numeric,
            "display": variant.display,
        },
    });
}
