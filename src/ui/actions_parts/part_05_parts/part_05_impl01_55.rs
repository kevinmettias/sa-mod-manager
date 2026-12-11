
impl SanAndreasModUi
{

    /// Persist the Health tab's update-check settings to the user config.
    /// Settings resolve once per process, so schedule and scope changes apply on
    /// the next manager start; the status says so.
    pub(super) fn save_update_check_settings(&mut self)
    {
        let updates = serde_json::json!({
            "update_check_scope": self.update.scope,
            "update_check_on_start": self.update.on_start,
            "update_check_interval_minutes": self.update.interval_minutes,
            "update_stop_on_error": self.update.stop_on_error,
        });
        match update_user_config(updates)
        {
            Ok(path) =>
            {
                self.last_error = None;
                self.status = format!(
                    "saved update-check settings to {}; restart the manager to apply \
                     schedule and scope",
                    path.display()
                );
            }
            Err(err) => self.record_error(err),
        }
    }
}

