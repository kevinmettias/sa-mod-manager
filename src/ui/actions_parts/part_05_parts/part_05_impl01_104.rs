
impl SanAndreasModUi
{

    pub(super) fn restore_trash_batch(&mut self, batch_name: &str)
    {
        let game_root = self.game_root();
        let force = self.force_trash_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_trash(&game_root, batch_name, ForceMode::from_force(force)));
        match result
        {
            Ok(restored)=> self.show_trash_restored(restored),
            Err(err) => self.record_error(err),
        }
    }
}

