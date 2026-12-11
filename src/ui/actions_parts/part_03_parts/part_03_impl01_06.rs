
impl SanAndreasModUi
{

    /// Import a portable profile bundle, refusing to overwrite an existing
    /// profile (the CLI's `profile-import` without `--force`).
    pub(super) fn import_profile_bundle_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import profile bundle")
            .add_filter("Profile bundle", &["json"])
            .pick_file()
        else {
            return;
        };
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| import_profile_bundle(BundleImportRequest {
        game_root: &game_root,
        bundle_path: &path,
        name_override: None,
        force: false,
        activate: false,
    }));
        match result
        {
            Ok(import)=> self.show_bundle_import(import),
            Err(err) => self.record_error(err),
        }
    }
}

