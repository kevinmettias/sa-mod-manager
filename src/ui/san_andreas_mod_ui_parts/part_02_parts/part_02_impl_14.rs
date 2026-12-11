
impl SanAndreasModUi
{

    /// Queue a destructive action for modal confirmation instead of running it.
    pub(super) fn request_confirm(&mut self, pending_confirm: PendingConfirm)
    {
        self.pending_confirm = Some(pending_confirm);
    }
}

