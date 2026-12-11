
impl SanAndreasModUi
{

    pub(super) fn rollback_update_batch_now(&mut self, batch_id: &str)
    {
        let game_root = self.game_root();
        match rollback_update_batch(&game_root, batch_id, Redeployment::Redeploy)
        {
            Ok(report)=> self.show_update_rollback(&report),
            Err(err) => self.record_error(err),
        }
    }
}

