
impl SanAndreasModUi
{

    /// Show the finished VFS launch and any drift.
    fn show_vfs_launch(&mut self, report: &VfsLaunchReport)
    {
        let mut status = format!(
            "VFS launch exited (pid {}, exit {}) with {} directory mount(s)",
            report.pid, report.exit_code, report.directory_mounts
        );
        if !report.write_isolation_supported
        {
            status.push_str(
                "; write isolation is not supported, so existing-file writes are \
                 not protected",
            );
        }
        if !report.drift.is_empty()
        {
            status.push_str(&format!(
                "; {} library source(s) drifted",
                report.drift.len()
            ));
        }
        self.status = status.clone();
        self.last_error = if report.drift.is_empty()
        {
            None
        }
        else
        {
            Some(format!("VFS drift detected: {}", report.drift.join("; ")))
        };
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    
    }
}

