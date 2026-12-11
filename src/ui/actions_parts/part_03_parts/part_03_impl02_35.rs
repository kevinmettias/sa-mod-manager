
impl SanAndreasModUi
{

    pub(super) fn create_baseline_now(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| create_baseline(&game_root));
        match result
        {
            Ok((path, count)) => {
                self.last_error = None;
                self.summaries.baseline =
                    Some(format!("baseline captured: {count} file(s) ({})", path.display()));
                self.status = "baseline captured".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

