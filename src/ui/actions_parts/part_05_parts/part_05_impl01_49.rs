
impl SanAndreasModUi
{

    /// Build a reviewable, profile-scoped update plan from the last check. The
    /// review modal decides whether to apply it; nothing is downloaded here.
    pub(super) fn plan_update_all(&mut self)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    })
        {
            Ok(plan) if plan.items.is_empty() =>
            {
                self.update.plan = None;
                self.status =
                    "no updates available for this profile; run Check updates first".to_string();
            }
            Ok(plan) =>
            {
                self.status = format!("update plan: {} mod(s) ready for review", plan.items.len());
                self.update.plan_title = "Update all".to_string();
                self.update.plan = Some(plan);
            }
            Err(err) => self.record_error(err),
        }
    }
}

