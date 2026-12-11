
impl SanAndreasModUi
{

    pub(super) fn empty_trash_now(&mut self)
    {
        let game_root = self.game_root();
        match empty_trash(&game_root, None)
        {
            Ok((batches, bytes)) => {
                self.last_error = None;
                self.status = format!(
                    "emptied {batches} trash batch(es), freed {}",
                    human_bytes(bytes)
                );
                self.refresh_trash();
            }
            Err(err) => self.record_error(err),
        }
    }
}

