//! The archives of an environment that hold mod files the strategy put inside them, and whether they are still the ones a build would make.

use crate::model::CowEntryKind;
use crate::planning::{ArchiveEdits, OwedArchiveEdit, OwedArchiveEdits};
use crate::workspace::DeployableMerge;
use super::placement_steps::{PlacementStep, StepAction};
use super::{AppError, BTreeMap, CowEntry, CowManifest, Deserialize, Serialize, entry_key, relative_string, sha256_file};

/// One archive of the environment that a build rewrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CowEditedArchive
{
    /// Path relative to the environment root, as its manifest entry spells it.
    pub(crate) path: String,
    /// The mod file the archive was before the edits. Absent for one of the
    /// game's own archives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) placed: Option<CowPlacedArchive>,
    /// In the order they were applied.
    pub(crate) edits: Vec<CowArchiveEdit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CowPlacedArchive
{
    pub(crate) mod_id: Option<String>,
    pub(crate) sha256: Option<String>,
}

/// One mod file a build put into an archive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CowArchiveEdit
{
    pub(crate) entry: String,
    pub(crate) mod_id: String,
    /// The hash of the mod file that became the entry.
    pub(crate) payload_sha256: String,
}

impl CowArchiveEdit
{
    fn of(owed: &OwedArchiveEdit) -> Result<Self, AppError>
    {
        return Ok(Self {
            entry: owed.edit.entry.clone(),
            mod_id: owed.mod_id.clone(),
            payload_sha256: sha256_file(&owed.edit.payload)?,
        });
    }

    fn all_of(edits: &[OwedArchiveEdit]) -> Result<Vec<Self>, AppError>
    {
        return edits.iter().map(Self::of).collect();
    }
}

/// Record the edits just made to one archive, and return its path as the
/// manifest spells it. The archive's own entry must still be the one from before.
pub(super) fn record(manifest: &mut CowManifest, applied: &ArchiveEdits) -> Result<String, AppError>
{
    let edits = CowArchiveEdit::all_of(&applied.edits)?;
    let asked_for = relative_string(&applied.archive);
    let key = entry_key(&asked_for);
    let is_archive = |entry: &&CowEntry| return entry_key(&entry.path) == key;
    let placed = manifest
        .overlay
        .iter()
        .rev()
        .filter(|entry| return entry.kind == CowEntryKind::Overlay)
        .find(is_archive);
    let path = placed
        .or_else(|| return manifest.base.iter().find(is_archive))
        .map_or(asked_for, |entry| return entry.path.clone());
    let placed = placed.map(|entry| {
        return CowPlacedArchive { mod_id: entry.mod_id.clone(), sha256: entry.sha256.clone() };
    });
    manifest.edited_archives.push(CowEditedArchive { path: path.clone(), placed, edits });
    return Ok(path);
}

/// The mod files the environment took, each as it was placed: an archive a mod
/// brought is listed with that mod's bytes, and one of the game's own that was
/// only edited is not listed. Files the strategy left out are not either.
pub(super) fn placed_overlay(manifest: &CowManifest) -> Vec<CowEntry>
{
    let edited: BTreeMap<String, &CowEditedArchive> = manifest
        .edited_archives
        .iter()
        .map(|archive| return (entry_key(&archive.path), archive))
        .collect();
    return manifest
        .overlay
        .iter()
        .filter(|entry| return entry.kind != CowEntryKind::Skip)
        .filter_map(|entry| {
            let Some(archive) = edited.get(&entry_key(&entry.path)) else
            {
                return Some(entry.clone());
            };
            let placed = archive.placed.clone()?;
            return Some(CowEntry { mod_id: placed.mod_id, sha256: placed.sha256, ..entry.clone() });
        })
        .collect();
}

/// Why the archives the environment holds are not the ones a build would make
/// now, if they are not: an edit was added, dropped, reordered, or its mod
/// file or merge changed.
pub(super) fn first_outdated_archive<'a>(
    steps: &[PlacementStep<'_>],
    merges: impl Iterator<Item = &'a DeployableMerge>,
    manifest: &CowManifest,
) -> Result<Option<String>, AppError>
{
    let owed = owed_by_steps(steps);
    let mut wanted: BTreeMap<String, Vec<CowArchiveEdit>> = BTreeMap::new();
    for archive in owed.by_archive()
    {
        wanted.insert(entry_key(&relative_string(&archive.archive)), CowArchiveEdit::all_of(&archive.edits)?);
    }
    for merge in merges
    {
        let Some(decided) = owed.deciding(&merge.relative_path()?) else
        {
            continue;
        };
        if merge.is_made_from(&decided.edit.payload)
        {
            wanted.entry(entry_key(&relative_string(&decided.edit.archive))).or_default().push(CowArchiveEdit {
                entry: decided.edit.entry.clone(),
                mod_id: decided.mod_id.clone(),
                payload_sha256: merge.merge.sha256.clone(),
            });
        }
    }
    let built: BTreeMap<String, &Vec<CowArchiveEdit>> = manifest
        .edited_archives
        .iter()
        .map(|archive| return (entry_key(&archive.path), &archive.edits))
        .collect();
    let outdated = wanted
        .iter()
        .find(|(key, edits)| return built.get(*key) != Some(edits))
        .map(|(key, _)| return key)
        .or_else(|| return built.keys().find(|key| return !wanted.contains_key(*key)));
    return Ok(outdated.map(|key| {
        return format!("the mod files inside {key} changed since the build");
    }));
}

/// The archive edits a build would owe after placing every file.
fn owed_by_steps(steps: &[PlacementStep<'_>]) -> OwedArchiveEdits
{
    let mut owed = OwedArchiveEdits::default();
    for step in steps
    {
        match &step.action
        {
            StepAction::EditArchive(edit) => owed.owe(OwedArchiveEdit {
                mod_id: step.placement.mod_id.clone(),
                target: step.relative.clone(),
                edit: edit.clone(),
            }),
            StepAction::Copy | StepAction::Link => owed.forget_archive(&step.relative),
            StepAction::LeaveOut | StepAction::Missing | StepAction::Outside =>
            {}
        }
    }
    return owed;
}
