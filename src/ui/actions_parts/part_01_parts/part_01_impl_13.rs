
impl SanAndreasModUi
{

    /// Write this profile's ModLoader priority overrides into modloader.ini's
    /// active-profile Priority section.
    pub(super) fn apply_modloader_priorities(&mut self)
    {
        let game_root = self.game_root();
        let run_lock = match acquire_run_lock(&game_root)
        {
            Ok(lock) => lock,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        match apply_modloader_priorities(&run_lock, &game_root, &self.modloader_overrides)
        {
            Ok(()) => {
                self.last_error = None;
                self.status = "applied ModLoader priorities to modloader.ini".to_string();
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

