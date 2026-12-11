
impl SanAndreasModUi
{

    pub(super) fn request_restore_trash(&mut self, batch_name: &str)
    {
        let Some(batch) = self
            .trash_batches
            .iter()
            .find(|batch| batch.name == batch_name)
        else {
            return;
        };
        let count = batch.entries.len();
        let replace = if self.force_trash_restore
        {
            ", replacing files that exist now"
        }
        else
        {
            ""
        };
        self.request_confirm(PendingConfirm {
            title: "Restore trash".to_string(),
            message: format!(
                "Restore {count} item(s) from trash batch `{batch_name}` to their original locations{replace}?"
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreTrash(batch_name.to_string()),
        });
    }
}

