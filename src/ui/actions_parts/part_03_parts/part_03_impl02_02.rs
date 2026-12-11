
impl SanAndreasModUi
{

    pub(super) fn request_remove_library_mod(&mut self, mod_id: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Remove from manager".to_string(),
            message: format!(
                "Remove `{mod_id}` from the manager library and every profile? Its folders move to trash and can be restored."
            ),
            confirm_label: "Remove".to_string(),
            action: ConfirmAction::RemoveLibraryMod(mod_id.to_string()),
        });
    }
}

