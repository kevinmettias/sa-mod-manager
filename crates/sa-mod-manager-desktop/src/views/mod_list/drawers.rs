//! What is seldom needed beside the mods: the game's setup, the pairs of mods
//! that share files, their folders and the profile's own settings. Each opens
//! over the line at the bottom of the list, one at a time.

use eframe::egui::{self, Frame, Margin};
use super::super::super::window::ManagerWindow;
use super::super::chips::Chip;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::ProfileModEntry;

/// The part of the list's height an open drawer may take before it scrolls.
const DRAWER_SHARE: f32 = 0.55;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Drawer
{
    Setup,
    Pairs,
    Folders,
    Profile,
}

impl ManagerWindow
{
    pub(super) fn mod_list_drawers(&mut self, ui: &mut egui::Ui, entries: &[ProfileModEntry])
    {
        let id = egui::Id::new("mod_list_drawer");
        let mut open = ui.data(|data| return data.get_temp::<Option<Drawer>>(id)).flatten();
        let most = ui.available_height() * DRAWER_SHARE;
        let frame = Frame::NONE.inner_margin(Margin { top: 8, ..Margin::ZERO });
        egui::TopBottomPanel::bottom("mod_list_drawers").frame(frame).resizable(false).show_inside(ui, |ui| {
            if let Some(drawer) = open
            {
                egui::ScrollArea::vertical().id_salt(drawer).max_height(most).auto_shrink([false, true]).show(ui, |ui| {
                    match drawer
                    {
                        Drawer::Setup => self.setup_state(ui),
                        Drawer::Pairs => self.conflict_pair_panel(ui),
                        Drawer::Folders => self.profile_root_overrides_panel(ui, entries),
                        Drawer::Profile =>
                        {
                            self.profile_management_panel(ui);
                            self.profile_compare_panel(ui);
                            self.profile_launch_args_panel(ui);
                        }
                    }
                });
                ui.separator();
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (setup, is_whole) = self.setup_in_words();
                let setup_icon = if is_whole { Icon::Check } else { Icon::Warning };
                for (drawer, icon, text, hint) in [
                    (Drawer::Setup, setup_icon, setup.as_str(), &hints::mods::DRAWER_SETUP),
                    (Drawer::Pairs, Icon::Content, "Shared files", &hints::mods::DRAWER_SHARED),
                    (Drawer::Folders, Icon::Folder, "Folders", &hints::mods::DRAWER_FOLDERS),
                    (Drawer::Profile, Icon::Sliders, "Profile", &hints::mods::DRAWER_PROFILE),
                ]
                {
                    let chip = Chip::new(text, open == Some(drawer)).icon(icon).show(ui).explained(hint.named(text));
                    if chip.clicked()
                    {
                        open = if open == Some(drawer) { None } else { Some(drawer) };
                    }
                }
            });
        });
        ui.data_mut(|data| data.insert_temp(id, open));
    }
}
