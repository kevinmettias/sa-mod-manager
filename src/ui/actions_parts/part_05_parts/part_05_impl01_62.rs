
impl SanAndreasModUi
{

    pub(super) fn request_unlink_dev_package(&mut self, id: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Unlink development package".to_string(),
            message: format!(
                "Remove `{id}` from every profile and move its local package record and mod \
                 config to the manager trash? The developer source folder is never touched."
            ),
            confirm_label: "Unlink".to_string(),
            action: ConfirmAction::UnlinkDevPackage(id.to_string()),
        });
    }
}

