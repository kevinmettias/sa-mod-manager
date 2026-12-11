
impl SanAndreasModUi
{

    pub(super) fn detect_all_update_sources_now(&mut self)
    {
        let game_root = self.game_root();
        match detect_update_sources(&game_root, None, DryRun::Apply)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "detected {} unconfirmed update source(s); {} mod(s) had none",
                    report.written.len(),
                    report.skipped.len()
                );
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

