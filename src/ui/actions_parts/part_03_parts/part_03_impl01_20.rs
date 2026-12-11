
impl SanAndreasModUi
{

    pub(super) fn request_delete_profile(&mut self)
    {
        let profile = self.selected_profile.to_owned();
        self.request_confirm(PendingConfirm { title: "Delete profile".to_string(), message: format!("Delete profile `{profile}`? This is not undoable."), confirm_label: "Delete".to_string(), action: ConfirmAction::DeleteProfile(profile) });
    }
}

