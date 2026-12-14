//! A profile's launch settings: arguments, executable, variant, online policy, and its enabled and retargeted install roots.

use crate::workspace::ProfileRootSelector;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use crate::workspace::ProfileRootEnabledState;
use super::{Executable, set_profile_launch_args, set_profile_launch_executable, set_profile_variant, set_profile_online_risk_acknowledged, ProfileModActivation, OnlinePolicy, set_profile_online_policy, set_profile_root_override, set_profile_root_target};

pub(in crate::ui) struct ProfileRootToggle<'a>
{
    pub(in crate::ui) mod_id: &'a str,
    pub(in crate::ui) source: &'a str,
    pub(in crate::ui) state: ProfileRootEnabledState,
}

pub(in crate::ui) struct ProfileRootTargetEdit<'a>
{
    pub(in crate::ui) mod_id: &'a str,
    pub(in crate::ui) source: &'a str,
    pub(in crate::ui) target: &'a str,
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn save_launch_args(&mut self)
    {
        // Space-separated tokens become launch arguments, matching `profile-args`;
        // double quotes keep one with spaces whole, as a shell would.
        let args = Executable::split_arguments(&self.inputs.launch_args);
        let profile = self.selected_profile.to_owned();
        self.run_action("saved launch args", |game_root| {
            set_profile_launch_args(game_root, &profile, args)
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn save_launch_executable(&mut self)
    {
        let value = self.inputs.launch_executable.trim().to_string();
        let launcher = if value.is_empty() { None } else { Some(value) };
        let profile = self.selected_profile.to_owned();
        self.run_action("saved launcher", |game_root| {
            set_profile_launch_executable(game_root, &profile, launcher)
        });
    }
}

impl SanAndreasModUi
{

    /// Bind the selected profile to a launch variant (blank clears it). An
    /// explicit `--variant` at launch still wins over this.
    pub(in crate::ui) fn save_profile_variant(&mut self)
    {
        let value = self.inputs.profiles.variant.trim().to_string();
        let variant = if value.is_empty() {
            None
        } else {
            Some(value)
        };
        let profile = self.selected_profile.to_owned();
        self.run_action("saved profile variant", |game_root| {
            set_profile_variant(game_root, &profile, variant)
        });
    }
}

impl SanAndreasModUi
{

    /// Declare whether the selected profile is for online or single-player play.
    pub(in crate::ui) fn acknowledge_online_risk_from_ui(&mut self, acknowledged: bool)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_online_risk_acknowledged(
            &game_root,
            &profile,
            if acknowledged
            {
                ProfileModActivation::Enabled
            }
            else
            {
                ProfileModActivation::Disabled
            },
        )
        {
            Ok(()) =>
            {
                self.last_error = None;
                self.status = if acknowledged
                {
                    "acknowledged online play with this profile's mods".to_string()
                }
                else
                {
                    "online risk acknowledgement cleared".to_string()
                };
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn set_profile_online_policy_from_ui(&mut self, policy: OnlinePolicy)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("saved online policy", |game_root| {
            set_profile_online_policy(game_root, &profile, policy)
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn set_profile_root_enabled(&mut self, toggle: ProfileRootToggle<'_>)
    {
        let mod_id = toggle.mod_id;
        let source = toggle.source;
        let state = toggle.state;
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        let source = source.to_string();
        self.run_action("updated root override", |game_root| {
            let selector = ProfileRootSelector {
                profile_name: &profile,
                mod_id: &mod_id,
                source: &source,
            };
            set_profile_root_override(game_root, selector, state)
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn save_profile_root_target(&mut self, edit: ProfileRootTargetEdit<'_>)
    {
        let mod_id = edit.mod_id;
        let source = edit.source;
        let target = edit.target;
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        let source = source.to_string();
        let target = target.to_string();
        self.run_action("retargeted install root", |game_root| {
            let selector = ProfileRootSelector {
                profile_name: &profile,
                mod_id: &mod_id,
                source: &source,
            };
            set_profile_root_target(game_root, selector, &target)
        });
    }
}
