
impl SanAndreasModUi
{

    /// Record the selected folder in the instance registry so it can be switched
    /// to by id later (`games --register` from the UI).
    pub(super) fn register_current_install(&mut self)
    {
        let game_root = self.game_root();
        let Some(install) = discover_install_at(&game_root) else {
            self.status = "no supported game install at the selected folder".to_string();
            return;
        };
        match register_installs(std::slice::from_ref(&install))
        {
            Ok(Some(path)) => {
                self.last_error = None;
                self.status = format!(
                    "registered {} in {}",
                    install.display_name,
                    path.display()
                );
            }
            Ok(None) => {
                self.status =
                    "install registry unavailable (no manager config directory)".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

