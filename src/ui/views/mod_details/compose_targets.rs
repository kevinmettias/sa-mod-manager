//! The mod's content targets in the selected profile, ticked to build a compose command.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{BTreeSet, WIDE_FIELD_WIDTH, ANALYSIS_NOTES_MAX_HEIGHT, compose_command_line};

impl SanAndreasModUi
{

    /// The mod's content targets in the selected profile: tick any to build a
    /// `compose` command for the selection, or copy a single target's
    /// arguments. The selection is kept in egui memory per mod, so it survives
    /// tab switches without a frame-time recompute.
    pub(in crate::ui::views) fn mod_details_compose_targets(
        ui: &mut egui::Ui,
        mod_id: &str,
        profile: &str,
        targets: &[String],
    )
    {
        if targets.is_empty()
        {
            return;
        }
        ui.separator();
        let memory_id = egui::Id::new(("mod_compose_selection", mod_id));
        let mut selected: BTreeSet<String> = ui
            .data(|data| data.get_temp::<BTreeSet<String>>(memory_id))
            .unwrap_or_default();
        let skip_id = egui::Id::new(("mod_compose_skip", mod_id));
        let mut skip_text: String = ui
            .data(|data| data.get_temp::<String>(skip_id))
            .unwrap_or_default();
        egui::CollapsingHeader::new(format!("Compose assets ({})", targets.len()))
            .id_salt("mod_compose_targets")
            .default_open(false)
            .show(ui, |ui| {
                ui.weak(
                    "Tick targets to copy one `compose` command for the selection,                      or copy a single target's arguments.",
                );
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut skip_text)
                        .hint_text("skip patterns (comma-separated)"),
                );
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for target in targets
                        {
                            ui.horizontal(|ui| {
                                let mut ticked = selected.contains(target);
                                if ui.checkbox(&mut ticked, "").changed()
                                {
                                    if ticked
                                    {
                                        selected.insert(target.clone());
                                    }
                                    else
                                    {
                                        selected.remove(target);
                                    }
                                }
                                if ui.small_button("copy take").clicked()
                                {
                                    ui.ctx().copy_text(format!(
                                        "--take \"{target}\" --from {mod_id}"
                                    ));
                                }
                                ui.monospace(target);
                            });
                        }
                    });
                if selected.is_empty()
                {
                    ui.weak("Select targets to copy a compose command.");
                    return;
                }
                ui.horizontal(|ui| {
                    let chosen: Vec<String> = targets
                        .iter()
                        .filter(|target| selected.contains(*target))
                        .cloned()
                        .collect();
                    let label = format!("Copy compose command ({})", chosen.len());
                    if ui.button(label).clicked()
                    {
                        let skips: Vec<String> = skip_text
                            .split(',')
                            .map(str::trim)
                            .filter(|skip| !skip.is_empty())
                            .map(str::to_string)
                            .collect();
                        let command = compose_command_line(&chosen, mod_id, profile, &skips);
                        ui.ctx().copy_text(command);
                    }
                    if ui.small_button("clear").clicked()
                    {
                        selected.clear();
                    }
                });
            });
        ui.data_mut(|data| data.insert_temp(memory_id, selected));
        ui.data_mut(|data| data.insert_temp(skip_id, skip_text));
    }
}
