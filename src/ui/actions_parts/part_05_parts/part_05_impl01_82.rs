
impl SanAndreasModUi
{

    /// Run preflight for a resolved set and start the environment managed
    /// launch, or queue the external-change confirmation first.
    fn try_continue_managed_launch(
        &mut self,
        ctx: &egui::Context,
        plan: ManagedLaunchPlan,
    ) -> bool
    {
        return self.try_queue_managed_launch(
            ctx,
            ManagedLaunchPlan {
                target: ManagedLaunchTarget {
                    backend: ManagedBackend::Environment,
                    native: None,
                },
                ..plan
            },
        );
    }
}

