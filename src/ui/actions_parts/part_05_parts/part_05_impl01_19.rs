
impl SanAndreasModUi
{

    /// Roll back a permanently-installing transaction that crashed mid-way
    /// (the CLI's `recover`). Asks first; the journal drives the rollback.
    pub(super) fn request_recover_install(&mut self)
    {
        let game_root = self.game_root();
        match interrupted_install(&game_root)
        {
            Ok(Some(lock)) => self.request_confirm(PendingConfirm {
                title: "Recover interrupted install".to_string(),
                message: format!(
                    "Roll back transaction {} from its journal and clear the install lock? \
                     The game folder returns to its pre-install state.",
                    lock.txid
                ),
                confirm_label: "Recover".to_string(),
                action: ConfirmAction::RecoverInstall,
            }),
            Ok(None) => self.status = "no interrupted install to recover".to_string(),
            Err(err) => self.record_error(err),
        }
    }
}

