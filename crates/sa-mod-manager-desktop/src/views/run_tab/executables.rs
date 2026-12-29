//! External run targets (MO2's executables): the configured tools and the form to add one.

use eframe::egui;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{ListLine, fold_card, told, text_field};
use crate::theme::colors;
use super::super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::{COMPACT_FIELD_WIDTH, MEDIUM_FIELD_WIDTH};

pub(in crate::views) const TOOL_PATH_FIELD_WIDTH: f32 = 320.0;

impl ManagerWindow
{

    /// Manage external run targets (MO2's executables): list the configured
    /// tools with a Remove button, and a form to add a new one.
    pub(in crate::views) fn executables_editor(&mut self, ui: &mut egui::Ui)
    {
        let count = match self.executables.len()
        {
            0 => "Map editors, archive tools or the game with arguments, started from the Play button's menu".to_string(),
            1 => "1 tool in the Play button's menu".to_string(),
            count => format!("{count} tools in the Play button's menu"),
        };
        fold_card(Icon::Play, &hints::launch::TOOLS, &count)
            .show(ui, |ui| {
                if self.executables.is_empty()
                {
                    told(ui, "No tool was added yet.");
                }
                else
                {
                    let mut remove_index = None;
                    for (index, tool) in self.executables.iter().enumerate()
                    {
                        let about = if tool.args.is_empty() { tool.path.clone() } else { format!("{}  ·  {}", tool.path, tool.args) };
                        let line = ListLine { icon: Icon::Play, color: colors(ui).muted, title: &tool.name, told: &about, is_chosen: false };
                        let response = line.show(ui, |ui| {
                            let remove = icon_button(ui, Icon::Remove, &hints::launch::TOOL_REMOVE);
                            if remove.clicked()
                            {
                                remove_index = Some(index);
                            }
                        });
                        response.explained(hints::launch::TOOL_ROW.named(&tool.name).about(&about));
                    }
                    if let Some(index) = remove_index
                    {
                        self.remove_executable(index);
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Name").explained(&hints::launch::TOOL_NAME);
                    ui.add_sized(
                        [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                        text_field(&mut self.new_tool_name),
                    )
                    .explained(&hints::launch::TOOL_NAME);
                    ui.label("Args").explained(&hints::launch::TOOL_ARGS);
                    ui.add_sized(
                        [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                        text_field(&mut self.new_tool_args)
                            .hint_text("-optional -flags"),
                    )
                    .explained(&hints::launch::TOOL_ARGS);
                });
                ui.horizontal(|ui| {
                    ui.label("Path").explained(&hints::launch::TOOL_PATH);
                    ui.add_sized(
                        [TOOL_PATH_FIELD_WIDTH, ROW_HEIGHT],
                        text_field(&mut self.new_tool_path)
                            .hint_text("full path to a .exe"),
                    )
                    .explained(&hints::launch::TOOL_PATH);
                    if ui.button("Browse…").explained(&hints::launch::TOOL_BROWSE).clicked()
                    {
                        self.browse_tool_path();
                    }
                    if labeled_button(ui, Icon::Plus, "Add tool", Weight::Plain).explained(&hints::launch::TOOL_ADD).clicked()
                    {
                        self.add_executable();
                    }
                });
            });
    }
}
