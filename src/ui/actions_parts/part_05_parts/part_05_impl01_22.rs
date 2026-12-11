
impl SanAndreasModUi
{

    /// Load restorable trash batches for the Health tab. Reads only manifests and
    /// sizes, so it can run on demand rather than every frame.
    pub(super) fn refresh_trash(&mut self)
    {
        self.trash_checked = true;
        match list_trash(&self.game_root())
        {
            Ok(batches) => {
                self.trash_batches = batches;
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

