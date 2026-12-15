//! The CLEO viewer: the installed-CLEO health panel, then scripts with their companions.

use eframe::egui;
use super::{ContentEntry, CleoDiagnostics, cleo_view, content_table, CARD_VERTICAL_GAP, CONTENT_GRID_COLUMNS, CONTENT_GRID_MIN_COL_WIDTH};

/// The CLEO viewer: an installed-folder health panel (blacklisted plugins, text
/// key conflicts, per-script missing-plugin/capability issues), then each script
/// listed with its `.ini`/`.fxt`/data companions, then loose files.
pub(in crate::ui::views) fn content_cleo_view(
    ui: &mut egui::Ui,
    rows: &[&ContentEntry],
    conflict_color: egui::Color32,
    diagnostics: Option<&CleoDiagnostics>,
)
{
    if let Some(diagnostics) = diagnostics
    {
        content_cleo_diagnostics(ui, diagnostics, conflict_color);
    }
    let view = cleo_view(rows);
    if !view.plugins.is_empty()
    {
        ui.strong(format!("{} plugin modules (.cleo)", view.plugins.len()));
        ui.weak("CLEO5 loads these from CLEO/cleo_plugins. Scripts may require a matching plugin (e.g. SA.IniFiles).");
        content_table(ui, "cleo_plugins_grid", &view.plugins, conflict_color);
        ui.add_space(CARD_VERTICAL_GAP);
    }
    ui.strong(format!("{} scripts", view.scripts.len()));
    egui::Grid::new("cleo_scripts_grid")
        .striped(true)
        .num_columns(CONTENT_GRID_COLUMNS)
        .min_col_width(CONTENT_GRID_MIN_COL_WIDTH)
        .show(ui, |ui| {
            ui.strong("Script");
            ui.strong("Winner");
            ui.strong("Companions");
            ui.strong("Overwrites");
            ui.end_row();
            for script in &view.scripts
            {
                ui.monospace(&script.script.target);
                if script.script.is_conflict()
                {
                    ui.colored_label(conflict_color, script.script.winner())
                        .on_hover_text("Another mod ships a script with the same file name");
                }
                else
                {
                    ui.label(script.script.winner());
                }
                if script.companions.is_empty()
                {
                    ui.weak("—");
                }
                else
                {
                    let names: Vec<&str> = script
                        .companions
                        .iter()
                        .map(|companion| base_name(&companion.target))
                        .collect();
                    let full: Vec<&str> = script
                        .companions
                        .iter()
                        .map(|companion| companion.target.as_str())
                        .collect();
                    ui.label(names.join(", ")).on_hover_text(full.join("\n"));
                }
                let overwritten = script.script.providers.split_last().map_or_default(|(_, earlier)| earlier);
                if overwritten.is_empty()
                {
                    ui.weak("—");
                }
                else
                {
                    ui.label(overwritten.join(", "));
                }
                ui.end_row();
            }
        });
    if !view.loose.is_empty()
    {
        ui.add_space(CARD_VERTICAL_GAP);
        ui.strong(format!(
            "{} loose files (no matching script)",
            view.loose.len()
        ));
        content_table(ui, "cleo_loose_grid", &view.loose, conflict_color);
    }
}

/// The installed-CLEO health panel shown atop the CLEO viewer — what the actual
/// game folder's CLEO setup will do (from the last content scan), as opposed to
/// the profile plan the rest of the viewer shows. Hidden when there is nothing to
/// report.
pub(in crate::ui::views) fn content_cleo_diagnostics(
    ui: &mut egui::Ui,
    diagnostics: &CleoDiagnostics,
    conflict_color: egui::Color32,
)
{
    if diagnostics.is_empty()
    {
        return;
    }
    egui::CollapsingHeader::new("CLEO health (installed game folder)")
        .id_salt("cleo_health")
        .default_open(true)
        .show(ui, |ui| {
            if !diagnostics.blacklisted_plugins.is_empty()
            {
                ui.colored_label(
                    conflict_color,
                    format!(
                        "{} blacklisted plugin(s) — legacy, superseded by SA.*, will not load:",
                        diagnostics.blacklisted_plugins.len()
                    ),
                );
                for name in &diagnostics.blacklisted_plugins
                {
                    ui.monospace(format!("    {name}"));
                }
            }
            if !diagnostics.fxt_conflicts.is_empty()
            {
                ui.colored_label(
                    conflict_color,
                    format!(
                        "{} text key conflict(s) — same GXT key in multiple .fxt (last wins):",
                        diagnostics.fxt_conflicts.len()
                    ),
                );
                for conflict in &diagnostics.fxt_conflicts
                {
                    ui.label(format!(
                        "    {}: {}",
                        conflict.key,
                        conflict.files.join(", ")
                    ));
                }
            }
            if !diagnostics.script_issues.is_empty()
            {
                ui.strong(format!(
                    "{} script(s) with dependencies / elevated access:",
                    diagnostics.script_issues.len()
                ));
                for issue in &diagnostics.script_issues
                {
                    let mut parts = Vec::new();
                    if !issue.missing_plugins.is_empty()
                    {
                        parts.push(format!("MISSING {}", issue.missing_plugins.join(", ")));
                    }
                    if !issue.capabilities.is_empty()
                    {
                        parts.push(format!("elevated: {}", issue.capabilities.join(", ")));
                    }
                    let text = format!("    {}: {}", issue.script, parts.join("; "));
                    if issue.missing_plugins.is_empty()
                    {
                        ui.label(text);
                    }
                    else
                    {
                        ui.colored_label(conflict_color, text);
                    }
                }
            }
        });
    ui.add_space(CARD_VERTICAL_GAP);
}

/// The last path segment of a forward-slash target (its file name).
pub(in crate::ui::views) fn base_name(target: &str) -> &str
{
    return target.rsplit('/').next().unwrap_or(target);
}
