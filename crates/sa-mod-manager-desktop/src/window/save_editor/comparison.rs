//! The save that the one in the Save Editor is compared with, and the fields
//! in which the two differ.

use super::super::panel_load::PanelLoad;
use super::super::save_source::{SavePlace, SaveRequest};
use super::{SaveEditorLoaded, StagedEdits};
use crate::capabilities::save_layout::Transfer;
use crate::capabilities::save_sheet::SaveSheet;
use crate::prelude::scan_saves_for_rules;
use crate::workspace::{KeptSave, SavePolicyOverrides, order_newest_first, play_history, resolve_save_policy};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

mod differences;
mod listing;

pub(crate) use self::differences::{FieldDifference, NamedChange};
use self::differences::{differences, named_changes};
use self::listing::{ListedBy, Listing};

/// How often the other save's file is asked whether it was written again.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// What a comparison needs of the other save.
pub(crate) struct ComparedSave
{
    pub(crate) place: SavePlace,
    /// Who reads it. Only saves with the same reader name their fields alike.
    pub(crate) reader: String,
    pub(crate) values: BTreeMap<String, ComparedValue>,
    /// What the package calls the fields a player looks for, as far as this save
    /// has them.
    pub(crate) sheet: SaveSheet,
}

/// A field of the other save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ComparedValue
{
    pub(crate) value: String,
    pub(crate) transfer: Transfer,
}

impl ComparedSave
{
    pub(crate) fn of(loaded: SaveEditorLoaded) -> Self
    {
        return Self {
            place: loaded.place,
            reader: loaded.reader,
            sheet: loaded.sheet,
            values: loaded
                .rows
                .into_iter()
                .map(|row| return (row.address, ComparedValue { value: row.value, transfer: row.transfer }))
                .collect(),
        };
    }
}

/// A save on offer to compare with.
#[derive(Clone, Debug)]
pub(crate) struct SaveCandidate
{
    pub(crate) place: SavePlace,
    /// The path that names it.
    pub(crate) shown: PathBuf,
    /// Seconds since the Unix epoch; zero when nothing recorded it.
    pub(crate) written_unix: u64,
    /// An edit in the manager made it, and not the game.
    pub(crate) is_edited: bool,
}

/// The Compare tab.
#[derive(Default)]
pub(crate) struct SaveComparison
{
    pub(crate) search: String,
    pub(crate) only_editable: bool,
    /// List all fields that differ, and not only what a player looks for.
    pub(crate) every_field: bool,
    pub(crate) block_filter: Option<usize>,
    pub(crate) error: Option<String>,
    candidates: Vec<SaveCandidate>,
    candidates_load: PanelLoad<Vec<SaveCandidate>>,
    /// The save asked for, with the path that names it.
    chosen: Option<(SavePlace, PathBuf)>,
    /// When the chosen file was written; zero for a save of a save set, which knows it.
    chosen_unix: u64,
    other_load: PanelLoad<ComparedSave>,
    /// The chosen save was asked for, whatever came of it.
    is_asked: bool,
    other: Option<ComparedSave>,
    /// The other save's file as it was before it was read, and when it was last
    /// looked at.
    other_file: Option<FileState>,
    looked: Option<Instant>,
    differences: Vec<FieldDifference>,
    /// Those that a player looks for, by name; `None` when the package names none.
    named: Option<Vec<FieldDifference>>,
    /// Grows whenever the differences are worked out again.
    compared: u64,
    listing: Listing,
}

/// What tells whether a file was written again.
type FileState = (SystemTime, u64);

fn file_state(place: &SavePlace) -> Option<FileState>
{
    // A revision of a save set never changes.
    let SavePlace::File(path) = place else
    {
        return None;
    };
    let file = std::fs::metadata(path).ok()?;
    return Some((file.modified().ok()?, file.len()));
}

impl SaveComparison
{
    pub(crate) fn candidates(&self) -> &[SaveCandidate]
    {
        return &self.candidates;
    }

