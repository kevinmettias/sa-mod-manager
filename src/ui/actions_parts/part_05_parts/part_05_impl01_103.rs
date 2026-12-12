
impl SanAndreasModUi
{

    pub(super) fn rollback_mod_now(&mut self, mod_id: &str, key: &str)
    {
        let game_root = self.game_root();
        // Only the restore runs under the run lock: rebuilding the environment
        // afterwards takes the lock itself, and was refused while this held it.
        let restored = {
            let _lock = match acquire_run_lock(&game_root)
            {
                Ok(lock) => lock,
                Err(err) =>
                {
                    self.record_error(err);
                    return;
                }
            };
            restore_mod_version(&game_root, mod_id, key)
        };
        match restored
        {
            Ok(report)=> self.show_mod_version_restored(&game_root, mod_id, &report),
            Err(err) => self.record_error(err),
        }
    }
}

