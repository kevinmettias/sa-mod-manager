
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
        // The same locked steps as `doctor --fix`: the lock is held from before
        // modloader.ini is read through the profile edits.
        let result = acquire_run_lock(&game_root).and_then(|run_lock| {
            let fixes = apply_safe_doctor_fixes(&game_root, &profile, &run_lock)?;
            let mut notes = Vec::new();
            if let Some(journal) = &fixes.prune_journal
            {
                notes.push(format!(
                    "pruned stale ModLoader profiles (journal {})",
                    journal.display()
                ));
            }
            notes.extend(fixes.fixed);
            return Ok(notes);
        });
        match result
        {
            Ok(notes)=> self.show_doctor_fixes(&profile, notes),
            Err(err) => self.record_error(err),
        }
    }
}

