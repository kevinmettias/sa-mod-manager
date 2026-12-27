//! The Save Editor window's state: the save loaded for browsing, the rows shown after filtering, and the edits staged until the owner applies them.

use super::{BTreeMap, PathBuf, PresetInfo, SaSaveFile, SavePlace, FieldKind};
use crate::capabilities::progress::FieldItem;
use crate::capabilities::raw_view::RawView;

/// The Save Editor's two views: typed fields (editable) and raw bytes (read-only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum SaveEditorTab
{
    #[default]
    Fields,
    Raw,
}

/// The Save Editor window: the save currently loaded for browsing, the visible
/// rows after filtering, and the edits staged until the owner applies them.
#[derive(Default)]
pub(in crate::ui) struct SaveEditorState
{
    pub(in crate::ui) open: bool,
    pub(in crate::ui) tab: SaveEditorTab,
    pub(in crate::ui) path_input: String,
    pub(in crate::ui) loaded: Option<SaveEditorLoaded>,
    pub(in crate::ui) raw_search: String,
    pub(in crate::ui) raw_selected_field: Option<usize>,
    pub(in crate::ui) raw_selected_byte: Option<usize>,
    pub(in crate::ui) search: String,
    pub(in crate::ui) only_editable: bool,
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
    /// Where it was read from and an edit in place goes.
    pub(in crate::ui) place: SavePlace,
    /// The path that names it: for a save of a save set, where it lies while
    /// the set is played.
    pub(in crate::ui) path: PathBuf,
    pub(in crate::ui) save: Option<SaSaveFile>,
    /// The edits the save's codec offers by name; none in the package view.
    pub(in crate::ui) presets: Vec<PresetInfo>,
    pub(in crate::ui) package: Option<SaveEditorPackage>,
    pub(in crate::ui) rows: Vec<SaveEditorRow>,
    /// The save's blocks, or a package layout's field categories, by the number
    /// a row's `block` holds.
    pub(in crate::ui) groups: Vec<(usize, String)>,
    pub(in crate::ui) raw: RawView,
    /// The raw view's field tree, one line per node, so only the lines in sight
    /// are drawn.
    pub(in crate::ui) raw_tree: Vec<RawTreeLine>,
    pub(in crate::ui) originals: BTreeMap<String, String>,
    pub(in crate::ui) summary: String,
    pub(in crate::ui) notes: Vec<String>,
    pub(in crate::ui) regions: Vec<String>,
}

/// One line of the raw view's field tree.
pub(in crate::ui) struct RawTreeLine
{
    pub(in crate::ui) depth: usize,
    pub(in crate::ui) label: String,
    /// The annotated field this line shows; `None` for a heading.
    pub(in crate::ui) field: Option<usize>,
}

pub(in crate::ui) struct SaveEditorPackage
{
    pub(in crate::ui) route: crate::cli::saves::layout::SaveRoute,
    pub(in crate::ui) annotated: crate::capabilities::AnnotatedLayout,
    pub(in crate::ui) original: Vec<u8>,
}

/// One addressable field row in the Save Editor.
#[derive(Clone)]
pub(in crate::ui) struct SaveEditorRow
{
    pub(in crate::ui) address: String,
    pub(in crate::ui) value: String,
    pub(in crate::ui) block: usize,
    pub(in crate::ui) kind: FieldKind,
    /// What the field is, in a few words; empty when nobody described it.
    pub(in crate::ui) note: String,
    /// Type, place, confidence and source, shown on request.
    pub(in crate::ui) details: String,
    /// The checklist items the field holds.
    pub(in crate::ui) items: Vec<FieldItem>,
    pub(in crate::ui) editable: bool,
    pub(in crate::ui) text_input: bool,
}
