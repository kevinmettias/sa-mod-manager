
impl SanAndreasModUi
{

    pub(super) fn request_remove_mod(&mut self, mod_id: &str)
    {
        self.request_confirm(PendingConfirm { title: "Remove mod".to_string(), message: format!("Remove `{mod_id}` from profile `{}`? This is not undoable.", self.selected_profile), confirm_label: "Remove".to_string(), action: ConfirmAction::RemoveMod(mod_id.to_string()) });
    }
}

