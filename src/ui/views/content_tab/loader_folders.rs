//! The panels of a category whose files a runtime loads folder by folder, in the
//! order of its own priorities: the last-run log summary and the conflicts
//! between folders.

use eframe::egui;
use super::{ContentViewContext, ModLoaderLogSummary, UI_SMALL_GAP, ContentEntry, modloader_conflicts, CONTENT_GRID_COLUMNS};

/// A compact "what ModLoader actually did last run" panel from `modloader.log`:
/// the version banner, and any lines that read as errors/warnings. Best-effort —
/// the log is free text — so it is framed as a reality check, not authoritative.
pub(in crate::ui::views) fn content_modloader_log_summary(
    ui: &mut egui::Ui,
    log: &ModLoaderLogSummary,
    loader_label: &str,
    conflict_color: egui::Color32,
)
{
    let version = log
        .version
        .as_deref()
        .map(|version| format!("{loader_label} {version}"))
        .unwrap_or_else(|| return loader_label.to_string());
    if log.is_clean()
    {
        ui.weak(format!(
            "Last run: {version} — loaded cleanly (no warnings or errors)."
        ));
        ui.add_space(UI_SMALL_GAP);
        return;
    }
    let header = format!(
        "Last run: {version} — {} errors, {} warnings{}",
        log.errors.len(),
        log.warnings.len(),
        if log.truncated { " (truncated)" } else { "" }
    );
    egui::CollapsingHeader::new(header)
        .id_salt("loader_log_summary")
        .default_open(!log.errors.is_empty())
        .show(ui, |ui| {
            ui.weak(format!(
                "Scraped from the package-declared {loader_label} log — what {loader_label} reported on the last \
                 launch. Free-text, so treat as a hint, not a guarantee."
            ));
            for line in &log.errors
            {
                ui.colored_label(conflict_color, line);
            }
            for line in &log.warnings
            {
                ui.label(line);
            }
        });
    ui.add_space(UI_SMALL_GAP);
}

/// What the runtime does with the folders listed below: its last run, where its
/// priorities come from — the order it applies the folders in, which is
/// independent of this manager's profile load order — and which folders provide
/// the same file.
pub(in crate::ui::views) fn loader_folder_panels(
    ui: &mut egui::Ui,
    rows: &[&ContentEntry],
    context: ContentViewContext<'_>,
)
{
    let loader_folders = context.categories.loader_folders();
    let loader_label = loader_folders.label();
    if let Some(log) = context.modloader_log
    {
        content_modloader_log_summary(ui, log, loader_label, context.conflict_color);
    }
    match context.priorities
    {
        Some(_) => {
            ui.weak(format!(
                "{loader_label} applies these folders by its own priority (higher = later = wins), \
                 from its config — separate from the profile load order."
            ));
    }
        None => {
            ui.weak(format!(
                "{loader_label} config not found, so its per-folder priority is unknown — it will \
                 use its default. Run {loader_label} once to generate it."
            ));
}
    }

    // Cross-folder conflicts: two sandbox folders that both provide the same
    // underlying asset never collide on disk, so they are invisible in the plain
    // file tables below — ModLoader resolves them by priority at runtime. Surface
    // them explicitly, since this is the conflict class the viewer exists to show.
    let effective_priorities = context.priorities.cloned().unwrap_or_default();
    let conflicts = modloader_conflicts(rows, &effective_priorities, loader_folders);
    if !conflicts.is_empty()
    {
        // Mergeable data files (handling.cfg, *.ide…) are soft: ModLoader combines
        // them entry-by-entry, so they collide only on overlapping entries. The
        // rest are hard: the highest-priority folder wins the whole file.
        let override_count = conflicts.iter().filter(|conflict| !conflict.mergeable).count();
        let merge_count = conflicts.iter().filter(|conflict| conflict.mergeable).count();
        let ambiguous = conflicts
            .iter()
            .filter(|conflict| conflict.ambiguous && !conflict.mergeable)
            .count();
        let mut parts = Vec::new();
        if override_count > 0
        {
            parts.push(format!("{override_count} override"));
        }
        if merge_count > 0
        {
            parts.push(format!("{merge_count} mergeable"));
        }
        if ambiguous > 0
        {
            parts.push(format!("{ambiguous} tied"));
        }
        let header = format!("Cross-folder conflicts — {}", parts.join(", "));
        egui::CollapsingHeader::new(header)
            .id_salt("loader_virtual_conflicts")
            .default_open(override_count > 0)
            .show(ui, |ui| {
                ui.weak(format!(
                    "Same file provided by more than one folder. Override: the highest-priority \
                     folder wins the whole file. Mergeable: {loader_label} combines entries, so folders \
                     clash only where they edit the same entry. Tied priorities are \
                     non-deterministic — give them distinct priorities to pin the winner."
                ));
                egui::Grid::new("loader_conflict_grid")
                    .striped(true)
                    .num_columns(CONTENT_GRID_COLUMNS)
                    .show(ui, |ui| {
                        ui.strong("Asset");
                        ui.strong("Kind");
                        ui.strong("Result");
                        ui.strong("Other folders");
                        ui.end_row();
                        for conflict in &conflicts
                        {
                            ui.label(&conflict.asset);
                            let winner = conflict.winner();
                            let winner_priority = conflict
                                .contenders
                                .first()
                                .map(|contender| contender.priority)
                                .unwrap_or_default();
                            if conflict.mergeable
                            {
                                ui.weak("merge").on_hover_text(format!(
                                    "{loader_label} merges this file entry-by-entry; only entries edited \
                                     by more than one folder actually conflict."
                                ));
                                ui.label("combined").on_hover_text(
                                    "All folders' entries are kept; overlapping entries resolve by \
                                     priority.",
                                );
                            }
                            else if conflict.ambiguous
                            {
                                ui.colored_label(context.conflict_color, "override");
                                ui.colored_label(
                                    context.conflict_color,
                                    format!("{winner} (priority {winner_priority}, tied)"),
                                )
                                .on_hover_text(format!(
                                    "Two folders share the top priority; {loader_label}'s winner here \
                                     is not guaranteed."
                                ));
                            }
                            else
                            {
                                ui.label("override");
                                ui.label(format!("{winner} wins (priority {winner_priority})"));
                            }
                            let others: Vec<String> = conflict.contenders
                                .iter()
                                .skip(1)
                                .map(|contender| format!("{} ({})", contender.folder, contender.priority))
                                .collect();
                            if others.is_empty()
                            {
                                ui.weak("—");
                            }
                            else
                            {
                                ui.label(others.join(", "));
                            }
                            ui.end_row();
                        }
                    });
            });
    }
}

