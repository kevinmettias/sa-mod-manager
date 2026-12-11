
impl SanAndreasModUi
{

    pub(super) fn request_detect_all_update_sources(&mut self)
    {
        self.request_confirm(PendingConfirm {
            title: "Detect update sources".to_string(),
            message: "Scan every imported mod's readmes and notes for Nexus/GitHub links and \
                      store the candidates unconfirmed? No source is queried until you confirm it."
                .to_string(),
            confirm_label: "Detect".to_string(),
            action: ConfirmAction::DetectUpdateSources,
        });
    }
}

