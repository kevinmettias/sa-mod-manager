
impl SanAndreasModUi
{

    pub(super) fn request_recover_save_sessions(&mut self)
    {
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
                "Recover {active} interrupted save session(s)? Progress made in the game is \
                 captured as a recovered revision, then the pre-session live saves are restored."
            ),
            confirm_label: "Recover".to_string(),
            action: ConfirmAction::RecoverSaveSessions,
        });
    }
}

