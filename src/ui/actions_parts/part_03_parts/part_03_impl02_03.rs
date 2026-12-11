
impl SanAndreasModUi
{

    pub(super) fn remove_mod_from_library(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| remove_mod(&game_root, mod_id, LibraryRetention::Discard));
        match result
        {
            Ok(removal)=> self.show_mod_removal(removal),
            Err(err) => self.record_error(err),
        }
    }
}

