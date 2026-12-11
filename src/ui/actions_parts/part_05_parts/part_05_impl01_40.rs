
impl SanAndreasModUi
{

    /// Show the finished managed launch and its save-session outcome.
    fn show_managed_launch(&mut self, report: &ManagedLaunchReport)
    {
        let mut status = match &report.launch
        {
            Ok(ManagedLaunchOutcome::Environment(launch)) => {
                format!("isolated environment exited (pid {})", launch.pid)
            }
            Ok(ManagedLaunchOutcome::Native { pid, exit_code }) => format!(
                "native run exited (pid {pid}{})",
                exit_code
                    .map(|code| format!(", exit {code}"))
                    .unwrap_or_default()
            ),
            Err(err) => format!("managed launch failed: {err}"),
        };
        match &report.ended
        {
            Ok(ended) =>
            {
                status.push_str(&format!(
                    "; save set {} captured {}{}{}",
                    ended.save_set,
                    ended.captured_revision,
                    if ended.live_restored
                    {
                        " and the previous live saves were restored"
                    }
                    else
                    {
                        ""
                    },
                    ended
                        .save_diff
                        .as_ref()
                        .map(|diff| format!(
                            " ({} added, {} changed, {} removed save file(s){})",
                            diff.added,
                            diff.changed,
                            diff.removed,
                            match (&diff.from_save, &diff.to_save) {
                                (Some(before), Some(after)) =>
                                    format!(
                                        "; money {} → {}, missions {} → {}",
                                        before
                                            .money
                                            .map(|money| format!("${money}"))
                                            .unwrap_or_else(|| "?".to_string()),
                                        after
                                            .money
                                            .map(|money| format!("${money}"))
                                            .unwrap_or_else(|| "?".to_string()),
                                        before
                                            .missions
                                            .map(|missions| missions.to_string())
                                            .unwrap_or_else(|| "?".to_string()),
                                        after
                                            .missions
                                            .map(|missions| missions.to_string())
                                            .unwrap_or_else(|| "?".to_string())
                                    ),
                                _ => String::new(),
                            }
                        ))
                        .unwrap_or_default()
                ));
            }
            Err(err) =>
            {
                status.push_str(&format!(
                    "; the save session could not be finalized: {err}"
                ));
            }
        }
        for warning in &report.warnings
        {
            status.push_str(&format!("; warning: {warning}"));
        }
        let failed = report.launch.is_err() || report.ended.is_err();
        self.launch.last_outcome = Some(status.clone());
        if failed
        {
            self.record_error(AppError::Tool(status));
        }
        else
        {
            self.status = status;
            self.last_error = None;
        }
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.refresh_environment();
    
    }
}

