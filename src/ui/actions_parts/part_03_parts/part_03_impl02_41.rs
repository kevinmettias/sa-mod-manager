
impl SanAndreasModUi
{

    pub(super) fn collect_old_runs(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| run_gc(&game_root, DEFAULT_GC_KEEP, DryRun::Apply));
        match result
        {
            Ok(report)=> self.show_collected_runs(&report),
            Err(err) => self.record_error(err),
        }
    }
}

