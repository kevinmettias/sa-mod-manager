
impl SanAndreasModUi
{

    pub(super) fn request_rollback_mod(&mut self, mod_id: &str, key: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Roll back mod version".to_string(),
            message: format!(
                "Restore imported mod {mod_id} from captured version {key}? The current version is captured first, so this is reversible; an active profile environment is rebuilt."
            ),
            confirm_label: "Roll back".to_string(),
            action: ConfirmAction::RollbackMod {
                mod_id: mod_id.to_string(),
                key: key.to_string(),
            },
        });
    }
}

