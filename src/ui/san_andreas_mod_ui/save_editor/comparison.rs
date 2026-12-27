//! The save that the one in the Save Editor is compared with, and the fields
//! in which the two differ.

use super::super::panel_load::PanelLoad;
use super::super::save_source::{SavePlace, SaveRequest};
use super::{SaveEditorLoaded, StagedEdits};
use crate::capabilities::save_layout::Transfer;
use crate::prelude::scan_saves_for_rules;
use crate::workspace::{SavePolicyOverrides, profile_set_history, resolve_save_policy};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

mod differences;
mod listing;

pub(in crate::ui) use self::differences::FieldDifference;
use self::differences::differences;
use self::listing::{ListedBy, Listing};

/// How often the other save's file is asked whether it was written again.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// What a comparison needs of the other save.
pub(in crate::ui) struct ComparedSave
{
    pub(in crate::ui) place: SavePlace,
    /// Who reads it. Only saves with the same reader name their fields alike.
    pub(in crate::ui) reader: String,
    pub(in crate::ui) values: BTreeMap<String, ComparedValue>,
}

/// A field of the other save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ComparedValue
{
    pub(in crate::ui) value: String,
    pub(in crate::ui) transfer: Transfer,
}

impl ComparedSave
{
    pub(in crate::ui) fn of(loaded: SaveEditorLoaded) -> Self
    {
        return Self {
            place: loaded.place,
            reader: loaded.reader,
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
pub(in crate::ui) struct SaveCandidate
{
    pub(in crate::ui) place: SavePlace,
    /// The path that names it.
    pub(in crate::ui) shown: PathBuf,
    /// Seconds since the Unix epoch; zero when nothing recorded it.
    pub(in crate::ui) written_unix: u64,
    /// An edit in the manager made it, and not the game.
    pub(in crate::ui) is_edited: bool,
}

/// The Compare tab.
#[derive(Default)]
pub(in crate::ui) struct SaveComparison
{
    pub(in crate::ui) search: String,
    pub(in crate::ui) only_editable: bool,
    pub(in crate::ui) block_filter: Option<usize>,
    pub(in crate::ui) error: Option<String>,
    candidates: Vec<SaveCandidate>,
    candidates_load: PanelLoad<Vec<SaveCandidate>>,
    /// The save asked for, with the path that names it.
    chosen: Option<(SavePlace, PathBuf)>,
    other_load: PanelLoad<ComparedSave>,
    /// The chosen save was asked for, whatever came of it.
    is_asked: bool,
    other: Option<ComparedSave>,
    /// The other save's file as it was before it was read, and when it was last
    /// looked at.
    other_file: Option<FileState>,
    looked: Option<Instant>,
    differences: Vec<FieldDifference>,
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
    pub(in crate::ui) fn candidates(&self) -> &[SaveCandidate]
    {
        return &self.candidates;
    }

    pub(in crate::ui) fn other(&self) -> Option<&ComparedSave>
    {
        return self.other.as_ref();
    }

    pub(in crate::ui) fn differences(&self) -> &[FieldDifference]
    {
        return &self.differences;
    }

    /// Bring the list up to date with what it is narrowed by.
    pub(in crate::ui) fn list(&mut self, loaded: &SaveEditorLoaded, edits: &StagedEdits)
    {
        let by = ListedBy {
            search: self.search.clone(),
            group: self.block_filter,
            only_editable: self.only_editable,
            compared: self.compared,
            edits: edits.revision(),
        };
        self.listing.follow(by, &self.differences, &loaded.rows, edits);
    }

    /// How many differences are listed.
    pub(in crate::ui) fn listed_count(&self) -> usize
    {
        return self.listing.shown.len();
    }

    pub(in crate::ui) fn listed(&self, line: usize) -> Option<&FieldDifference>
    {
        return self.listing.shown.get(line).and_then(|place| return self.differences.get(*place));
    }

    /// How many of the listed values can be taken and are not staged yet.
    pub(in crate::ui) fn open_count(&self) -> usize
    {
        return self.listing.open.len();
    }

    pub(in crate::ui) fn open(&self) -> impl Iterator<Item = &FieldDifference>
    {
        return self.listing.open.iter().filter_map(|place| return self.differences.get(*place));
    }

    pub(in crate::ui) fn chosen(&self) -> Option<&SavePlace>
    {
        return self.chosen.as_ref().map(|(place, _)| return place);
    }

    pub(in crate::ui) fn is_loading(&self) -> bool
    {
        return self.candidates_load.is_running() || self.other_load.is_running();
    }

    pub(in crate::ui) fn choose(&mut self, place: SavePlace, shown: PathBuf)
    {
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
        self.compared = self.compared.wrapping_add(1);
    }

    /// Another save is in the editor: go on comparing with the same one when
    /// it is of the same game, and look again for saves to offer. The other one
    /// is read again: it may have changed too, or not have fitted the last one.
    pub(in crate::ui) fn opened(&mut self, loaded: &SaveEditorLoaded)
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
    pub(in crate::ui) fn follow(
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
        self.compared = self.compared.wrapping_add(1);
    }
}

/// The saves of the profile's save set, the newest first, and the ones beside
/// an opened file.
fn candidates(request: &SaveRequest, opened: &SavePlace, shown: &Path) -> Result<Vec<SaveCandidate>, String>
{
    let root = &request.install_root;
    let profile = request.profile().unwrap_or_default();
    let mut found = Vec::new();
    if let Some(history) = profile_set_history(root, profile).map_err(|error| return error.to_string())?
    {
        let own = match opened
        {
            SavePlace::InSet(save) => history.content_of(save).map(Path::to_path_buf),
            SavePlace::File(_) => None,
        };
        let kept = history.timeline(root).into_iter().rev().filter(|kept| return Some(&kept.listed.content) != own.as_ref());
        found.extend(kept.map(|kept| {
            return SaveCandidate {
                shown: shown.with_file_name(kept.listed.save.file_name()),
                written_unix: kept.listed.written_unix,
                is_edited: kept.is_edited,
                place: kept.listed.save.into(),
            };
        }));
    }
    if let SavePlace::File(path) = opened
        && let Some(folder) = path.parent()
    {
        let policy = resolve_save_policy(root, profile, &SavePolicyOverrides::default());
        let mut files = scan_saves_for_rules(folder, policy.save_rules().as_ref()).map_err(|error| return error.to_string())?;
        files.sort_by(|left, right| return right.mtime_unix.cmp(&left.mtime_unix).then_with(|| return left.name.cmp(&right.name)));
        for file in files.into_iter().filter(|file| return Path::new(&file.path) != path)
        {
            let shown = PathBuf::from(file.path);
            found.push(SaveCandidate { place: shown.clone().into(), shown, written_unix: file.mtime_unix, is_edited: false });
        }
    }
    return Ok(found);
}
