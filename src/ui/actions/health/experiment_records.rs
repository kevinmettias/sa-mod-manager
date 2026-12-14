//! Experiment records and the completion gate: exporting, verifying and refreshing them.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{verify_experiment, collect_completion_gate, export_experiment};

impl SanAndreasModUi
{

    pub(in crate::ui) fn verify_experiment_record_from_ui(&mut self)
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

impl SanAndreasModUi
{

    pub(in crate::ui) fn refresh_completion_gate(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_completion_gate(&game_root, &profile)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "completion gate: {} ok, {} attention, {} blocked, {} manual, {} unknown",
                    report.summary.ok,
                    report.summary.attention,
                    report.summary.blocked,
                    report.summary.manual,
                    report.summary.unknown
                );
                self.completion_gate = Some(report);
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn export_experiment_record(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match export_experiment(&game_root, &profile, None)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "experiment record written to {} (digest {})",
                    report.path, report.record.digest
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}
