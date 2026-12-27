//! The Save Editor window's state: the save loaded for browsing, the rows shown after filtering, and the edits staged until the owner applies them.

use super::{BTreeMap, PathBuf, SaSaveFile, SavePlace, FieldKind};
use crate::capabilities::progress::FieldItem;
use crate::capabilities::raw_view::RawView;
use crate::capabilities::save_layout::{FittedPreset, Transfer};

mod comparison;
mod staged_edits;

pub(in crate::ui) use self::comparison::{ComparedSave, FieldDifference, SaveCandidate, SaveComparison};
pub(in crate::ui) use self::staged_edits::StagedEdits;

/// The Save Editor's views: typed fields to edit, the differences from another
/// save, and raw bytes to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum SaveEditorTab
{
    #[default]
    Fields,
    Compare,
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
    /// A save to open once the user has decided about the staged edits.
    pub(in crate::ui) waiting: Option<WaitingSave>,
    pub(in crate::ui) raw_search: String,
    pub(in crate::ui) raw_selected_field: Option<usize>,
    pub(in crate::ui) raw_selected_byte: Option<usize>,
    pub(in crate::ui) search: String,
    pub(in crate::ui) only_editable: bool,
    pub(in crate::ui) only_changed: bool,
    pub(in crate::ui) block_filter: Option<usize>,
    pub(in crate::ui) filtered: Vec<usize>,
    pub(in crate::ui) filter_signature: String,
    pub(in crate::ui) edits: StagedEdits,
    pub(in crate::ui) review: EditReview,
    pub(in crate::ui) comparison: SaveComparison,
    pub(in crate::ui) new_address: String,
    pub(in crate::ui) new_value: String,
    pub(in crate::ui) preset_choice: Option<usize>,
    pub(in crate::ui) message: Option<String>,
    pub(in crate::ui) error: Option<String>,
}

/// A save that was asked for while the open one has staged edits.
pub(in crate::ui) struct WaitingSave
{
    pub(in crate::ui) place: SavePlace,
    pub(in crate::ui) shown: PathBuf,
}

/// What there is to say about the staged edits, worked out once for each change.
#[derive(Default)]
pub(in crate::ui) struct EditReview
{
    /// The revision of the edits this is about.
    pub(in crate::ui) revision: Option<u64>,
    /// Why a field does not take its staged value, by address.
    pub(in crate::ui) problems: BTreeMap<String, String>,
    /// The edited fields whose meaning is documented, and not verified.
    pub(in crate::ui) unproven: Vec<String>,
}

/// One opened save in the Save Editor: its bytes, typed field rows, and the
/// parser's summary and notes.
pub(in crate::ui) struct SaveEditorLoaded
{
    /// Where it was read from and an edit in place goes.
    pub(in crate::ui) place: SavePlace,
    /// The path that names it: for a save of a save set, where it lies while
    /// the set is played.
    pub(in crate::ui) path: PathBuf,
    pub(in crate::ui) save: Option<SaSaveFile>,
    /// Who reads it: a package and its format.
    pub(in crate::ui) reader: String,
    /// The edits offered by name, also when the save itself has all of one.
    pub(in crate::ui) presets: Vec<FittedPreset>,
    pub(in crate::ui) package: Option<SaveEditorPackage>,
    pub(in crate::ui) rows: Vec<SaveEditorRow>,
    /// Where each address is in `rows`.
    pub(in crate::ui) positions: BTreeMap<String, usize>,
    /// The save's blocks, or a package layout's field categories, by the number
    /// a row's `block` holds.
    pub(in crate::ui) groups: Vec<(usize, String)>,
    pub(in crate::ui) raw: RawView,
    /// The raw view's field tree, one line per node, so only the lines in sight
    /// are drawn.
    pub(in crate::ui) raw_tree: Vec<RawTreeLine>,
    pub(in crate::ui) summary: String,
    /// Why less can be done with the save than its game allows.
    pub(in crate::ui) warning: Option<String>,
    pub(in crate::ui) notes: Vec<String>,
    pub(in crate::ui) regions: Vec<String>,
}

impl SaveEditorLoaded
{
    pub(in crate::ui) fn row(&self, address: &str) -> Option<&SaveEditorRow>
    {
        return self.positions.get(address).and_then(|index| return self.rows.get(*index));
    }

    pub(in crate::ui) fn add_row(&mut self, row: SaveEditorRow)
    {
        self.positions.insert(row.address.clone(), self.rows.len());
        self.rows.push(row);
    }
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
    /// The meaning of an editable field is documented, and not verified.
    pub(in crate::ui) is_unproven: bool,
    pub(in crate::ui) text_input: bool,
    /// The user typed the address in; the reader does not list it.
    pub(in crate::ui) is_added: bool,
    /// When the value means the same in another save.
    pub(in crate::ui) transfer: Transfer,
    /// The save holds a number that no edit may write: it stands for something
    /// else, such as "not recorded".
    pub(in crate::ui) is_out_of_bounds: bool,
}

impl SaveEditorRow
{
    /// A field of the built-in reader, of which nothing more is said.
    pub(in crate::ui) fn plain(address: String, value: String, block: usize, kind: FieldKind) -> Self
    {
        return Self {
            address,
            value,
            block,
            kind,
            note: String::new(),
            details: String::new(),
            items: Vec::new(),
            editable: true,
            is_unproven: false,
            text_input: false,
            is_added: false,
            transfer: Transfer::Free,
            is_out_of_bounds: false,
        };
    }
}
