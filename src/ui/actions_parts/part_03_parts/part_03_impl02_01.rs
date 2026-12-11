
impl SanAndreasModUi
{

    /// Write a mod's library contents and install roots into a `.wrap` package
    /// that re-analyzes with the same layout (the CLI's `wrap export`).
    pub(super) fn export_mod_wrap(&mut self, mod_id: &str)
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

