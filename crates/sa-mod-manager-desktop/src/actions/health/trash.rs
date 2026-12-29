//! Restorable trash: listing, restoring and emptying batches, and collecting old runs into it.

use super::super::super::window::{
    ConfirmAction, PendingConfirm, ManagerWindow,
};
use super::{GcReport, acquire_run_lock, run_gc, DEFAULT_GC_KEEP, DryRun, list_trash, restore_trash, ForceMode, empty_trash, human_bytes};

impl ManagerWindow
{

    /// Show the run-GC result and refresh the library and trash views.
    pub(in crate::actions) fn show_collected_runs(&mut self, report: &GcReport)
    {
        self.last_error = None;
        self.status = format!("collect: {}", report.summary());
        self.refresh();
        self.refresh_trash();

    }
}

impl ManagerWindow
{

    pub(crate) fn request_collect_old_runs(&mut self)
    {
        self.request_confirm(PendingConfirm {
            title: "Clean up old runs".to_string(),
            message: format!(
                "The records of all but the newest {DEFAULT_GC_KEEP} runs go into the trash. What has been in the trash for more than a week is deleted for good."
            ),
            confirm_label: "Clean up".to_string(),
            action: ConfirmAction::CollectOldRuns,
        });
    }

    pub(crate) fn collect_old_runs(&mut self)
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

impl ManagerWindow
{

    /// Load restorable trash batches for the Health tab. Reads only manifests and
    /// sizes, so it can run on demand rather than every frame.
    pub(crate) fn refresh_trash(&mut self)
    {
        self.trash_checked = true;
        match list_trash(&self.game_root())
        {
            Ok(batches) => {
                self.trash_batches = batches;
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn request_restore_trash(&mut self, batch_name: &str)
    {
        let Some(batch) = self
            .trash_batches
            .iter()
            .find(|batch| batch.name == batch_name)
        else {
            return;
        };
        let count = batch.entries.len();
        let replace = if self.force_trash_restore
        {
            ", replacing files that exist now"
        }
        else
        {
            ""
        };
        self.request_confirm(PendingConfirm {
            title: "Restore trash".to_string(),
            message: format!(
                "Restore {count} item(s) from trash batch `{batch_name}` to their original locations{replace}?"
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreTrash(batch_name.to_string()),
        });
    }
}

impl ManagerWindow
{

    /// Show a restored trash batch.
    pub(in crate::actions) fn show_trash_restored(&mut self, restored: usize)
    {
        self.last_error = None;
        self.status = format!("restored {restored} item(s) from trash");
        self.refresh();
        self.refresh_trash();

    }
}

impl ManagerWindow
{

    pub(crate) fn restore_trash_batch(&mut self, batch_name: &str)
    {
        let game_root = self.game_root();
        let force = self.force_trash_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_trash(&game_root, batch_name, ForceMode::from_force(force)));
        match result
        {
            Ok(restored)=> self.show_trash_restored(restored),
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn request_empty_trash(&mut self)
    {
        let count = self.trash_batches.len();
        self.request_confirm(PendingConfirm {
            title: "Empty trash".to_string(),
            message: format!(
                "Permanently delete {count} trash batch(es)? This cannot be undone."
            ),
            confirm_label: "Delete".to_string(),
            action: ConfirmAction::EmptyTrash,
        });
    }
}

impl ManagerWindow
{

    pub(crate) fn empty_trash_now(&mut self)
    {
        let game_root = self.game_root();
        match empty_trash(&game_root, None)
        {
            Ok((batches, bytes)) => {
                self.last_error = None;
                self.status = format!(
                    "emptied {batches} trash batch(es), freed {}",
                    human_bytes(bytes)
                );
                self.refresh_trash();
            }
            Err(err) => self.record_error(err),
        }
    }
}
