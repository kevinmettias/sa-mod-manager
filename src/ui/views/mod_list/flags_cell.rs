//! The MO2-style content-flag cell drawn for each mod row.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::UiUpdateBadge;
use super::{BTreeMap, ModOverwriteState, ModContentFlags, GameCompatEvaluation, table_cell, FLAGS_W, GameCompatStatus};

pub(in crate::ui::views) const MAX_CHIPS: usize = 4;

/// The per-mod maps and colors a flags cell reads.
pub(in crate::ui::views) struct ModFlagMaps<'a>
{
    pub(in crate::ui::views) entry_id: &'a str,
    pub(in crate::ui::views) overwrite: Option<&'a BTreeMap<String, ModOverwriteState>>,
    pub(in crate::ui::views) flags: Option<&'a BTreeMap<String, ModContentFlags>>,
    pub(in crate::ui::views) compatibility: Option<&'a BTreeMap<String, GameCompatEvaluation>>,
    pub(in crate::ui::views) updates: Option<&'a BTreeMap<String, UiUpdateBadge>>,
    pub(in crate::ui::views) overwrite_color: egui::Color32,
    pub(in crate::ui::views) overwritten_color: egui::Color32,
}

/// Draw the MO2-style content-flag cell for one mod row.
pub(in crate::ui::views) fn render_mod_flags_cell(ui: &mut egui::Ui, maps: ModFlagMaps<'_>)
{
    let entry_id = maps.entry_id;
    let overwrite_map = maps.overwrite;
    let flags_map = maps.flags;
    let game_compat_map = maps.compatibility;
    let updates_map = maps.updates;
    let overwrite_color = maps.overwrite_color;
    let overwritten_color = maps.overwritten_color;
// Content flags (MO2-style): conflict arrows first,
    // then compact category chips (capped). Only present
    // once the profile's content has been analyzed.
    table_cell(ui, FLAGS_W, |ui| {
        let state =
            overwrite_map.and_then(|map| map.get(entry_id));
        if let Some(state) = state
        {
            let extent = if state.full
            {
                "all provided files"
            }
            else if state.partial
            {
                "some files"
            }
            else
            {
                "no conflicts"
            };
            if state.both
            {
                ui.colored_label(overwrite_color, "⇅").on_hover_text(
                    format!(
                        "Overrides {} file(s) and is overridden in {}; {}",
                        state.wins, state.losses, extent
                    ),
                );
            }
            else
            {
                if state.overwrites_others
                {
                    ui.colored_label(overwrite_color, "⬆")
                        .on_hover_text(format!(
                            "Overrides {} file(s) from lower-priority mods",
                            state.wins
                        ));
                }
                if state.overwritten
                {
                    ui.colored_label(overwritten_color, "⬇")
                        .on_hover_text(format!(
                            "{} file(s) overwritten by higher-priority mods ({})",
                            state.losses, extent
                        ));
                }
            }
        }
        if let Some(evaluation) =
            game_compat_map.and_then(|map| map.get(entry_id))
            && evaluation.status
                == GameCompatStatus::ExplicitIncompatible
        {
            ui.colored_label(overwritten_color, "⚠").on_hover_text(
                format!(
                    "Incompatible with the installed game: {}",
                    evaluation.reason
                ),
            );
        }
        if let Some(badge) =
            updates_map.and_then(|map| map.get(entry_id))
        {
            if badge.own
            {
                ui.colored_label(overwrite_color, "↻").on_hover_text(
                    format!(
                        "Update available{}",
                        badge
                            .latest
                            .as_ref()
                            .map(|latest| format!(": {latest}"))
                            .unwrap_or_default()
                    ),
                );
            }
            if !badge.dependencies.is_empty()
            {
                ui.colored_label(overwritten_color, "⇢").on_hover_text(
                    format!(
                        "Dependency update available: {}",
                        badge.dependencies.join(", ")
                    ),
                );
            }
        }
        if let Some(flags) =
            flags_map.as_ref().and_then(|map| map.get(entry_id))
        {
            if state.is_none() && flags.overwrites_others
            {
                ui.colored_label(overwrite_color, "⬆").on_hover_text(
                    "Overwrites files from lower-priority mods",
                );
            }
            if state.is_none() && flags.overwritten
            {
                ui.colored_label(overwritten_color, "⬇").on_hover_text(
                    "Some files are overwritten by higher-priority mods",
                );
            }
            for category in flags.categories.iter().take(MAX_CHIPS)
            {
                ui.small(category.short_label())
                    .on_hover_text(category.label());
            }
            let extra = flags.categories.len().saturating_sub(MAX_CHIPS);
            if extra > 0
            {
                ui.small(format!("+{extra}"));
            }
        }
    });
}
