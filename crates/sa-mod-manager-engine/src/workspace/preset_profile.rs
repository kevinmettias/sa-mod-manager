mod mix;
mod mix_plan;
mod diff;
mod deployed_target;
mod patch_recording;

pub use self::mix::{MixProfilePresetRequest, mix_profile_preset};
pub use self::mix_plan::{
    MixProfilePresetPlanRequest, PresetProfileMixPlan, mix_profile_preset_plan,
};
pub use self::diff::{PresetProfileDiffRequest, diff_profile_preset};
pub use self::diff::PresetProfileDifference;
use self::deployed_target::{deployed_target, deployed_text, resolve_overlay_provider, source_for};
use self::patch_recording::record_preset_patch;

#[cfg(test)]
mod tests;
