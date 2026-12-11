
impl SanAndreasModUi
{

    pub(super) fn clear_mod_compat(&mut self, mod_id: &str)
    {
        match set_mod_game_compatibility(&self.game_root(), mod_id, None)
        {
            Ok(_) =>
            {
                self.status = format!("cleared compatibility metadata for {mod_id}");
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

