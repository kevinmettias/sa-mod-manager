//! A preset document read from disk together with the text encoding it was stored in.

use crate::prelude::{
    AppError, MAX_CONTROL_FILE_BYTES, TextEncoding,
    read_text_any_encoding_capped,
};
use std::path::Path;
use super::{PresetEntry, parse_preset};

/// A configuration document plus the encoding it was stored in, so a mix can
/// be written back in the same code page instead of silently becoming UTF-8.
pub(crate) struct PresetDocument
{
    pub(crate) text: String,
    pub(crate) encoding: TextEncoding,
}

/// Read a preset/config document as text, decoding legacy Windows code pages
/// (ENB/ReShade presets are commonly cp1252) and stripping a UTF-8 BOM.
pub(crate) fn read_preset_document(path: &Path) -> Result<PresetDocument, AppError>
{
    let (text, encoding) = read_text_any_encoding_capped(path, MAX_CONTROL_FILE_BYTES)?;
    return Ok(PresetDocument { text, encoding });
}

pub(crate) fn inspect_preset(path: &Path) -> Result<Vec<PresetEntry>, AppError>
{
    let document = read_preset_document(path)?;
    return Ok(parse_preset(&document.text));
}
