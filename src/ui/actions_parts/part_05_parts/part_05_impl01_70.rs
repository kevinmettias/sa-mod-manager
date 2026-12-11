
impl SanAndreasModUi
{

    pub(super) fn refresh_save_sessions(&mut self)
    {
        self.save_panel.sessions = list_sessions(&self.game_root());
        self.save_panel.sets = list_save_sets(&self.game_root()).unwrap_or_default();
        self.save_panel.detail = None;
        self.save_panel.diff_from = None;
        self.save_panel.diff_to = None;
        self.save_panel.diff_report = None;
        self.save_panel.sessions_checked = true;
    }
}

