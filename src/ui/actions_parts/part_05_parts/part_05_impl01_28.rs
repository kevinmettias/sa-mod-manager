
impl SanAndreasModUi
{

    pub(super) fn detect_mod_compat(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let config_path = state_directory(&game_root)
            .join("mods")
            .join(safe_name(mod_id))
            .join("mod.json");
        let config = match read_mod_config_json(&config_path)
        {
            Ok(config) => config,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let Some(source_root) = config.source_root.clone().filter(|path| path.is_dir()) else {
            self.status = format!("{mod_id} has no extracted source to scan");
            return;
        };
        match apply_readme_compat_heuristic(&game_root, mod_id, &source_root)
        {
            Ok(())=> self.show_compat_heuristic_stored(mod_id, &config_path),
            Err(err) => self.record_error(err),
        }
    }
}