    pub(crate) fn other(&self) -> Option<&ComparedSave>
    {
        return self.other.as_ref();
    }

    pub(crate) fn differences(&self) -> &[FieldDifference]
    {
        return &self.differences;
    }

    /// Whether the package names what a player looks for.
    pub(crate) fn has_names(&self) -> bool
    {
        return self.named.is_some();
    }

    pub(crate) fn is_by_name(&self) -> bool
    {
        return self.has_names() && !self.every_field;
    }

    /// The differences that the list is made of: by name, or all of them.
    pub(crate) fn compared(&self) -> &[FieldDifference]
    {
        return self.named.as_deref().filter(|_| return !self.every_field).unwrap_or(&self.differences);
    }

    /// Bring the list up to date with what it is narrowed by.
    pub(crate) fn list(&mut self, loaded: &SaveEditorLoaded, edits: &StagedEdits)
    {
        let is_by_name = self.is_by_name();
        let by = ListedBy {
            search: self.search.clone(),
            group: self.block_filter.filter(|_| return !is_by_name),
            only_editable: self.only_editable,
            is_by_name,
            compared: self.compared,
            edits: edits.revision(),
        };
        let compared = self.named.as_deref().filter(|_| return is_by_name).unwrap_or(&self.differences);
        self.listing.follow(by, compared, &loaded.rows, edits);
    }

    /// How many differences are listed.
    pub(crate) fn listed_count(&self) -> usize
    {
        return self.listing.shown.len();
    }

    pub(crate) fn listed(&self, line: usize) -> Option<&FieldDifference>
    {
        return self.listing.shown.get(line).and_then(|place| return self.compared().get(*place));
    }

    /// How many of the listed values can be taken and are not staged yet.
    pub(crate) fn open_count(&self) -> usize
    {
        return self.listing.open.len();
    }

    pub(crate) fn open(&self) -> impl Iterator<Item = &FieldDifference>
    {
        return self.listing.open.iter().filter_map(|place| return self.compared().get(*place));
    }

    pub(crate) fn chosen(&self) -> Option<&SavePlace>
    {
        return self.chosen.as_ref().map(|(place, _)| return place);
    }

    pub(crate) fn is_loading(&self) -> bool
    {
        return self.candidates_load.is_running() || self.other_load.is_running();
    }

    pub(crate) fn chosen_unix(&self) -> u64
    {
        return self.chosen_unix;
    }

    pub(crate) fn choose(&mut self, place: SavePlace, shown: PathBuf)
    {
        self.chosen_unix = place.file_written_unix().unwrap_or_default();
        self.chosen = Some((place, shown));
        self.forget_other();
    }

    /// Read the other save again before anything is compared with it.
    fn forget_other(&mut self)
    {
        self.other_load.abandon();
        self.is_asked = false;
        self.other = None;
        self.error = None;
        self.differences.clear();
        self.named = None;
        self.compared = self.compared.wrapping_add(1);
    }

    /// Another save is in the editor: go on comparing with the same one when
    /// it is of the same game, and look again for saves to offer. The other one
    /// is read again: it may have changed too, or not have fitted the last one.
    pub(crate) fn opened(&mut self, loaded: &SaveEditorLoaded)
    {
        self.candidates.clear();
        self.candidates_load.abandon();
        self.block_filter = None;
        if self.other.as_ref().is_some_and(|other| return other.reader != loaded.reader)
        {
            self.chosen = None;
        }
        self.forget_other();
    }

    /// Read the other save again when its file was written since: the game may
    /// be running, and would leave the old values in the list.
    fn look_again(&mut self)
    {
        let Some((place, _)) = self.chosen.as_ref().filter(|_| return self.is_asked && !self.other_load.is_running()) else
        {
            return;
        };
        if self.looked.is_some_and(|looked| return looked.elapsed() < LOOK_AGAIN)
        {
            return;
        }
        self.looked = Some(Instant::now());
        if file_state(place) != self.other_file
        {
            self.forget_other();
            self.candidates_load.forget();
        }
    }

