
impl SanAndreasModUi
{

    pub(super) fn request_rollback_update_batch(&mut self)
    {
        let Some(batch) = self.update.last_batch.as_ref() else {
            self.status = "no update batch to roll back".to_string();
            return;
        };
        let batch_id = batch.batch_id.clone();
        self.request_rollback_batch_id(&batch_id);
    }
}

