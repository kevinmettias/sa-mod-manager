
impl SanAndreasModUi
{

    pub(super) fn verify_experiment_record_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Verify experiment record")
            .add_filter("Experiment record", &["json"])
            .pick_file()
        else {
            return;
        };
        let game_root = self.game_root();
        match verify_experiment(&game_root, &path)
        {
            Ok(report) if report.matches =>
            {
                self.status = format!(
                    "experiment record matches this environment ({})",
                    report.actual_digest
                );
                self.last_error = None;
            }
            Ok(report) =>
            {
                self.status = format!(
                    "experiment record does not match ({} difference(s))",
                    report.notes.len()
                );
                self.last_error = Some(report.notes.join("; "));
            }
            Err(err) => self.record_error(err),
        }
    }
}

