//! GTA San Andreas save file codecs: read-only inspection, metadata extraction
//! and bounded derived editing.

pub mod editor;
pub mod inspect;

mod error;
mod prelude;

pub use self::error::{SaveContext, SaveError};
pub use self::editor::{
    CopyReport, EditChange, EditReport, FieldEntry, FieldKind, PresetInfo, ResolvedField,
    SaSaveDump, SaSaveFile, SaveBlock, copy_state, dump_save, edit_save, enumerate, list_fields, preset_edits,
    preset_list, read_save, resolve, sample_save_for_editing, sample_save_with_districts,
};
pub use self::editor::copy::copy_state_bytes;
pub use self::inspect::{
    SaSaveDocument, SaSaveEditReport, SaSaveInfo, SaveMetadata, inspect_save_file,
    inspect_save_file_bytes, inspect_save_metadata, inspect_save_metadata_bytes,
    open_save_document, open_save_document_bytes, sample_save_bytes, sample_save_completed,
};

/// Apply address edits to parsed save bytes, refreshing the checksum.
pub fn edit_save_bytes(
    save: &mut SaSaveFile,
    edits: &[(String, String)],
) -> Result<Vec<EditChange>, AppError>
{
    return self::editor::edit::apply_edits(save, edits);
}

use self::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod test_support
{
    /// Unwrap a fixture value or fail the test with the fixture context.
    pub trait FixtureValue<Unwrapped>
    {
        fn fixture(self, what: &str) -> Unwrapped;
    }

    impl<Unwrapped, Failure: std::fmt::Debug> FixtureValue<Unwrapped>
        for Result<Unwrapped, Failure>
    {
        fn fixture(self, what: &str) -> Unwrapped
        {
            return match self
            {
                Ok(value) => value,
                Err(err) => panic!("{what}: {err:?}"),
            };
        }
    }

    impl<Unwrapped> FixtureValue<Unwrapped> for Option<Unwrapped>
    {
        fn fixture(self, what: &str) -> Unwrapped
        {
            return match self
            {
                Some(value) => value,
                None => panic!("{what}"),
            };
        }
    }
}

/// SHA-256 of a file, formatted as `sha256:<lowercase hex>`.
pub(crate) fn sha256_file(path: &Path) -> Result<String, AppError>
{
    return sa_mod_manager_content_identity::sha256_file(path)
        .with_context(|| format!("hash {}", path.display()));
}

pub(crate) fn unix_now() -> u64
{
    return SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

/// Resolve a relative path as the absolute one it names from the working
/// folder; an absolute path is kept exactly as given.
pub(crate) fn absolute_path(path: PathBuf) -> PathBuf
{
    if path.is_absolute() || path.as_os_str().is_empty()
    {
        return path;
    }
    return std::path::absolute(&path).unwrap_or(path);
}
