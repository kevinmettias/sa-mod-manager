
impl SanAndreasModUi
{

    pub(super) fn request_restore_save_snapshot(&mut self, snapshot: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Restore save snapshot".to_string(),
            message: format!(
                "Overwrite live saves with snapshot `{snapshot}`? The current saves are copied first; a newer live save is refused unless 'Allow overwriting newer saves' is checked."
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreSave(snapshot.to_string()),
        });
    }
}

