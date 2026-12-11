
impl SanAndreasModUi
{

    pub(super) fn request_cleanup_record(&mut self, record: PendingRunRecord)
    {
        self.request_confirm(PendingConfirm { title: "Clean temporary files".to_string(), message: "Roll back this run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean".to_string(), action: ConfirmAction::CleanRunRecord(record) });
    }
}

