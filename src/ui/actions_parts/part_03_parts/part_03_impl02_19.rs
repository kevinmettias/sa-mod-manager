
impl SanAndreasModUi
{

    /// Keep the profile's external-tool targets that involve this mod.
    fn step_targets_loaded(&mut self, mod_id: &str, report: ManualStepTargetReport)
    {
        let written: Vec<ManualStepTarget> = report
            .targets
            .into_iter()
            .filter(|target| target.providers.iter().any(|provider| provider == mod_id))
            .collect();
        self.last_error = None;
        self.status = format!(
            "{} declared external-tool target(s) for {mod_id}",
            written.len()
        );
        if let Some(details) = self.mod_info.as_mut()
        {
            details.step_targets = Some(written);
        }
    }
}

