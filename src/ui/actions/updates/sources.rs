//! Detecting and confirming a mod's update source from its readme and notes.

use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, PendingConfirm, SanAndreasModUi,
};
use super::{UpdateDetectReport, detect_update_sources, DryRun, confirm_mod_update_source};

impl SanAndreasModUi
{

    /// Show a newly detected (unconfirmed) update source.
    pub(in crate::ui::actions) fn show_detected_update_source(&mut self, mod_id: &str, report: &UpdateDetectReport)
    {
        // The caller reports a scan that found no candidate itself.
        let Some(candidate) = report.candidates.first() else
        {
            return;
        };
        self.status = format!(
            "detected {} source for {mod_id} from {} (unconfirmed); confirm it before checking",
            candidate.source.kind, candidate.evidence
        );
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }

    }
}

impl SanAndreasModUi
{

    /// Scan one mod's readme/notes and store any Nexus/GitHub candidate
    /// unconfirmed. The user confirms it before a check queries it.
    pub(in crate::ui) fn detect_update_source_now(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        match detect_update_sources(&game_root, Some(mod_id), DryRun::Apply)
        {
            Ok(report) if report.candidates.is_empty() =>
            {
                self.status = report
                    .skipped
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("no update source found for {mod_id}"));
            }
            Ok(report)=> self.show_detected_update_source(mod_id, &report),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn confirm_source_for_mod(&mut self, mod_id: &str)
    {
        match confirm_mod_update_source(&self.game_root(), mod_id)
        {
            Ok(Some(source)) =>
            {
                self.status = format!(
                    "confirmed {} update source for {mod_id}; run Check updates",
                    source.kind
                );
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Ok(None) =>
            {
                self.status = format!("{mod_id} has no stored update source to confirm");
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn detect_all_update_sources_now(&mut self)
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

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_detect_all_update_sources(&mut self)
    {
        self.request_confirm(PendingConfirm {
            title: "Detect update sources".to_string(),
            message: "Scan every imported mod's readmes and notes for Nexus/GitHub links and \
                      store the candidates unconfirmed? No source is queried until you confirm it."
                .to_string(),
            confirm_label: "Detect".to_string(),
            action: ConfirmAction::DetectUpdateSources,
        });
    }
}
