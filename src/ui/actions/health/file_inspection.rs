//! Read-only inspection of an IMG archive or a GTA SA save file.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{inspect_img_archive, human_bytes, inspect_save_file};

/// Browsing an IMG samples twenty entries; pruning edits fifty records.
pub(in crate::ui::actions) const SAMPLE_BROWSE_LIMIT: usize = 20;

impl SanAndreasModUi
{

    pub(in crate::ui) fn inspect_img_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect GTA SA IMG archive")
            .add_filter("IMG archive", &["img"])
            .pick_file()
        else {
            return;
        };
        match inspect_img_archive(&path, SAMPLE_BROWSE_LIMIT, None)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "IMG {}: {} entries, {} of entry data, {} out-of-bounds",
                    path.file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string()),
                    info.entries,
                    human_bytes(info.total_entry_bytes),
                    info.out_of_bounds
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn inspect_save_file_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect GTA SA save")
            .add_filter("GTA SA save", &["b"])
            .pick_file()
        else {
            return;
        };
        match inspect_save_file(&path)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "save {}: {}{}{} checksum {}",
                    info.slot
                        .map(|slot| format!("slot {slot}"))
                        .unwrap_or_else(|| "slot ?".to_string()),
                    info.save_name
                        .as_deref()
                        .filter(|name| !name.is_empty())
                        .map(|name| format!(", {name}"))
                        .unwrap_or_default(),
                    info.money
                        .map(|money| format!(", ${money}"))
                        .unwrap_or_default(),
                    info.mission_count
                        .map(|missions| format!(", {missions} mission(s)"))
                        .unwrap_or_default(),
                    if info.checksum_ok { "ok" } else { "mismatch" }
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}
