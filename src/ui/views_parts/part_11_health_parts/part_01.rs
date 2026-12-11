/// Fixed field widths and list bounds for the Health page.
const MAX_KEPT_VERSIONS: usize = 50;
const HEALTH_LIST_LIMIT: usize = 20;
const SESSION_LIST_LIMIT: usize = 8;
/// One week, in minutes.
const MAX_UPDATE_INTERVAL_MINUTES: u64 = 7 * 24 * 60;

/// Trash batches listed in the Health tab before the list is truncated.
const TRASH_VISIBLE_BATCHES: usize = 20;
include!("part_11_health_impl_01.rs");
include!("part_11_health_impl_02.rs");
include!("part_11_health_impl_03.rs");
include!("part_11_health_impl_04.rs");
include!("part_11_health_impl_05.rs");
include!("part_11_health_impl_06.rs");
include!("part_11_health_impl_07.rs");

/// The selected save-set diff: totals, progress between the two revisions'
/// saves, and the per-root file changes.
fn render_save_set_diff(ui: &mut egui::Ui, diff: &SaveSetDiff)
{
    ui.weak(format!(
        "{} → {}: +{} -{} ~{} ({} unchanged)",
        diff.from,
        diff.to,
        diff.files.added,
        diff.files.removed,
        diff.files.changed,
        diff.files.unchanged
    ));
    if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
    {
        ui.weak(format!(
            "money {} → {}, missions {} → {}",
            before
                .money
                .map(|money| format!("${money}"))
                .unwrap_or_else(|| "?".to_string()),
            after
                .money
                .map(|money| format!("${money}"))
                .unwrap_or_else(|| "?".to_string()),
            before
                .missions
                .map(|missions| missions.to_string())
                .unwrap_or_else(|| "?".to_string()),
            after
                .missions
                .map(|missions| missions.to_string())
                .unwrap_or_else(|| "?".to_string())
        ));
    }
    for root in &diff.roots
    {
        for file in &root.added
        {
            ui.label(format!("  + {}", file.path));
        }
        for file in &root.removed
        {
            ui.label(format!("  - {}", file.path));
        }
        for change in &root.changed
        {
            ui.label(format!("  ~ {}", change.path));
        }
    }
}
