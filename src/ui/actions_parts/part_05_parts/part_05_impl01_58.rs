
impl SanAndreasModUi
{

    pub(super) fn link_dev_folder_from_ui(&mut self)
    {
        let target = self.inputs.dev_link_target.trim().to_string();
        if target.is_empty()
        {
            self.status =
                "enter a game-relative target for the development folder".to_string();
            return;
        }
        let Some(source) = rfd::FileDialog::new()
            .set_title("Choose development folder")
            .pick_folder()
        else {
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match link_dev_folder(DevLinkRequest {
            game_root: &game_root,
            profile: &profile,
            source: &source,
            target: &target,
            id: None,
            source_subpath: None,
        })
        {
            Ok(report) =>
            {
                self.status = format!(
                    "linked {} ({} file(s)) to {}",
                    report.id, report.files, report.target
                );
                self.inputs.dev_link_target.clear();
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

