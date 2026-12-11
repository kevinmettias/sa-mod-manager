
impl SanAndreasModUi
{

    pub(super) fn refresh_adopt(&mut self)
    {
        match collect_adopt_report(&self.game_root())
        {
            Ok(report) => {
                self.adopt_report = Some(report);
                self.last_error = None;
            }
            Err(err) => {
                self.adopt_report = None;
                self.last_error = Some(err.to_string());
            }
        }
    }
}

