
impl SanAndreasModUi
{

    pub(super) fn check_baseline_now(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| diff_baseline(&game_root));
        match result
        {
            Ok(Some(diff))=> self.show_baseline_diff(&diff),
            Ok(None) => {
                self.summaries.baseline = Some("no baseline yet".to_string());
            }
            Err(err) => self.record_error(err),
        }
    }
}

