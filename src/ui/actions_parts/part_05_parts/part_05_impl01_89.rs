
impl SanAndreasModUi
{

    pub(super) fn build_environment_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let options = CowBuildOptions {
            force: ForceMode::from_force(self.force_preflight),
            ..CowBuildOptions::default()
        };
        // Decide from the environment on disk, not from the cached status for
        // whichever profile was selected when the panel last loaded. A profile
        // switched to after its environment exists must rebuild, not call the
        // "build" path that refuses an existing deployment.
        let built = environment_status(&game_root, &profile)
            .map(|status| status.built)
            .unwrap_or(false);
        let label = if built
        {
            "rebuilding environment"
        }
        else
        {
            "building environment"
        };
        self.summaries.environment_verify = None;
        // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
        let progress = std::sync::Arc::new(std::sync::Mutex::new(
            None::<CowBuildProgress>,
        ));
        self.environment_progress = Some(progress.clone());
        let worker_progress = progress.clone();
        let repaint = ctx.clone();
        self.spawn_task(ctx, label, move || {
            let callback = |update: CowBuildProgress| {
                if let Ok(mut slot) = worker_progress.lock()
                {
                    *slot = Some(update);
                }
                repaint.request_repaint();
            };
            // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
            let callback_ref: &dyn Fn(CowBuildProgress) = &callback;
            let result = if built
            {
                rebuild_environment_with_options_and_progress(&game_root, &profile, options, Some(callback_ref))
            }
            else
            {
                build_environment_with_options_and_progress(&game_root, &profile, options, Some(callback_ref))
            };
            TaskResult::EnvironmentBuilt(result)
        });
    }
}

