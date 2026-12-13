
impl SanAndreasModUi
{

    pub(super) fn apply_pending_update_plan(&mut self, ctx: &egui::Context)
    {
        let Some(plan) = self.update.plan.take() else {
            return;
        };
        if self.is_busy()
        {
            self.update.plan = Some(plan);
            return;
        }
        let game_root = self.game_root();
        let plan_id = plan.plan_id.clone();
        // this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
        let progress = std::sync::Arc::new(std::sync::Mutex::new(
            None::<UpdateApplyProgress>,
        ));
        let worker_progress = progress.clone();
        self.update.progress = Some(progress);
        self.spawn_task(ctx, "applying updates", move || {
            let callback = |update: UpdateApplyProgress| {
                if let Ok(mut slot) = worker_progress.lock()
                {
                    *slot = Some(update);
                }
            };
            TaskResult::UpdateApply(apply_update_plan(UpdateApplyRequest {
                game_root: &game_root,
                plan_id: &plan_id,
                archives: &BTreeMap::new(),
                redeploy: true,
                stop_on_error: crate::settings::is_update_stop_on_error(),
                progress: Some(&callback),
            }))
        });
    }
}

