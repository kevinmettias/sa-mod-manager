
impl SanAndreasModUi
{

    /// Prune captured versions and old update records into restorable trash.
    pub(super) fn prune_updates(&mut self, dry_run: bool)
    {
        match prune_update_state(
            &self.game_root(),
            self.update.keep_versions,
            PRUNE_RECORD_LIMIT,
            DryRun::from_dry_run(dry_run),
        )
        {
            Ok(report) =>
            {
                self.status = format!(
                    "update prune{}: {} version(s), {} plan(s), {} batch(es), {}",
                    if dry_run { " (dry run)" } else { "" },
                    report.removed.versions,
                    report.removed.plans,
                    report.removed.batches,
                    human_bytes(report.bytes_freed)
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

