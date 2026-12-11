
impl SanAndreasModUi
{

    pub(super) fn save_profile_save_policy_from_ui(&mut self)
    {
        let mode = match SaveBackupMode::from_name(&self.inputs.save.mode)
        {
            Some(mode) => mode,
            None => {
                self.status = "save mode must be off, snapshot, or prompt".to_string();
                return;
            }
        };
        let retention = if self.inputs.save.retention_input.trim().is_empty()
        {
            None
        }
        else
        {
            match self.inputs.save.retention_input.trim().parse::<usize>()
            {
                Ok(value) => Some(value),
                Err(_) => {
                    self.status = "retention must be a positive integer".to_string();
                    return;
                }
            }
        };
        let root = self.inputs.save.root_input.trim();
        let backup = self.inputs.save.backup_dir_input.trim();
        let overrides = SavePolicyOverrides {
            mode: Some(mode),
            save_root: (!root.is_empty()).then(|| PathBuf::from(root)),
            backup_dir: (!backup.is_empty()).then(|| PathBuf::from(backup)),
            retention,
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_save_policy(&game_root, &profile, &overrides)
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("{profile}: save policy saved");
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}

