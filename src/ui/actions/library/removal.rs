//! Removing a mod from the library after confirmation and showing what was removed.

use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, PendingConfirm, SanAndreasModUi,
};
use super::{ModRemoval, acquire_run_lock, remove_mod, LibraryRetention};

impl SanAndreasModUi
{

    /// Show the removed mod and refresh the library and trash views.
    pub(in crate::ui::actions) fn show_mod_removal(&mut self, removal: ModRemoval)
    {
        self.last_error = None;
        self.status = format!(
            "removed {}{}",
            removal.id,
            if removal.trash_batches.is_empty() {
                String::new()
            } else {
                " (restorable from trash)".to_string()
            }
        );
        self.refresh();
        self.refresh_trash();

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_remove_library_mod(&mut self, mod_id: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Remove from manager".to_string(),
            message: format!(
                "Remove `{mod_id}` from the manager library and every profile? Its folders move to trash and can be restored."
            ),
            confirm_label: "Remove".to_string(),
            action: ConfirmAction::RemoveLibraryMod(mod_id.to_string()),
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn remove_mod_from_library(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| remove_mod(&game_root, mod_id, LibraryRetention::Discard));
        match result
        {
            Ok(removal)=> self.show_mod_removal(removal),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_remove_mod(&mut self, mod_id: &str)
    {
        self.request_confirm(PendingConfirm { title: "Remove mod".to_string(), message: format!("Remove `{mod_id}` from profile `{}`? This is not undoable.", self.selected_profile), confirm_label: "Remove".to_string(), action: ConfirmAction::RemoveMod(mod_id.to_string()) });
    }
}
