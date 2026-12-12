
impl SanAndreasModUi
{

    /// Run the configured on-start/interval check. Both default to off, so this
    /// is inert unless the config opts in.
    pub(super) fn maybe_auto_check_updates(&mut self, ctx: &egui::Context)
    {
        if !self.update.auto_check_started
        {
            self.update.auto_check_started = true;
            self.update.last_check = Some(Instant::now());
            if crate::settings::is_update_check_on_start()
            {
                self.check_updates_now(ctx);
            }
            return;
        }
        if self.is_busy()
        {
            return;
        }
        let Some(interval) = crate::settings::update_check_interval() else {
            return;
        };
        let due = self
            .update.last_check
            .map(|last| last.elapsed() >= interval)
            .unwrap_or(true);
        if due
        {
            self.update.last_check = Some(Instant::now());
            self.check_updates_now(ctx);
        }
    }
}

