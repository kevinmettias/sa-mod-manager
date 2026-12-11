
impl SanAndreasModUi
{

    /// Build an OpenIV package scaffold for a GTA IV mod (the CLI's
    /// `oiv export`). The manager never edits the RPF itself: the user applies
    /// the package in OpenIV.
    pub(super) fn export_oiv_from_ui(&mut self)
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

