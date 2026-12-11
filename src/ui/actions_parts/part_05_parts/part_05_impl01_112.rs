
impl SanAndreasModUi
{

    pub(super) fn restore_save_snapshot_now(&mut self, snapshot: &str)
    {
        let Some(policy) = self.save_panel.policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let force = self.save_panel.force_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_save_snapshot(&game_root, &policy, snapshot, ForceMode::from_force(force)));
        match result
        {
            Ok(result) => {
                self.last_error = None;
                self.status = format!(
                    "restored {} file(s) from {}",
                    result.restored, result.snapshot
                );
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}

