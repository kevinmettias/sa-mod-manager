//! The doctor and bootstrap reports, their safe fixes, and recovering an interrupted install.

use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, PendingConfirm, SanAndreasModUi,
};
use super::{collect_doctor_report, collect_bootstrap_report, interrupted_install, recover_interrupted_install, read_active_profile, acquire_run_lock, apply_safe_doctor_fixes};

impl SanAndreasModUi
{

    /// Show a recovered interrupted install and refresh the library and doctor views.
    pub(in crate::ui::actions) fn show_install_recovered(&mut self, txid: &str)
    {
        self.last_error = None;
        self.status = format!("recovered interrupted install {txid}");
        self.refresh();
        self.refresh_doctor();

    }
}

impl SanAndreasModUi
{

    /// Show the safe doctor fixes that were applied.
    pub(in crate::ui::actions) fn show_doctor_fixes(&mut self, profile: &str, notes: Vec<String>)
    {
        self.last_error = None;
        self.status = if notes.is_empty() {
            "no safe doctor fixes were needed".to_string()
        } else {
            format!("fixed {}: {}", profile, notes.join("; "))
        };
        self.refresh();
        self.refresh_doctor();

    }
}

impl SanAndreasModUi
{

    /// Recompute the doctor report on demand. The Health tab calls this when it is
    /// opened or when the user presses Refresh; other views never pay the cost.
    pub(in crate::ui) fn refresh_doctor(&mut self)
    {
        match collect_doctor_report(&self.game_root())
        {
            Ok(report) => {
                self.doctor = Some(report);
                self.last_error = None;
            }
            Err(err) => {
                self.doctor = None;
                self.last_error = Some(err.to_string());
            }
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn refresh_bootstrap(&mut self)
    {
        self.bootstrap_report = Some(collect_bootstrap_report(&self.game_root()));
    }
}

impl SanAndreasModUi
{

    /// Roll back a permanently-installing transaction that crashed mid-way
    /// (the CLI's `recover`). Asks first; the journal drives the rollback.
    pub(in crate::ui) fn request_recover_install(&mut self)
    {
        let game_root = self.game_root();
        match interrupted_install(&game_root)
        {
            Ok(Some(lock)) => self.request_confirm(PendingConfirm {
                title: "Recover interrupted install".to_string(),
                message: format!(
                    "Roll back transaction {} from its journal and clear the install lock? \
                     The game folder returns to its pre-install state.",
                    lock.txid
                ),
                confirm_label: "Recover".to_string(),
                action: ConfirmAction::RecoverInstall,
            }),
            Ok(None) => self.status = "no interrupted install to recover".to_string(),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn recover_install_now(&mut self)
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

impl SanAndreasModUi
{

    /// Apply the same safe fixes as `doctor --fix`: prune stale managed
    /// ModLoader profiles (journaled) and apply catalog fixes (IgnoreFiles and
    /// priority constraints) to the active profile. Never deletes mod files.
    pub(in crate::ui) fn apply_doctor_fixes(&mut self)
    {
        let game_root = self.game_root();
        // These fixes are SA-specific (ModLoader profiles, IgnoreFiles,
        // per-folder priorities); other adapters use different mechanics.
        let context = crate::game::GameContext::resolve(&game_root);
        let sa_install = context.has_modloader_runtime();
        if !sa_install
        {
            self.status = "no game-specific safe fixes apply to this install".to_string();
            return;
        }
        let loader_label = crate::model::ContentCategory::viewer_label(
            crate::model::ContentViewerKind::LoaderFolders,
            "Loader",
        );
        let profile = read_active_profile(&game_root);
        // The same locked steps as `doctor --fix`: the lock is held from before
        // modloader.ini is read through the profile edits.
        let result = acquire_run_lock(&game_root).and_then(|run_lock| {
            let fixes = apply_safe_doctor_fixes(&game_root, &profile, &run_lock)?;
            let mut notes = Vec::new();
            if let Some(journal) = &fixes.prune_journal
            {
                notes.push(format!(
                    "pruned stale {loader_label} profiles (journal {})",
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
