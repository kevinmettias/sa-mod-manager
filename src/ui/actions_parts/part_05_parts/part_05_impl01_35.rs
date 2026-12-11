
impl SanAndreasModUi
{

    pub(super) fn request_rollback_batch_id(&mut self, batch_id: &str)
    {
        let Some(batch) = self
            .update.batches
            .iter()
            .find(|batch| batch.batch_id == batch_id)
            .or_else(|| {
                self.update.last_batch
                    .as_ref()
                    .filter(|batch| batch.batch_id == batch_id)
            })
        else
        {
            self.status = format!("batch {batch_id} is not loaded");
            return;
        };
        let applied: Vec<String> = batch
            .items
            .iter()
            .filter(|item| item.status.starts_with("applied"))
            .map(|item| item.mod_id.clone())
            .collect();
        if applied.is_empty()
        {
            self.status = format!("batch {batch_id} has no applied mods");
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Roll back update batch".to_string(),
            message: format!(
                "Restore {} mod(s) from batch `{batch_id}` to their captured versions? The \
                 active profile's environment is rebuilt when it contains them.",
                applied.len()
            ),
            confirm_label: "Roll back".to_string(),
            action: ConfirmAction::RollbackUpdateBatch(batch_id.to_string()),
        });
    }
}

