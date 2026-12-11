
impl SanAndreasModUi
{

    pub(super) fn recover_save_sessions_now(&mut self)
    {
        match recover_save_sessions(&self.game_root())
        {
            Ok(reports)=> self.show_sessions_recovered(&reports),
            Err(err) => self.record_error(err),
        }
    }
}

