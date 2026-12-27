//! Putting the profile's mod files into an environment's staging tree, and recording each in the manifest.

use crate::capabilities::package_store::PluginsSpec;
use crate::model::CowEntryKind;
use crate::planning::{ArchiveEdits, OwedArchiveEdit, OwedArchiveEdits, temporary_sibling};
use crate::workspace::{ArchiveEdit, write_edited_archive};
use super::placement_steps::{PlacementStep, StepAction};
use super::{AppError, BTreeSet, CowEntry, CowManifest, ErrorContext, Path, archive_edits, copy_file_atomic, entry_key, fs, link_count, modified_unix, relative_string, sha256_file};

/// The names of a file just linked: the library's and the environment's.
const LINKED_NAMES: u64 = 2;

/// How a build fills its staging tree with mod files.
pub(super) struct OverlayPlacement<'a>
{
    pub(super) staging: &'a Path,
    /// Whether a mod's large read-only assets are linked to the library where
    /// the strategy copies, as the game's own are to the install.
    pub(super) links_assets: bool,
    /// Whether the build promised files nothing else shares (`--copy`). It
    /// then copies what the strategy would link.
    pub(super) is_isolated: bool,
    /// The game's plugins, which read the archives a strategy edits.
    pub(super) game_plugins: &'a PluginsSpec,
}

impl OverlayPlacement<'_>
{
    pub(super) fn carry_out(
        &self,
        step: &PlacementStep<'_>,
        manifest: &mut CowManifest,
        overlay_paths: &mut BTreeSet<String>,
        owed: &mut OwedArchiveEdits,
    ) -> Result<(), AppError>
    {
        if matches!(step.action, StepAction::Copy | StepAction::Link)
        {
            owed.forget_archive(&step.relative);
        }
        return match &step.action
        {
            StepAction::Copy => self.place(step, false, manifest, overlay_paths),
            StepAction::Link => self.place(step, !self.is_isolated, manifest, overlay_paths),
            StepAction::EditArchive(edit) =>
            {
                owed.owe(OwedArchiveEdit {
                    mod_id: step.placement.mod_id.clone(),
                    target: step.relative.clone(),
                    edit: edit.clone(),
                });
                Ok(())
            }
            StepAction::LeaveOut | StepAction::Outside =>
            {
                manifest.overlay.push(absent_entry(step, CowEntryKind::Skip));
                Ok(())
            }
            StepAction::Missing =>
            {
                manifest.overlay.push(absent_entry(step, CowEntryKind::Missing));
                Ok(())
            }
        };
    }

