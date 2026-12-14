//! The centre pane: the profile's ordered mod list with its conflict pairs and root overrides.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::super::state::UiTab;
use super::super::widgets::selected_profile_entries;
use super::{ANALYSIS_NOTES_MAX_HEIGHT, ProfileModEntry, per_mod_flags, BTreeMap, EffectiveDisplay, PathBuf, ModOverwriteState, ModContentFlags, GameCompatEvaluation, GameCompatStatus, RUNNING_STATUS_RED, RUNNING_STATUS_GREEN, RUNNING_STATUS_BLUE, meta_color, MODLOADER_BADGE_RED, MODLOADER_BADGE_GREEN, MODLOADER_BADGE_BLUE, ASI_BADGE_RED, ASI_BADGE_GREEN, ASI_BADGE_BLUE, BTreeSet, Separator, ProfileModActivation, ModInstallRootJson, ProfileRootOverride, UI_SMALL_GAP};

mod conflict_pairs;
mod visible_mods;
mod row_presentations;
mod columns;
mod flags_cell;
mod row_actions;
mod order_list;
mod separators;
mod deferred_edits;
mod drag_reorder;
mod root_overrides;

pub(super) use self::columns::{
    MOD_ROW_DRAG_SPEED, MOD_ROW_NAME_RESERVED_WIDTH, MOD_ROW_NAME_MIN_WIDTH, MOD_THUMBNAIL_W,
    MOD_THUMBNAIL_IMAGE, GRIP_W, ON_W, PRIO_W, MOVE_W, SUBSYS_W, FLAGS_W, profile_table_header,
    table_cell,
};
pub(super) use self::flags_cell::{ModFlagMaps, render_mod_flags_cell};
pub(super) use self::row_actions::render_mod_row_actions;
pub(super) use self::separators::{
    SeparatorOutcomeSinks, apply_separator_outcome, SeparatorSlots, render_separator_slot,
    collapsed_hidden_indices,
};
pub(super) use self::deferred_edits::{SeparatorActions, ProfileOrderListActions};
pub(super) use self::drag_reorder::{mod_row_drop_release, draw_mod_row_drop_hover, move_in_list};

impl SanAndreasModUi
{

    /// The centre pane — the always-visible mod list (load order) with its profile
    /// settings and per-profile root overrides. This is the heart of the window.
    pub(in crate::ui) fn mods_center_panel(&mut self, ui: &mut egui::Ui)
    {
        let entries = selected_profile_entries(&self.state, &self.selected_profile);
        let enabled = entries.iter().filter(|entry| entry.enabled).count();
        ui.add_space(UI_SMALL_GAP);
        ui.horizontal(|ui| {
            ui.heading(format!("Mods — {}", self.profile_label(&self.selected_profile)));
            ui.label(format!("{enabled}/{} enabled", entries.len()));
        });
        egui::CollapsingHeader::new("Profile settings")
            .id_salt("profile_settings")
            .show(ui, |ui| {
                self.profile_management_panel(ui);
                self.profile_compare_panel(ui);
                self.profile_launch_args_panel(ui);
            });
        ui.separator();
        if entries.is_empty()
        {
            ui.label("No mods in this profile.");
            ui.horizontal(|ui| {
                if ui.button("Import a mod").clicked()
                {
                    self.tab = UiTab::Import;
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .button("+ Separator")
                .on_hover_text("Add a labeled group divider at the top; move it with ▲/▼")
                .clicked()
            {
                self.add_separator(0);
            }
            if ui
                .button("Solve load order")
                .on_hover_text(
                    "Apply ordering rules (catalog priority_above and each mod's priority_above) and write the result to this profile",
                )
                .clicked()
            {
                self.solve_load_order();
            }
        });
        self.conflict_pair_panel(ui);
        let visible = self.compute_visible_mods(&entries);
        self.profile_mod_order_list(ui, &entries, visible.as_ref());
        self.profile_root_overrides_panel(ui, &entries);
    }
}
