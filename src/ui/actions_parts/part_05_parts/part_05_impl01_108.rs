
impl SanAndreasModUi
{

    pub(super) fn refresh_saves(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let policy = resolve_save_policy(&game_root, &profile, &SavePolicyOverrides::default());
        let saves = match &policy.save_root
        {
            // Match the CLI: scan for the install's adapter (SA slots vs GTA IV
            // SGTA4xx / Saints Row), not the SA pattern only.
            Some(root) => scan_saves_for_adapter(root, policy.adapter).unwrap_or_default(),
            None => Vec::new(),
        };
        self.save_panel.policy = Some(policy.clone());
        self.save_panel.snapshots = list_save_snapshots(&policy.backup_dir);
        self.inputs.save.mode = policy.mode.label().to_string();
        self.inputs.save.root_input = policy
            .save_root
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.inputs.save.backup_dir_input = policy.backup_dir.display().to_string();
        self.inputs.save.retention_input = policy.retention.to_string();
        self.save_panel.files = saves;
        self.save_panel.provenance = save_history(&game_root);
    }
}

