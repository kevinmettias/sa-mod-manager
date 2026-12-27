//! The health panel of a category whose scripts a runtime loads.

use eframe::egui;
use super::super::cards::fold;
use super::{CARD_VERTICAL_GAP, ScriptDiagnostics};

/// What is wrong with the scripts in the actual game folder (from the last
/// content scan), as opposed to the profile plan the viewer below it shows:
/// plugins the runtime refuses, text keys two files define, and scripts that
/// miss a plugin or ask for elevated access. Hidden when there is nothing to
/// report.
pub(in crate::views) fn script_health_panel(
    ui: &mut egui::Ui,
    diagnostics: &ScriptDiagnostics,
    script_label: &str,
    conflict_color: egui::Color32,
)
{
    if diagnostics.is_empty()
    {
        return;
    }

    fold(format!("{script_label} health (installed game folder)"))
        .id_salt("script_health")
        .default_open(true)
        .show(ui, |ui| {
            if !diagnostics.blacklisted_plugins.is_empty()
            {
                ui.colored_label(
                    conflict_color,
                    format!(
                        "{} blacklisted plugin(s) — legacy, superseded by a newer plugin, will not load:",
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
                        "{} text key conflict(s) — same key in multiple text files (last wins):",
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
