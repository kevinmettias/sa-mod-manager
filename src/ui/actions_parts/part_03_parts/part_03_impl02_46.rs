
impl SanAndreasModUi
{

    pub(super) fn request_cleanup_finished(&mut self)
    {
        self.request_confirm(PendingConfirm { title: "Clean finished runs".to_string(), message: "Roll back every finished run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean finished".to_string(), action: ConfirmAction::CleanFinishedRuns });
    }
}

