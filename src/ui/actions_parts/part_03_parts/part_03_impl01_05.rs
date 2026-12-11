
impl SanAndreasModUi
{

    /// Export the selected profile plus its mod configs as a portable JSON
    /// bundle (the CLI's `profile-export`).
    pub(super) fn export_profile_bundle_from_ui(&mut self)
    {
        let profile = self.selected_profile.clone();
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export profile bundle")
            .set_file_name(format!("{profile}.samm-profile.json"))
            .add_filter("Profile bundle", &["json"])
            .save_file()
        else {
            return;
        };
        let game_root = self.game_root();
        match export_profile_bundle(&game_root, &profile, Some(&path))
        {
            Ok(export) => {
                self.last_error = None;
                self.status = format!("exported {} mod(s) to {}", export.mods, export.path);
            }
            Err(err) => self.record_error(err),
        }
    }
}

