//! The Save Editor window's state: the save loaded for browsing, the rows shown after filtering, and the edits staged until the owner applies them.

use super::{BTreeMap, PathBuf, SaSaveFile, FieldKind};

/// The Save Editor window: the save currently loaded for browsing, the visible
/// rows after filtering, and the edits staged until the owner applies them.
#[derive(Default)]
pub(in crate::ui) struct SaveEditorState
{
    pub(in crate::ui) open: bool,
    pub(in crate::ui) path_input: String,
    pub(in crate::ui) loaded: Option<SaveEditorLoaded>,
    pub(in crate::ui) search: String,
    pub(in crate::ui) block_filter: Option<usize>,
    pub(in crate::ui) filtered: Vec<usize>,
    pub(in crate::ui) filter_signature: String,
    pub(in crate::ui) edits: BTreeMap<String, String>,
    pub(in crate::ui) new_address: String,
    pub(in crate::ui) new_value: String,
    pub(in crate::ui) output_input: String,
    pub(in crate::ui) preset_choice: usize,
    pub(in crate::ui) message: Option<String>,
    pub(in crate::ui) error: Option<String>,
}

/// One opened save in the Save Editor: its bytes, typed field rows, original
/// values for diffing, and the parser's summary and notes.
pub(in crate::ui) struct SaveEditorLoaded
{
    pub(in crate::ui) path: PathBuf,
    pub(in crate::ui) save: SaSaveFile,
    pub(in crate::ui) rows: Vec<SaveEditorRow>,
    pub(in crate::ui) originals: BTreeMap<String, String>,
    pub(in crate::ui) summary: String,
    pub(in crate::ui) notes: Vec<String>,
}

/// One addressable field row in the Save Editor.
#[derive(Clone)]
pub(in crate::ui) struct SaveEditorRow
{
    pub(in crate::ui) address: String,
    pub(in crate::ui) value: String,
    pub(in crate::ui) block: usize,
    pub(in crate::ui) kind: FieldKind,
}
