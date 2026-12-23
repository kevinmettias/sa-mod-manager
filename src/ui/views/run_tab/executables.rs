//! External run targets (MO2's executables): the configured tools and the form to add one.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{COMPACT_FIELD_WIDTH, MEDIUM_FIELD_WIDTH};

pub(in crate::ui::views) const TOOL_PATH_FIELD_WIDTH: f32 = 320.0;

impl SanAndreasModUi
{

    /// Manage external run targets (MO2's executables): list the configured
    /// tools with a Remove button, and a form to add a new one.
    pub(in crate::ui::views) fn executables_editor(&mut self, ui: &mut egui::Ui)
    {
        egui::CollapsingHeader::new("Run targets / tools")
            .id_salt("executables_editor")
            .show(ui, |ui| {
                ui.label(
                    "Configure external tools (map editors, archive tools, a script debugger, or the \
                     game with custom args) to launch from the dropdown above.",
                );
                if self.executables.is_empty()
                {
                    ui.weak("No tools configured yet.");
                }
                else
                {
                    let mut remove_index = None;
                    for (index, tool) in self.executables.iter().enumerate()
                    {
                        ui.horizontal(|ui| {
                            ui.strong(&tool.name);
                            ui.monospace(&tool.path);
                            if !tool.args.is_empty()
                            {
                                ui.weak(format!("args: {}", tool.args));
                            }
                            if ui.button("Remove").clicked()
                            {
                                remove_index = Some(index);
                            }
                        });
                    }
                    if let Some(index) = remove_index
                    {
                        self.remove_executable(index);
                    }
                }
                ui.separator();
                ui.label("Add a tool");
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add_sized(
                        [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                        egui::TextEdit::singleline(&mut self.new_tool_name),
                    );
                    ui.label("Args");
                    ui.add_sized(
                        [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                        egui::TextEdit::singleline(&mut self.new_tool_args)
                            .hint_text("-optional -flags"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Path");
                    ui.add_sized(
                        [TOOL_PATH_FIELD_WIDTH, ROW_HEIGHT],
                        egui::TextEdit::singleline(&mut self.new_tool_path)
                            .hint_text("full path to a .exe"),
                    );
                    if ui.button("Browse…").clicked()
                    {
                        self.browse_tool_path();
                    }
                    if ui.button("Add").clicked()
                    {
                        self.add_executable();
                    }
                });
            });
    }
}
