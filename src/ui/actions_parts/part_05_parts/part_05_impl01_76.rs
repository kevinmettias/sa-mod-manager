
impl SanAndreasModUi
{

    pub(super) fn capture_bound_save_set(&mut self)
    {
        let Some(set) = self.selected_profile_save_set() else {
            self.status = "the selected profile does not bind a save set".to_string();
            return;
        };
        let profile = self.selected_profile.clone();
        let (roots, _adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match capture_save_set(CaptureRequest {
            game_root: &self.game_root(),
            name: &set,
            roots: &sources,
            reason: "manual capture from the UI",
            source: "live",
            make_active: true,
            options: CaptureOptions::default(),
        })
        {
            Ok(captured)=> self.show_save_set_captured(&set, &captured),
            Err(err) => self.record_error(err),
        }
    }
}

