
impl SanAndreasModUi
{

    pub(super) fn request_prune_modloader(&mut self)
    {
        self.request_confirm(PendingConfirm {
            title: "Prune ModLoader profiles".to_string(),
            message: "Remove [Profiles.SAMM_*] sections for profiles that no longer exist? The edit is journaled and reversible.".to_string(),
            confirm_label: "Prune".to_string(),
            action: ConfirmAction::PruneModloaderProfiles,
        });
    }
}

