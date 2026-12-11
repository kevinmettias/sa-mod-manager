
impl SanAndreasModUi
{

    fn persist_mod_meta(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        if let Err(err) = write_mod_meta(&state_root, &self.mod_meta)
        {
            self.record_error(err);
        }
    }
}

