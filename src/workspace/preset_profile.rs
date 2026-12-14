mod mix;
mod mix_plan;
mod diff;
mod deployed_target;
mod patch_recording;

pub(crate) use self::mix::{MixProfilePresetRequest, mix_profile_preset};
pub(crate) use self::mix_plan::{
    MixProfilePresetPlanRequest, PresetProfileMixPlan, mix_profile_preset_plan,
};
pub(crate) use self::diff::{PresetProfileDiffRequest, PresetProfileDifference, diff_profile_preset};
use self::deployed_target::{deployed_target, deployed_text, resolve_overlay_provider, source_for};
use self::patch_recording::record_preset_patch;

#[cfg(test)]
mod tests;
