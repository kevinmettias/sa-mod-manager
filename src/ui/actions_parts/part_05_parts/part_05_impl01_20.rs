
impl SanAndreasModUi
{

    pub(super) fn recover_install_now(&mut self)
    {
        let game_root = self.game_root();
        match recover_interrupted_install(&game_root)
        {
            Ok(Some(txid))=> self.show_install_recovered(&txid),
            Ok(None) => {
                self.status = "no interrupted install to recover".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

