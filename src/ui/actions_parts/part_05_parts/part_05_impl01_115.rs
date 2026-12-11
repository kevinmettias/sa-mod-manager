
impl SanAndreasModUi
{

    pub(super) fn snapshot_saves_now(&mut self)
    {
        self.refresh_saves();
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let Some(policy) = self.save_panel.policy.clone() else {
            return;
        };
        match snapshot_saves(&game_root, &profile, &policy, "manual-ui")
        {
            Ok(Some(snapshot)) => {
                self.status = format!("save snapshot: {}", snapshot.directory);
                self.last_error = None;
            }
            Ok(None) => {
                self.status = "save snapshot: none (disabled or no save files)".to_string();
            }
            Err(err) => {
                self.last_error = Some(err.to_string());
            }
        }
        self.refresh_saves();
    }
}

