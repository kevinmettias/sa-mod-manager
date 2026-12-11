
impl SanAndreasModUi
{

    pub(super) fn request_empty_trash(&mut self)
    {
        let count = self.trash_batches.len();
        self.request_confirm(PendingConfirm {
            title: "Empty trash".to_string(),
            message: format!(
                "Permanently delete {count} trash batch(es)? This cannot be undone."
            ),
            confirm_label: "Delete".to_string(),
            action: ConfirmAction::EmptyTrash,
        });
    }
}

