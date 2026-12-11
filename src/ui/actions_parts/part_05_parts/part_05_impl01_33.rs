
impl SanAndreasModUi
{

    pub(super) fn refresh_update_status(&mut self)
    {
        self.update.status = Some(read_update_cache(&self.game_root()));
        self.update.batches = list_update_batches(&self.game_root()).unwrap_or_default();
        self.update.last_batch = self.update.batches.first().cloned();
    }
}

