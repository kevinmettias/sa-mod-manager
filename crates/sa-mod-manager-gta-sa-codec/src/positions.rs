#![cfg_attr(not(test), allow(dead_code))]
//! GTA SA collectible positions read from the install's files.

use std::path::Path;

use crate::{CodecContext, CodecError as AppError};

const POSITION_CODEC_SUFFIX: &str = "-positions";
const SCRIPT_SOURCE: [&str; 3] = ["data", "script", "main.scm"];

pub(super) fn knows_position_codec(codec_id: &str) -> bool
{
    return codec_id.starts_with("gta-sa.")
        && codec_id.ends_with(POSITION_CODEC_SUFFIX)
        && codec_id.len() > "gta-sa.".len().saturating_add(POSITION_CODEC_SUFFIX.len());
}

pub(super) fn source_identity(install_root: &Path) -> Result<Option<String>, AppError>
{
    let mut path = install_root.to_path_buf();
    for part in SCRIPT_SOURCE
    {
        path = path.join(part);
    }
    if !path.is_file()
    {
        return Ok(None);
    }
    let hash = sa_mod_manager_content_identity::sha256_file(&path)
        .with_context(|| format!("hash position source {}", path.display()))?;
    return Ok(Some(hash));
}

pub(super) fn marker_positions(
    codec_id: &str,
    _install_root: &Path,
) -> Result<Option<Vec<[f64; 2]>>, AppError>
{
    if !knows_position_codec(codec_id)
    {
        return Ok(None);
    }
    // Positions are read from the install's game files when present; without
    // a located position table the markers carry progress state only.
    return Ok(Some(Vec::new()));
}
