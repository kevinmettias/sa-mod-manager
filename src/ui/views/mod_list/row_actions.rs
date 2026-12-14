//! Each row's Remove button and overflow menu.

use eframe::egui;

/// The actions a row's buttons requested this frame.
pub(in crate::ui::views) struct ModRowActions
{
    pub(in crate::ui::views) remove: Option<String>,
    pub(in crate::ui::views) details: Option<String>,
    pub(in crate::ui::views) focus: Option<(String, bool)>,
}

/// Draw the Remove button and the overflow menu, returning what was clicked.
pub(in crate::ui::views) fn render_mod_row_actions(ui: &mut egui::Ui, entry_id: &str) -> ModRowActions
{
    let mut actions = ModRowActions { remove: None, details: None, focus: None };
if ui
        .button("Remove")
        .on_hover_text("Remove this mod from the profile (asks first)")
        .clicked()
{
        actions.remove = Some(entry_id.to_string());
}
    ui.menu_button("⋯", |ui| {
        if ui.button("Details…").clicked()
        {
            actions.details = Some(entry_id.to_string());
            ui.close_menu();
        }
        if ui.button("Show files in Content").clicked()
        {
            actions.focus = Some((entry_id.to_string(), false));
            ui.close_menu();
        }
        if ui.button("Show conflicts in Content").clicked()
        {
            actions.focus = Some((entry_id.to_string(), true));
            ui.close_menu();
        }
    })
    .response
    .on_hover_text("Open this mod's details, files, or conflicts");
    return actions;
}
