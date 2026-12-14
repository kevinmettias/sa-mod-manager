//! Detecting and clearing a mod's readme compatibility verdict.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{Path, read_mod_config_json, state_directory, safe_name, apply_readme_compat_heuristic, set_mod_game_compatibility};

impl SanAndreasModUi
{

    /// Show whether the readme compatibility heuristic stored a verdict.
    pub(in crate::ui::actions) fn show_compat_heuristic_stored(&mut self, mod_id: &str, config_path: &Path)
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

impl SanAndreasModUi
{

    pub(in crate::ui) fn detect_mod_compat(&mut self, mod_id: &str)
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

impl SanAndreasModUi
{

    pub(in crate::ui) fn clear_mod_compat(&mut self, mod_id: &str)
    {
        match set_mod_game_compatibility(&self.game_root(), mod_id, None)
        {
            Ok(_) =>
            {
                self.status = format!("cleared compatibility metadata for {mod_id}");
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}
