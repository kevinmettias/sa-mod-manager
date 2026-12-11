
impl SanAndreasModUi
{

    /// How the selected profile is launched: the journaled native run (the
    /// default) or its isolated copy-on-write environment.
    pub(super) fn deployment_mode(&self) -> DeploymentMode
    {
        return self
            .state
            .selected_profile
            .as_ref()
            .map(profile_deployment)
            .unwrap_or(DeploymentMode::Native);
    }
}

