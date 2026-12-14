//! Exporting a library mod as a .wrap package or an OpenIV package scaffold.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{safe_name, export_wrap, PathBuf, OivExportRequest, export_oiv};

impl SanAndreasModUi
{

    /// Write a mod's library contents and install roots into a `.wrap` package
    /// that re-analyzes with the same layout (the CLI's `wrap export`).
    pub(in crate::ui) fn export_mod_wrap(&mut self, mod_id: &str)
    {
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Export mod as .wrap package")
            .set_file_name(format!("{}.wrap", safe_name(mod_id)))
            .add_filter("wrap package", &["wrap", "zip"])
            .save_file()
        else {
            return;
        };
        if path.extension().is_none()
        {
            path.set_extension("wrap");
        }
        let game_root = self.game_root();
        match export_wrap(&game_root, mod_id, Some(&path))
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!("exported wrap package {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    /// Build an OpenIV package scaffold for a GTA IV mod (the CLI's
    /// `oiv export`). The manager never edits the RPF itself: the user applies
    /// the package in OpenIV.
    pub(in crate::ui) fn export_oiv_from_ui(&mut self)
    {
        let mod_id = self.inputs.oiv.mod_id.trim().to_string();
        if mod_id.is_empty()
        {
            self.status = "pick a mod for the OpenIV package".to_string();
            return;
        }
        let mut archive = self.inputs.oiv.archive.trim().to_string();
        let destination = self.inputs.oiv.destination.trim().to_string();
        let game_root = self.game_root();
        // Accept an absolute .rpf path under the install; the package assembly
        // needs the archive relative to the game root.
        let typed = PathBuf::from(&archive);
        if typed.is_absolute()
            && let Ok(relative) = typed.strip_prefix(&game_root)
        {
            archive = relative.display().to_string().replace('\\', "/");
        }
        let request = OivExportRequest {
            game_root: &game_root,
            mod_id: &mod_id,
            archive: &archive,
            destination: &destination,
            source_subdir: None,
            output: None,
            includes: &[],
            all_files: self.inputs.oiv.all_files,
        };
        match export_oiv(request)
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!(
                    "OpenIV package: {} (apply it manually in OpenIV)",
                    path.display()
                );
            }
            Err(err) => self.record_error(err),
        }
    }
}
