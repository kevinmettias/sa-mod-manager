//! The Save Editor window's state: the save loaded for browsing, the rows shown after filtering, and the edits staged until the owner applies them.

use std::collections::BTreeSet;
use super::{BTreeMap, PathBuf, PluginSave, SavePlace, FieldKind};
use crate::workspace::save_editing::taking_back::WrittenEdit;
use crate::capabilities::progress::{FieldItem, ListedCategory};
use crate::capabilities::raw_view::RawView;
use crate::capabilities::save_sheet::SaveSheet;
use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::capabilities::save_layout::{FittedPreset, Transfer, plain_number};

mod comparison;
mod staged_edits;

pub(crate) use self::comparison::{ComparedSave, FieldDifference, SaveCandidate, SaveComparison};
pub(crate) use self::staged_edits::{HeldBack, StagedEdits};

/// The Save Editor's views: what a player looks for by name, every field, the
/// differences from another save, and raw bytes to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SaveEditorTab
{
    #[default]
    Named,
    Fields,
    Compare,
    Raw,
}

/// The Save Editor window: the save currently loaded for browsing, the visible
/// rows after filtering, and the edits staged until the owner applies them.
#[derive(Default)]
pub(crate) struct SaveEditorState
{
    pub(crate) open: bool,
    pub(crate) tab: SaveEditorTab,
    pub(crate) path_input: String,
    pub(crate) loaded: Option<SaveEditorLoaded>,
    /// The edit that made the loaded save, when the game has not saved since.
    pub(crate) last_edit: Option<WrittenEdit>,
    /// A save to open once the user has decided about the staged edits.
    pub(crate) waiting: Option<WaitingSave>,
    pub(crate) raw_search: String,
    pub(crate) raw_selected_field: Option<usize>,
    pub(crate) raw_selected_byte: Option<usize>,
    pub(crate) raw_sought: RawSought,
    /// What is looked for on the page with the names.
    pub(crate) named_search: String,
    pub(crate) search: String,
    pub(crate) only_editable: bool,
    pub(crate) only_changed: bool,
    pub(crate) block_filter: Option<usize>,
    pub(crate) filtered: Vec<usize>,
    pub(crate) filter_signature: String,
    pub(crate) edits: StagedEdits,
    pub(crate) review: EditReview,
    pub(crate) comparison: SaveComparison,
    pub(crate) new_address: String,
    pub(crate) new_value: String,
    pub(crate) preset_choice: Option<usize>,
    pub(crate) message: Option<String>,
    /// What there is to know of the last write, until the next one or until the
    /// user puts it away.
    pub(crate) write_report: Option<WriteReport>,
    pub(crate) error: Option<String>,
}

/// A write with something to know of it.
pub(crate) struct WriteReport
{
    pub(crate) summary: String,
    pub(crate) notes: Vec<String>,
}

/// Which list of the page with the bytes goes to what is chosen, in the frame
/// that comes.
#[derive(Clone, Copy, Default)]
pub(crate) struct RawSought
{
    pub(crate) fields: bool,
    pub(crate) bytes: bool,
}

impl SaveEditorState
{
    /// Keep what the user should know of a write in place of what was said of the
    /// one before.
    pub(crate) fn tell_of_write(&mut self, summary: String, notes: Vec<String>)
    {
        self.write_report = (!notes.is_empty()).then_some(WriteReport { summary, notes });
    }

    /// Turn to the bytes of the field at `address`. A field that no byte is known
    /// of leaves a message instead.
    pub(crate) fn show_in_bytes(&mut self, address: &str)
    {
        let fields = self.loaded.iter().flat_map(|loaded| return loaded.raw.annotated.fields.iter());
        let found = fields.enumerate().find(|(_, field)| return field.path == address).map(|(index, field)| return (index, field.offset));
        let Some((index, offset)) = found else
        {
            self.message = Some(format!("It is not known which bytes hold {address}"));
            return;
        };
        self.tab = SaveEditorTab::Raw;
        self.raw_search.clear();
        self.raw_selected_field = Some(index);
        self.raw_selected_byte = Some(offset);
        self.raw_sought = RawSought { fields: true, bytes: true };
    }
}

/// A save that was asked for while the open one has staged edits.
pub(crate) struct WaitingSave
{
    pub(crate) place: SavePlace,
    pub(crate) shown: PathBuf,
}

/// What there is to say about the staged edits, worked out once for each change.
#[derive(Default)]
pub(crate) struct EditReview
{
    /// The revision of the edits this is about.
    pub(crate) revision: Option<u64>,
    /// How many changes they are.
    pub(crate) count: usize,
    /// Why a field does not take its staged value, by address.
    pub(crate) problems: BTreeMap<String, String>,
    /// What these fields are called.
    pub(crate) refused: Vec<String>,
    /// The edited fields whose meaning is documented, and not verified, by what
    /// they are called.
    pub(crate) unproven: Vec<String>,
}

