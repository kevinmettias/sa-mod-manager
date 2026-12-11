
impl SanAndreasModUi
{

    pub(super) fn request_delete_environment(&mut self)
    {
        let profile = self.selected_profile.clone();
        let built = self
            .environment
            .as_ref()
            .map(|(name, status)| name == &profile && status.built)
            .unwrap_or(false);
        if !built
        {
            self.status = "no environment to delete".to_string();
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Delete isolated environment".to_string(),
            message: format!(
                "Move the copy-on-write environment for `{profile}` to the manager trash? \
                 The base install is untouched, and the environment can be rebuilt."
            ),
            confirm_label: "Delete".to_string(),
            action: ConfirmAction::DeleteEnvironment(profile),
        });
    }
}