    fn place(
        &self,
        step: &PlacementStep<'_>,
        is_linked: bool,
        manifest: &mut CowManifest,
        overlay_paths: &mut BTreeSet<String>,
    ) -> Result<(), AppError>
    {
        let source = &step.placement.source;
        let destination = self.staging.join(&step.relative);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("create directory {}", parent.display()))?;
        }
        let nlink = if is_linked && link_over(source, &destination)?
        {
            Some(link_count(&destination).unwrap_or(LINKED_NAMES))
        }
        else
        {
            // A mod's large read-only assets (texture and model archives) are
            // linked to the library copy as the game's own are to the install:
            // copying them put a second copy of every mod into each environment
            // (13.9 GB for one San Andreas profile). Patches replace a file
            // rather than write into it, so a link never carries an edit back.
            let source_bytes = fs::metadata(source).map(|metadata| return metadata.len()).unwrap_or(0);
            let is_asset_linked = self.links_assets
                && super::base_placement::should_link(&step.relative, source_bytes)
                && fs::hard_link(source, &destination).is_ok();
            if !is_asset_linked
            {
                copy_file_atomic(source, &destination)?;
            }
            None
        };
        let path = relative_string(&step.relative);
        let entry = CowEntry { nlink, ..overlay_entry(&destination, path, &step.placement.mod_id)? };
        overlay_paths.insert(entry_key(&entry.path));
        manifest.overlay.push(entry);
        return Ok(());
    }

    /// Write each archive of the environment once, with everything that goes
    /// into it. It comes after the merges and patches, which can change a file
    /// on its way into an archive.
    pub(super) fn fill_archives(
        &self,
        owed: &OwedArchiveEdits,
        manifest: &mut CowManifest,
        overlay_paths: &mut BTreeSet<String>,
    ) -> Result<(), AppError>
    {
        for wanted in owed.by_archive()
        {
            self.edit_archive(&wanted, manifest, overlay_paths)?;
        }
        return Ok(());
    }

    /// The archive there may be a link to the install's own file or to a mod's
    /// in the library, so its bytes are never written into: the edited archive
    /// is a new file that takes over the name.
    fn edit_archive(
        &self,
        wanted: &ArchiveEdits,
        manifest: &mut CowManifest,
        overlay_paths: &mut BTreeSet<String>,
    ) -> Result<(), AppError>
    {
        let Some(last) = wanted.edits.last() else
        {
            return Ok(());
        };
        let archive = self.staging.join(&wanted.archive);
        if !archive.is_file()
        {
            return Err(AppError::Usage(format!(
                "`{}` cannot put {} into {}: neither the game nor a mod has that archive",
                last.mod_id,
                last.target.display(),
                wanted.archive.display()
            )));
        }
        let edits: Vec<ArchiveEdit<'_>> = wanted
            .edits
            .iter()
            .map(|owed| return ArchiveEdit { entry: &owed.edit.entry, payload: &owed.edit.payload })
            .collect();
        let staged = temporary_sibling(&archive);
        write_edited_archive(self.game_plugins, &archive, &edits, &staged)?;
        remove_name(&archive)?;
        sa_mod_manager_file_system::replace_with_staged(&staged, &archive)
            .with_context(|| format!("move the edited archive to {}", archive.display()))?;
        let path = archive_edits::record(manifest, wanted)?;
        let key = entry_key(&path);
        manifest.overlay.retain(|entry| return entry_key(&entry.path) != key);
        manifest.overlay.push(overlay_entry(&archive, path, &last.mod_id)?);
        overlay_paths.insert(key);
        return Ok(());
    }
}

/// Hardlink a mod file in place of whatever the staging tree has there, or
/// leave the path free when the volume cannot link.
fn link_over(source: &Path, destination: &Path) -> Result<bool, AppError>
{
    if destination.exists()
    {
        remove_name(destination)?;
    }
    return Ok(fs::hard_link(source, destination).is_ok());
}

/// Remove a file of the staging tree. It may be a link, and then only this
/// name goes. Its read-only attribute is left alone: it is the shared file's,
/// so clearing it would change the install or the library.
fn remove_name(path: &Path) -> Result<(), AppError>
{
    return sa_mod_manager_file_system::remove_file_retrying(path)
        .with_context(|| format!("replace {} in the environment", path.display()));
}

/// The manifest entry of a mod file now in the environment.
fn overlay_entry(file: &Path, path: String, mod_id: &str) -> Result<CowEntry, AppError>
{
    let metadata = fs::metadata(file).with_context(|| format!("read metadata {}", file.display()))?;
    return Ok(CowEntry {
        path,
        kind: CowEntryKind::Overlay,
        bytes: metadata.len(),
        modified_unix: modified_unix(&metadata),
        nlink: None,
        sha256: Some(sha256_file(file)?),
        mod_id: Some(mod_id.to_string()),
    });
}

/// The manifest entry of a planned file the environment does not hold.
fn absent_entry(step: &PlacementStep<'_>, kind: CowEntryKind) -> CowEntry
{
    let path = match step.action
    {
        StepAction::Outside => step.relative.display().to_string(),
        _ => relative_string(&step.relative),
    };
    return CowEntry {
        path,
        kind,
        bytes: 0,
        modified_unix: 0,
        nlink: None,
        sha256: None,
        mod_id: Some(step.placement.mod_id.clone()),
    };
}
