//! `progress --export`: the checklist as a file to read, sort or tick elsewhere.

use crate::capabilities::progress::{ExportFormat, ExportedChecklist, ManualMarks, PlacedItems, ProgressReport};
use crate::capabilities::world_map::{ChecklistPlaces, ChecklistPlacesRequest};
use crate::prelude::{AppError, Path};
use crate::workspace::other_installs_with;
use super::{OpenedChecklist, Only};
use super::story::story_of;

pub(super) fn export_checklist(
    opened: &OpenedChecklist,
    output: &Path,
    only: Only,
    install_root: &Path,
    codec_root: &Path,
) -> Result<(), AppError>
{
    // A name of no known kind is refused before the game's files are read.
    ExportFormat::of_file(output)?;
    let checklist = &opened.checklist;
    let report = checklist.report(&ManualMarks::default());
    let placed = placed_items(opened, &report, install_root, codec_root);
    let save_name = opened.path.file_name().map(|name| return name.to_string_lossy().into_owned()).unwrap_or_default();
    let mut exported = ExportedChecklist::headed(&checklist.progress, &report, &save_name);
    if only.now
    {
        story_of(&report)?;
        exported.notes.push("Listed: only what can be done at this point of the story".to_string());
    }
    if only.needed
    {
        exported.notes.push("Listed: only what the game's own 100% needs".to_string());
    }
    exported.list_categories(&checklist.progress, &report, &placed.places, only.needed);
    if only.now
    {
        exported.keep_what_can_be_done();
    }
    let count = exported.write(output)?;
    println!("wrote {count} items to {}", output.display());
    return Ok(());
}

/// Where the items are, by the installed game's files. A list without places is
/// still a list, so the reason is only told.
fn placed_items(opened: &OpenedChecklist, report: &ProgressReport, install_root: &Path, codec_root: &Path) -> PlacedItems
{
    let checklist = &opened.checklist;
    let Some(package) = &report.package else
    {
        return PlacedItems::default();
    };
    let places = ChecklistPlaces::load(&ChecklistPlacesRequest {
        package_id: &package.id,
        progress: &checklist.progress,
        report,
        annotated: &checklist.annotated,
        game_root: install_root,
        other_installs: &|file| return other_installs_with(install_root, file),
        install_root: codec_root,
    });
    return match places
    {
        Ok(places) => PlacedItems::of(&places, &checklist.progress, &checklist.annotated, None),
        Err(error) =>
        {
            eprintln!("written without districts and distances: {error}");
            PlacedItems::default()
        }
    };
}
