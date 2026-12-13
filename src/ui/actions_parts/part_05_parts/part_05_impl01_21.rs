
impl SanAndreasModUi
{

    /// Apply the same safe fixes as `doctor --fix`: prune stale managed
    /// ModLoader profiles (journaled) and apply catalog fixes (IgnoreFiles and
    /// priority constraints) to the active profile. Never deletes mod files.
    pub(super) fn apply_doctor_fixes(&mut self)
    {
        let game_root = self.game_root();
        // These fixes are SA-specific (ModLoader profiles, IgnoreFiles,
        // per-folder priorities); other adapters use different mechanics.
        let sa_install = discover_install_at(&game_root)
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if !sa_install
        {
            self.status = "no SA-specific safe fixes apply to this install".to_string();
            return;
        }
        let profile = read_active_profile(&game_root);
        let result = (|| -> Result<Vec<String>, AppError> {
            let mut notes = Vec::new();
            let prune = prune_stale_managed_profiles(&game_root)?;
            if let Some(content) = prune.rendered
            {
                let run_lock = acquire_run_lock(&game_root)?;
                let ini = game_root.join("modloader").join("modloader.ini");
                let journal = rewrite_game_file_journaled(
                    &run_lock,
                    GameFileRewrite {
                        game_root: &game_root,
                        path: &ini,
                        content: &content,
                        description: "modloader-prune",
                    },
                )?;
                notes.push(format!(
                    "pruned stale ModLoader profiles (journal {})",
                    journal.display()
                ));
            }
            let apply_compat_fixes_value = apply_compat_fixes(&game_root, &profile);
            notes.extend(apply_compat_fixes_value?);
            return Ok(notes);
        })();
        match result
        {
            Ok(notes)=> self.show_doctor_fixes(&profile, notes),
            Err(err) => self.record_error(err),
        }
    }
}