/// One opened save in the Save Editor: its bytes, typed field rows, and the
/// parser's summary and notes.
pub(crate) struct SaveEditorLoaded
{
    /// The game it was read for, which is the one that may not run while it is
    /// written.
    pub(crate) game_root: PathBuf,
    /// Where it was read from and an edit in place goes.
    pub(crate) place: SavePlace,
    /// The path that names it: for a save of a save set, where it lies while
    /// the set is played.
    pub(crate) path: PathBuf,
    pub(crate) save: Option<PluginSave>,
    /// Who reads it: a package and its format.
    pub(crate) reader: String,
    /// The edits offered by name, also when the save itself has all of one.
    pub(crate) presets: Vec<FittedPreset>,
    pub(crate) package: Option<SaveEditorPackage>,
    pub(crate) rows: Vec<SaveEditorRow>,
    /// The package that reads it, whichever reader lists its fields.
    pub(crate) package_id: String,
    /// What the package calls the fields a player looks for, as far as the save
    /// has them.
    pub(crate) sheet: SaveSheet,
    /// What there is on the checklist of the save, which is marked there and not here.
    pub(crate) checklist: Vec<ListedCategory>,
    /// When it was read.
    pub(crate) read_unix: u64,
    /// Where each address is in `rows`.
    pub(crate) positions: BTreeMap<String, usize>,
    /// The save's blocks, or a package layout's field categories, by the number
    /// a row's `block` holds.
    pub(crate) groups: Vec<(usize, String)>,
    pub(crate) raw: RawView,
    /// The raw view's field tree, one line per node, so only the lines in sight
    /// are drawn.
    pub(crate) raw_tree: Vec<RawTreeLine>,
    pub(crate) summary: String,
    /// Why less can be done with the save than its game allows.
    pub(crate) warning: Option<String>,
    pub(crate) notes: Vec<String>,
    pub(crate) regions: Vec<String>,
}

impl SaveEditorLoaded
{
    pub(crate) fn row(&self, address: &str) -> Option<&SaveEditorRow>
    {
        return self.positions.get(address).and_then(|index| return self.rows.get(*index));
    }

    /// The whole file it was read from.
    pub(crate) fn bytes(&self) -> Option<&[u8]>
    {
        return match (&self.package, &self.save)
        {
            (Some(package), _) => Some(&package.original),
            (None, Some(save)) => Some(&save.bytes),
            (None, None) => None,
        };
    }

    /// What a field is called: its address, when nobody gave it a name.
    pub(crate) fn called(&self, address: &str) -> String
    {
        return self.sheet.called(address).unwrap_or_else(|| return address.to_string());
    }

    /// How many changes these are to the user: fields that go along with each
    /// other are one.
    pub(crate) fn count<'e>(&self, addresses: impl Iterator<Item = &'e str>) -> usize
    {
        return addresses.map(|address| return self.called(address)).collect::<BTreeSet<_>>().len();
    }

    /// The fields the game keeps the same as the one at `address`.
    pub(crate) fn along(&self, address: &str) -> Vec<&SaveEditorRow>
    {
        return self.sheet.along(|known| return known == address).filter_map(|address| return self.row(address)).collect();
    }

    pub(crate) fn add_row(&mut self, row: SaveEditorRow)
    {
        self.positions.insert(row.address.clone(), self.rows.len());
        self.rows.push(row);
    }
}

/// One line of the raw view's field tree.
pub(crate) struct RawTreeLine
{
    pub(crate) depth: usize,
    pub(crate) label: String,
    /// The annotated field this line shows; `None` for a heading.
    pub(crate) field: Option<usize>,
}

pub(crate) struct SaveEditorPackage
{
    /// Tests write with it past the window. The window reads the package anew when
    /// it writes.
    #[cfg(test)]
    pub(crate) route: crate::workspace::save_editing::route::SaveRoute,
    pub(crate) annotated: crate::capabilities::AnnotatedLayout,
    pub(crate) original: Vec<u8>,
}

/// One addressable field row in the Save Editor.
#[derive(Clone)]
pub(crate) struct SaveEditorRow
{
    pub(crate) address: String,
    pub(crate) value: String,
    pub(crate) block: usize,
    pub(crate) kind: FieldKind,
    /// What the field is, in a few words; empty when nobody described it.
    pub(crate) note: String,
    /// Type, place, confidence and source, shown on request.
    pub(crate) details: String,
    /// The checklist items the field holds.
    pub(crate) items: Vec<FieldItem>,
    pub(crate) editable: bool,
    /// The meaning of an editable field is documented, and not verified.
    pub(crate) is_unproven: bool,
    pub(crate) text_input: bool,
    /// Neither a text nor yes or no.
    pub(crate) is_number: bool,
    /// A number without decimals.
    pub(crate) is_whole: bool,
    /// The user typed the address in; the reader does not list it.
    pub(crate) is_added: bool,
    /// When the value means the same in another save.
    pub(crate) transfer: Transfer,
    /// The save holds a number that no edit may write: it stands for something
    /// else, such as "not recorded".
    pub(crate) is_out_of_bounds: bool,
    /// The package opens the field for edits, but not in a save like this one.
    pub(crate) is_closed: bool,
    /// What the package's layout says of a field that a built-in reader lists,
    /// where it limits the value: the reader itself knows only the type.
    pub(crate) limited: Option<Box<AnnotatedField>>,
}

impl SaveEditorRow
{
    /// What is staged to have it hold `value`: nothing when the save has that. A number may
    /// be typed as it is shown, with a dollar sign and commas.
    pub(crate) fn staged(&self, value: &str) -> Option<String>
    {
        let value = if self.is_number { plain_number(value) } else { value.into() };
        return (value != self.value).then(|| return value.into_owned());
    }

    /// A field of the built-in reader, of which nothing more is said.
    pub(crate) fn plain(address: String, value: String, block: usize, kind: FieldKind) -> Self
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
            is_number: !matches!(kind, FieldKind::Text | FieldKind::Bool),
            is_whole: !matches!(kind, FieldKind::F32 | FieldKind::Text | FieldKind::Bool),
            is_added: false,
            transfer: Transfer::Free,
            is_out_of_bounds: false,
            is_closed: false,
            limited: None,
        };
    }
}