    /// Read what was asked for in the background, and take what has been read.
    /// `read` opens a save the way the editor does.
    pub(crate) fn follow(
        &mut self,
        context: &eframe::egui::Context,
        loaded: &SaveEditorLoaded,
        request: SaveRequest,
        read: fn(SavePlace, PathBuf, &Path) -> Result<ComparedSave, String>,
    )
    {
        let root = request.install_root.clone();
        let (place, shown) = (loaded.place.clone(), loaded.path.clone());
        self.candidates_load.start_if_behind(context, 0, move || return candidates(&request, &place, &shown));
        match self.candidates_load.take_finished()
        {
            Some(Ok(found)) => self.candidates = found,
            Some(Err(error)) => self.error = Some(format!("Other saves could not be listed: {error}")),
            None => {}
        }
        self.look_again();
        if let Some((place, shown)) = self.chosen.clone().filter(|_| return !self.is_asked)
        {
            self.is_asked = true;
            self.other_file = file_state(&place);
            self.other_load.start_if_behind(context, 0, move || return read(place, shown, &root));
        }
        match self.other_load.take_finished()
        {
            Some(Ok(other)) if other.reader == loaded.reader =>
            {
                self.other = Some(other);
                self.compare(loaded);
            }
            Some(Ok(other)) =>
            {
                self.error = Some(format!(
                    "{} is a save of {}, and the opened one is of {}; they cannot be compared",
                    other.place.describe(),
                    other.reader,
                    loaded.reader
                ));
            }
            Some(Err(error)) => self.error = Some(error),
            None => {}
        }
    }

    fn compare(&mut self, loaded: &SaveEditorLoaded)
    {
        self.differences = self.other.as_ref().map_or_else(Vec::new, |other| return differences(&loaded.rows, &other.values));
        let other = self.other.as_ref().filter(|_| return !loaded.sheet.groups.is_empty());
        self.named = other.map(|other| return named_changes(loaded, other));
        self.compared = self.compared.wrapping_add(1);
    }
}

/// The other saves the player of the profile had, the newest first, and the ones
/// beside an opened file.
fn candidates(request: &SaveRequest, opened: &SavePlace, shown: &Path) -> Result<Vec<SaveCandidate>, String>
{
    let root = &request.install_root;
    let profile = request.profile().unwrap_or_default();
    let beside = saves_beside(root, profile, opened)?;
    let mut found = Vec::new();
    if let Some(history) = play_history(root, profile).map_err(|error| return error.to_string())?
    {
        let listed = || return std::iter::once(opened).chain(beside.iter().map(|save| return &save.place));
        let is_listed = |kept: &&KeptSave| return listed().any(|place| return history.content_of(place) == Some(&kept.content));
        found.extend(history.saves().iter().rev().filter(|kept| return !is_listed(kept)).map(|kept| {
            return SaveCandidate {
                shown: shown.with_file_name(kept.place.file_name()),
                written_unix: kept.written_unix,
                is_edited: kept.is_edited,
                place: kept.place.clone(),
            };
        }));
    }
    found.extend(beside);
    return Ok(found);
}

/// The other saves in the folder of an opened file, the newest first.
fn saves_beside(root: &Path, profile: &str, opened: &SavePlace) -> Result<Vec<SaveCandidate>, String>
{
    let mut found = Vec::new();
    if let SavePlace::File(path) = opened
        && let Some(folder) = path.parent()
    {
        let policy = resolve_save_policy(root, profile, &SavePolicyOverrides::default());
        let mut files = scan_saves_for_rules(folder, policy.save_rules().as_ref()).map_err(|error| return error.to_string())?;
        order_newest_first(root, &mut files);
        for file in files.into_iter().filter(|file| return Path::new(&file.path) != path)
        {
            let shown = PathBuf::from(file.path);
            found.push(SaveCandidate { place: shown.clone().into(), shown, written_unix: file.mtime_unix, is_edited: false });
        }
    }
    return Ok(found);
}
