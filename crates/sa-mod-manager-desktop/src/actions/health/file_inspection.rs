//! Read-only inspection of an archive or a save file.

use super::super::super::window::ManagerWindow;
use super::{inspect_archive, human_bytes, inspect_save_file};
use crate::capabilities::package_store::archive_extensions;

/// Browsing an archive samples twenty entries; pruning edits fifty records.
pub(in crate::actions) const SAMPLE_BROWSE_LIMIT: usize = 20;

impl ManagerWindow
{

    pub(crate) fn inspect_archive_from_ui(&mut self)
    {
        let extensions: Vec<String> = crate::capabilities::package_store::platform_packages()
            .map(|packages| return archive_extensions(&packages).into_iter().collect())
            .unwrap_or_default();
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect an archive of a game")
            .add_filter("Archives the packages read", &extensions)
            .pick_file()
        else {
            return;
        };
        match inspect_archive(&path, None, SAMPLE_BROWSE_LIMIT, None)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "archive {}: {} entries, {} of entry data, {}",
                    path.file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string()),
                    info.entries,
                    human_bytes(info.total_entry_bytes),
                    info.problems.first().map_or("no problems", String::as_str)
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn inspect_save_file_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect save file")
            .add_filter("Save file", &["b"])
            .pick_file()
        else {
            return;
        };
        match inspect_save_file(&path, None)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "save {}: {}{} checksum {}",
                    info.slot
                        .map(|slot| format!("slot {slot}"))
                        .unwrap_or_else(|| "slot ?".to_string()),
                    info.save_name
                        .as_deref()
                        .filter(|name| !name.is_empty())
                        .map(|name| format!(", {name}"))
                        .unwrap_or_default(),
                    Some(info.facts.summary())
                        .filter(|facts| return !facts.is_empty())
                        .map(|facts| return format!(", {facts}"))
                        .unwrap_or_default(),
                    if info.checksum_ok { "ok" } else { "mismatch" }
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}
