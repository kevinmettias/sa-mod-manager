//! Fixture values the compose tests build their profiles from.

/// Composed profile entries carry ModLoader priority 100 per slot.
#[cfg(test)]
pub(super) const BASE_LOAD_ORDER: i32 = 100;

/// Fixture values: the composed profile under judgment is what this names.
#[cfg(test)]
pub(super) const SAMPLE_COUNT: usize = 2;
