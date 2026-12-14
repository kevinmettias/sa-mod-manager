//! Mixing settings from a losing provider into the deployed config: the remix form, its preview and recorded recipes.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{list_profile_configs, ConfigFilter, diff_profile_preset, PresetProfileDiffRequest, PresetProfileDifference, mix_profile_preset, MixProfilePresetRequest, read_preset_mix_plan, Path, MixProfilePresetPlanRequest, mix_profile_preset_plan, PresetProfileMixPlan};

impl SanAndreasModUi
{

    /// Load the profile's key=value configs for the remix form's discovery
    /// list (the configs command's data).
    pub(in crate::ui) fn load_profile_configs(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match list_profile_configs(
            &game_root,
            &profile,
            ConfigFilter {
                pattern: None,
                from_mod: None,
            },
        )
        {
            Ok(configs) =>
            {
                self.last_error = None;
                self.status = format!("{} config(s) in {profile}", configs.len());
                self.profile_panel.configs = Some(configs);
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    /// Load the settings that differ between a deployed config's winner and a
    /// losing provider, for the Play panel's preset remix form.
    pub(in crate::ui) fn preview_preset_difference(&mut self)
    {
        let target = self.inputs.preset.target.trim().to_string();
        if target.is_empty()
        {
            self.status = "preset remix needs a game-relative config target".to_string();
            return;
        }
        let overlay = self.inputs.preset.from.trim();
        let overlay_mod = if overlay.is_empty() { None } else { Some(overlay) };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match diff_profile_preset(PresetProfileDiffRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            overlay_mod,
        })
        {
            Ok(difference) => self.preset_diff_loaded(difference),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    /// Store a loaded preset diff for the remix form and report its size.
    pub(in crate::ui::actions) fn preset_diff_loaded(&mut self, difference: PresetProfileDifference)
    {
        let count = difference.differences.len();
        let target = difference.target.clone();
        self.preset_diff = Some(difference);
        self.last_error = None;
        self.status = format!(
            "{}: {count} differing setting(s) in {target}",
            self.selected_profile
        );
    }
}

impl SanAndreasModUi
{

    /// Record the form's chosen settings from the losing provider as profile
    /// patches (an empty selector list takes every shared differing setting).
    pub(in crate::ui) fn mix_preset_from_inputs(&mut self)
    {
        let selectors: Vec<String> = self
            .inputs
            .preset
            .only
            .split(',')
            .map(str::trim)
            .filter(|selector| !selector.is_empty())
            .map(str::to_string)
            .collect();
        self.mix_preset_selectors(&selectors);
    }
}

impl SanAndreasModUi
{

    /// Take one setting from the previewed losing provider immediately.
    pub(in crate::ui) fn take_preset_setting(&mut self, identity: &str)
    {
        self.mix_preset_selectors(&[identity.to_string()]);
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui::actions) fn mix_preset_selectors(&mut self, selectors: &[String])
    {
        let target = self.inputs.preset.target.trim().to_string();
        let overlay = self.inputs.preset.from.trim().to_string();
        let missing_input = target.is_empty() || overlay.is_empty();
        if missing_input
        {
            self.status = "preset remix needs a target and a losing provider".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match mix_profile_preset(MixProfilePresetRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            overlay_mod: Some(&overlay),
            selectors,
            dry_run: false,
        })
        {
            Ok(mix) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: recorded {} setting(s) from {} in {}",
                    mix.operations, mix.overlay_mod, mix.target
                );
                self.refresh();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{
    /// Apply a `preset mix-plan` recipe to the deployed config: each pick names
    /// a losing provider and optional selectors, recorded in recipe order so a
    /// later pick wins for a key more than one provider changes.
    pub(in crate::ui) fn mix_preset_from_recipe(&mut self)
    {
        let target = self.inputs.preset.target.trim().to_string();
        let plan_path = self.inputs.preset.plan.trim().to_string();
        if target.is_empty() || plan_path.is_empty()
        {
            self.status = "preset recipe needs a target and a recipe file".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let picks = match read_preset_mix_plan(Path::new(&plan_path))
        {
            Ok(picks) => picks,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = MixProfilePresetPlanRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            picks: &picks,
            dry_run: false,
        };
        match mix_profile_preset_plan(request)
        {
            Ok(plan) => self.preset_recipe_recorded(&profile, plan),
            Err(err) => self.record_error(err),
        }
    }

    pub(in crate::ui::actions) fn preset_recipe_recorded(&mut self, profile: &str, plan: PresetProfileMixPlan)
    {
        let operations = plan.operations;
        let picks = plan.picks.len();
        let target = plan.target;
        self.last_error = None;
        self.status = format!(
            "{profile}: recorded {operations} setting(s) from {picks} provider(s) in {target}"
        );
        self.refresh();
    }

}
