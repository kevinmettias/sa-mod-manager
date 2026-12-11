
impl SanAndreasModUi
{

    pub(super) fn preview_run_plan(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_run_plan(&game_root, &profile)
        {
            Ok(plan)=> self.show_run_plan(&plan),
            Err(err) => self.record_error(err),
        }
    }
}

