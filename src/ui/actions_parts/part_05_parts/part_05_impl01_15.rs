
impl SanAndreasModUi
{

    pub(super) fn refresh_bootstrap(&mut self)
    {
        self.bootstrap_report = Some(collect_bootstrap_report(&self.game_root()));
    }
}

