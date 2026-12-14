//! Tests of preset parsing, mixing, diffing, mix plans and patch export, one
//! file per topic.

use super::*;

mod fixture_values;
mod section_parsing;
mod config_dialects;
mod overlay_selection;
mod mix_invariants;
mod value_comparison;
mod patch_export;
mod mix_plan;
mod legacy_encoding;

use self::fixture_values::{
    EVERY_THIRD_KEY, GENERATED_KEY_SPREAD, LCG_INCREMENT, LCG_MULTIPLIER, LCG_SHIFT,
    MIN_GENERATED_KEYS, PERCENT, SAMPLE_DIFF_COUNT, SAMPLE_ENCODED_BYTES, SAMPLE_ENTRY_COUNT,
    SAMPLE_SEEDS, SECOND_ENTRY_INDEX,
};
