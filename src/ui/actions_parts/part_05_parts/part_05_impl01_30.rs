
impl SanAndreasModUi
{

    pub(super) fn confirm_source_for_mod(&mut self, mod_id: &str)
    {
        match confirm_mod_update_source(&self.game_root(), mod_id)
        {
            Ok(Some(source)) =>
            {
                self.status = format!(
                    "confirmed {} update source for {mod_id}; run Check updates",
                    source.kind
                );
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Ok(None) =>
            {
                self.status = format!("{mod_id} has no stored update source to confirm");
            }
            Err(err) => self.record_error(err),
        }
    }
}

