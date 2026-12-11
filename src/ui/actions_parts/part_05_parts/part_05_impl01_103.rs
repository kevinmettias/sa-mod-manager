
impl SanAndreasModUi
{

    pub(super) fn rollback_mod_now(&mut self, mod_id: &str, key: &str)
    {
        let game_root = self.game_root();
        let _lock = match acquire_run_lock(&game_root)
        {
            Ok(lock) => lock,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        match restore_mod_version(&game_root, mod_id, key)
        {
            Ok(report)=> self.show_mod_version_restored(&game_root, mod_id, &report),
            Err(err) => self.record_error(err),
        }
    }
}

