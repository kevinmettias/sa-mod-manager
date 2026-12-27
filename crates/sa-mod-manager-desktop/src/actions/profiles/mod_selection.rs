//! Adding, removing, enabling and ordering the mods a profile includes.

use crate::workspace::ProfileModSelection;
use super::super::super::window::ManagerWindow;
use super::{add_mod_to_profile_json, ProfileModActivation, set_profile_mod_activation, set_profile_mod_order_list, remove_mod_from_profile_json, set_all_profile_mods};

impl ManagerWindow
{
    pub(crate) fn add_mod_to_profile(&mut self, mod_id: &str)
    {
        let config_path = self
            .game_root()
            .join(".sa-mod-manager")
            .join("mods")
            .join(mod_id)
            .join("mod.json");
        let profile = self.selected_profile.to_owned();
        self.run_action("added mod to profile", |game_root| {
            add_mod_to_profile_json(game_root, &profile, &config_path)
        });
    }
}

impl ManagerWindow
{
    pub(crate) fn set_mod_activation(&mut self, mod_id: &str, activation: ProfileModActivation)
    {
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        self.run_action("updated mod toggle", |game_root| {
            set_profile_mod_activation(game_root, ProfileModSelection { profile_name: &profile, mod_id: &mod_id }, activation)
        });
    }
}

impl ManagerWindow
{
    /// Persist a full drag/button/index reorder of the profile's mods in one
    /// write, then reload so the list reflects the new positions immediately.
    pub(crate) fn reorder_profile_mods(&mut self, ordered_ids: Vec<String>)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("updated load order", move |game_root| {
            set_profile_mod_order_list(game_root, &profile, &ordered_ids)
        });
    }
}

impl ManagerWindow
{
    pub(crate) fn remove_mod_from_profile(&mut self, mod_id: &str)
    {
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        self.run_action("removed mod from profile", |game_root| {
            remove_mod_from_profile_json(game_root, ProfileModSelection { profile_name: &profile, mod_id: &mod_id })
        });
    }
}

impl ManagerWindow
{

    pub(crate) fn set_all_selected_profile_mods(&mut self, activation: ProfileModActivation)
    {
        let profile = self.selected_profile.to_owned();
        let label = activation.label();
        self.run_action(&format!("{label} all mods"), |game_root| {
            set_all_profile_mods(game_root, &profile, activation)
        });
    }
}
