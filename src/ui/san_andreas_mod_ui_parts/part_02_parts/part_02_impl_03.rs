
impl SanAndreasModUi
{

    pub(super) fn refresh(&mut self)
    {
        match self.reload_state()
        {
            Ok(()) => {
                self.status = self
                    .pending_cleanup_summary()
                    .unwrap_or_else(|| "ready".to_string());
            }
            Err(err) => self.status = err.to_string(),
        }
    }
}

