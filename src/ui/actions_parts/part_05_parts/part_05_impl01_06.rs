
impl SanAndreasModUi
{

    /// Show whether the readme compatibility heuristic stored a verdict.
    fn show_compat_heuristic_stored(&mut self, mod_id: &str, config_path: &Path)
    {
        let stored = read_mod_config_json(config_path)
            .map(|config| config.game_compatibility.is_some())
            .unwrap_or(false);
        self.status = if stored
        {
            format!(
                "readme compatibility heuristic stored for {mod_id} (unconfirmed, warn-only)"
            )
        }
        else
        {
            format!("no game-version statement found in {mod_id}'s readmes")
        };
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    
    }
}

