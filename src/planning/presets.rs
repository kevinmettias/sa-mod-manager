mod entry;
mod document;
mod mix;
mod mix_plan;
mod difference;
mod patch_export;

pub(crate) use self::entry::{PresetEntry, parse_preset};
use self::entry::{entry_id, entry_match_key};
pub(crate) use self::document::{inspect_preset, read_preset_document};
pub(crate) use self::mix::{mix_presets, selected_mix_patches};
pub(crate) use self::mix_plan::{
    PresetMixPlanPick, mix_preset_plan, preset_mix_plan_document, read_preset_mix_plan,
};
pub(crate) use self::difference::{PresetDifference, PresetValueAt, diff_presets};
pub(crate) use self::patch_export::preset_patch_document;

#[cfg(test)]
mod tests;
