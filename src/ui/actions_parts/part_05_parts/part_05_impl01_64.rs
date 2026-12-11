
impl SanAndreasModUi
{

    pub(super) fn refresh_dev_package_now(&mut self, id: &str)
    {
        match refresh_local_package(&self.game_root(), id)
        {
            Ok(()) =>
            {
                self.status = format!("refreshed the baseline for {id}");
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

