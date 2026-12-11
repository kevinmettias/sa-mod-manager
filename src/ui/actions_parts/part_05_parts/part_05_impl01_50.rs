
impl SanAndreasModUi
{

    /// Build a reviewable plan for one mod (and its out-of-date dependencies).
    pub(super) fn plan_update_mod(&mut self, mod_id: &str)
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
        mod_id: Some(mod_id),
        include_dependencies: true,
        profile_only: false,
    })
        {
            Ok(plan) if plan.items.is_empty() =>
            {
                self.update.plan = None;
                self.status = format!(
                    "no update is available for {mod_id}; run Check updates first"
                );
            }
            Ok(plan) =>
            {
                self.status = format!("update plan: {} mod(s) ready for review", plan.items.len());
                self.update.plan_title = format!("Update {mod_id}");
                self.update.plan = Some(plan);
            }
            Err(err) => self.record_error(err),
        }
    }
}

