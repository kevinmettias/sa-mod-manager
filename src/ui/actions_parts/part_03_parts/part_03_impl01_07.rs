
impl SanAndreasModUi
{

    /// Release the run context once the exit cleanup has succeeded.
    fn record_cleanup_after_exit(&mut self)
    {
            self.pending_journal = None;
            // Cleanup is done; release the session-long run lock.
            self.active_run = None;
            self.refresh_pending_runs();
            self.status = "game exited; cleaned temporary files".to_string();
        
    }
}

