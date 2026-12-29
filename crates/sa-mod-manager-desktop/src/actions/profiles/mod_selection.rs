//! Adding, removing, enabling and ordering the mods a profile includes.

use crate::workspace::ProfileModSelection;
use super::super::super::window::{ManagerWindow, SwitchedMods};
use super::{add_mod_to_profile_json, ProfileModActivation, set_profile_mod_activation, set_profile_mod_order_list, remove_mod_from_profile_json, set_all_profile_mods, set_profile_mods_on};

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

    /// The mods of the selected profile that are on.
    pub(crate) fn mods_on(&self) -> Vec<String>
    {
        let mods = self.state.selected_profile.iter().flat_map(|profile| return &profile.mods);
        return mods.filter(|entry| return entry.enabled).map(|entry| return entry.id.clone()).collect();
    }

    /// Switch all of them, and keep in mind which were on: `put_back_mods` has them on again.
    pub(crate) fn set_all_selected_profile_mods(&mut self, activation: ProfileModActivation)
    {
        let profile = self.selected_profile.to_owned();
        let were_on = self.mods_on();
        let label = activation.label();
        self.run_action(&format!("{label} all mods"), |game_root| {
            set_all_profile_mods(game_root, &profile, activation)
        });
        // Off and on again right after it is still about what was there before both.
        let is_known = self.profile_panel.switched.as_ref().is_some_and(|switched| return switched.profile == profile);
        let is_whole = were_on.is_empty() || were_on.len() == self.state.selected_profile.as_ref().map_or(0, |profile| return profile.mods.len());
        if self.last_error.is_none() && !(is_known && is_whole)
        {
            self.profile_panel.switched = Some(SwitchedMods { profile, were_on });
        }
    }

    /// The mods that were on in the selected profile before all were switched, where that
    /// is another choice than the one there is now.
    pub(crate) fn mods_to_put_back(&self) -> Option<&[String]>
    {
        let switched = self.profile_panel.switched.as_ref().filter(|switched| return switched.profile == self.selected_profile)?;
        return (switched.were_on != self.mods_on()).then_some(switched.were_on.as_slice());
    }

    pub(crate) fn put_back_mods(&mut self)
    {
        let Some(were_on) = self.mods_to_put_back().map(<[String]>::to_vec) else
        {
            return;
        };
        let profile = self.selected_profile.to_owned();
        self.run_action("put back which mods were on", |game_root| {
            set_profile_mods_on(game_root, &profile, &were_on)
        });
        if self.last_error.is_none()
        {
            self.profile_panel.switched = None;
        }
    }
}
