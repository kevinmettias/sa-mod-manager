
impl SanAndreasModUi
{

    pub(super) fn solve_load_order(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match apply_load_order(&game_root, &profile)
        {
            Ok(report)=> self.show_load_order_solved(&profile, &report),
            Err(err) => self.record_error(err),
        }
    }
}

