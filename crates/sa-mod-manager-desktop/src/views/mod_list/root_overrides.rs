//! Per-profile install-root overrides: disable or retarget a single root.

use crate::actions::{ProfileRootTargetEdit, ProfileRootToggle};
use crate::workspace::ProfileRootEnabledState;
use eframe::egui;
use super::super::hint::Explained;
use super::super::hints;
use super::super::page_parts::{counted, text_field};
use super::super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::{ProfileModEntry, ModInstallRootJson, ProfileRootOverride};

pub(in crate::views) const ROOT_OVERRIDE_TARGET_WIDTH: f32 = 180.0;

impl ManagerWindow
{
    /// Per-profile install-root overrides (disable or retarget a single root),
    /// previously reachable only via `profile-root`/`profile-root-target`.
    pub(in crate::views) fn profile_root_overrides_panel(&mut self, ui: &mut egui::Ui, entries: &[ProfileModEntry])
    {
        let mods = self.state.mods.to_vec();
        let has_any = entries.iter().any(|entry| {
            mods.iter()
                .any(|item| item.config.id == entry.id && !item.config.install_roots.is_empty())
        });
        if !has_any
        {
            ui.weak("No mod of this profile has folders of its own.");
            return;
        }
        ui.label("Disable or retarget individual install roots for this profile without editing the mod.").explained(&hints::mods::ONE_PROFILE_ONLY);
        for entry in entries
        {
            let Some(item) = mods.iter().find(|item| item.config.id == entry.id) else {
                continue;
            };
            if item.config.install_roots.is_empty()
            {
                continue;
            }
            let places = counted(item.config.install_roots.len(), "root", "roots");
            egui::CollapsingHeader::new(format!("{} — {places}", entry.id))
            .id_salt(format!("root_overrides_{}", entry.id))
            .show(ui, |ui| {
                for root in &item.config.install_roots
                {
                    self.profile_root_override_row(ui, &entry.id, entry, root);
                }
            })
            .header_response
            .explained(hints::mods::MODS_FOLDERS.named(&entry.id).now(places));
        }
    }

    pub(in crate::views) fn profile_root_override_row(
        &mut self,
        ui: &mut egui::Ui,
        mod_id: &str,
        entry: &ProfileModEntry,
        root: &ModInstallRootJson,
    )
    {
        let key = format!("{mod_id}#{}", root.source);
        // The same lookup a run makes, so the panel shows what deploys.
        let override_entry = ProfileRootOverride::for_root(&entry.root_overrides, &root.source);
        let mut enabled = override_entry
            .and_then(|override_value| override_value.enabled)
            .unwrap_or(root.enabled);
        let effective_target = override_entry
            .and_then(|override_value| override_value.target.clone())
            .unwrap_or_else(|| root.target.clone());
        let unchanged_target = format!("The mod itself sends it to {}", root.target);
        let mut enabled_changed = false;
        let mut save_target = None;
        // Borrow the edit buffer up front so the closure never touches `self`.
        let target_buf = self
            .profile_panel.root_target_edits
            .entry(key.clone())
            .or_insert(effective_target);
        ui.horizontal(|ui| {
            enabled_changed = ui
                .checkbox(&mut enabled, "")
                .explained(hints::mods::USE_FOLDER.now(if enabled { "It goes into the game" } else { "It is left out" }))
                .changed();
            ui.label(&root.source).explained(hints::mods::FOLDER_SOURCE.named(&root.source));
            ui.label("→");
            ui.add_sized(
                [ROOT_OVERRIDE_TARGET_WIDTH, ROW_HEIGHT],
                text_field(target_buf),
            )
            .explained(hints::mods::FOLDER_TARGET.now(&unchanged_target));
            if ui.button("Retarget").explained(&hints::mods::RETARGET).clicked()
            {
                save_target = Some(target_buf.clone());
            }
        });
        if enabled_changed
        {
            let state = ProfileRootEnabledState::from_bool(enabled);
            self.set_profile_root_enabled(ProfileRootToggle { mod_id, source: &root.source, state });
        }
        if let Some(target) = save_target
        {
            self.save_profile_root_target(ProfileRootTargetEdit { mod_id, source: &root.source, target: &target });
            self.profile_panel.root_target_edits.remove(&key);
        }
    }
}
