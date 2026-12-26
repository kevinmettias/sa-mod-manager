//! Managed save sessions: listing them and recovering interrupted ones.

use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, PendingConfirm, SanAndreasModUi,
};
use super::{SaveSessionRecovery, list_sessions, list_save_sets, recover_save_sessions};

impl SanAndreasModUi
{

    /// Show how many interrupted save sessions recovery completed.
    pub(in crate::ui::actions) fn show_sessions_recovered(&mut self, reports: &[SaveSessionRecovery])
    {
        let recovered = reports.iter().filter(|report| return report.finished).count();
        self.status = format!("recovered {recovered} save session(s)");
        for report in reports.iter().filter(|report| return !report.finished)
        {
            self.status.push_str(&format!("; {} was left open: {}", report.session_id, report.notes.join("; ")));
        }
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn refresh_save_sessions(&mut self)
    {
        self.save_panel.sessions = list_sessions(&self.game_root());
        self.save_panel.sets = list_save_sets(&self.game_root()).unwrap_or_default();
        self.save_panel.detail = None;
        self.save_panel.diff_from = None;
        self.save_panel.diff_to = None;
        self.save_panel.diff_report = None;
        self.save_panel.sessions_checked = true;
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_recover_save_sessions(&mut self)
    {
        if self.launch.managed.is_some()
        {
            self.status = "a game is running with its saves; they are kept when it exits".to_string();
            return;
        }
        let active = self
            .save_panel
            .sessions
            .iter()
            .filter(|session| session.state != "finalized")
            .count();
        if active == 0
        {
            self.status = "no interrupted save session".to_string();
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Recover interrupted save session".to_string(),
            message: format!(
                "Recover {active} interrupted save session(s)? Progress made in the game becomes \
                 the save set's newest revision. Saves that no save set has are put back."
            ),
            confirm_label: "Recover".to_string(),
            action: ConfirmAction::RecoverSaveSessions,
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn recover_save_sessions_now(&mut self)
    {
        match recover_save_sessions(&self.game_root())
        {
            Ok(reports)=> self.show_sessions_recovered(&reports),
            Err(err) => self.record_error(err),
        }
    }
}
