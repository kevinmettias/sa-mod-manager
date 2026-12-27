mod entry;
mod document;
mod mix;
mod mix_plan;
mod difference;
mod patch_export;

pub use self::entry::{PresetEntry, parse_preset};
use self::entry::{entry_id, entry_match_key};
pub use self::document::{inspect_preset, read_preset_document};
pub use self::mix::mix_presets;
pub use self::mix::selected_mix_patches;
pub use self::mix_plan::{
    PresetMixPlanPick, mix_preset_plan, preset_mix_plan_document, read_preset_mix_plan,
};
pub use self::difference::{PresetDifference, diff_presets};
pub use self::difference::PresetValueAt;
pub use self::patch_export::preset_patch_document;

#[cfg(test)]
mod tests;
