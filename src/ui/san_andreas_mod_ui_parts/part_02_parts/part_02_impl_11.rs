
impl SanAndreasModUi
{

    fn apply_task_result(&mut self, result: TaskResult)
    {
        match result
        {
            TaskResult::Import(result) => self.set_action_result(
                "imported package",
                result.map(|_| "imported package".into()),
            ),
            TaskResult::Analyze(result) => self.apply_analysis(result.map(|report| *report)),
            TaskResult::Play(result) => self.apply_play(result),
            TaskResult::UpdateCheck(result) => self.apply_update_check(result),
            TaskResult::UpdateApply(result) => self.apply_update_apply(result),
            TaskResult::EnvironmentBuilt(result) => self.apply_environment_built(result),
            TaskResult::EnvironmentVerified(result) => {
                self.apply_environment_verified(result)
            }
            TaskResult::EnvironmentLaunched(result) => {
                self.apply_environment_launched(result)
            }
            TaskResult::DisplayRefreshed(result) => match result
            {
                Ok(report) => {
                    if let Err(err) = self.reload_state()
                    {
                        self.record_error(err);
                    }
                    else
                    {
                        self.status = format!(
                            "metadata: {} refreshed, {} skipped, {} error(s)",
                            report.refreshed.len(),
                            report.skipped.len(),
                            report.errors.len()
                        );
                    }
                }
                Err(err) => self.record_error(err),
            },
            TaskResult::VortexImported(result) => match result
            {
                Ok(report) => {
                    if let Err(err) = self.reload_state()
                    {
                        self.record_error(err);
                    }
                    else
                    {
                        self.status = format!(
                            "Vortex: {} imported, {} skipped, {} failed",
                            report.imported, report.skipped, report.failed
                        );
                    }
                }
                Err(err) => self.record_error(err),
            },
        }
    }
}

