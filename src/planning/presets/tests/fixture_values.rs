//! Fixture values shared by the preset tests.


/// Fixture values shared by the test modules: the preset under judgment is
/// what these name.
#[cfg(test)]
pub(super) const SAMPLE_ENTRY_COUNT: usize = 3;

#[cfg(test)]
pub(super) const SECOND_ENTRY_INDEX: usize = 2;

#[cfg(test)]
pub(super) const SAMPLE_DIFF_COUNT: usize = 2;

#[cfg(test)]
pub(super) const LCG_MULTIPLIER: u64 = 6364136223846793005;

#[cfg(test)]
pub(super) const LCG_INCREMENT: u64 = 1442695040888963407;

#[cfg(test)]
pub(super) const LCG_SHIFT: u32 = 33;

#[cfg(test)]
pub(super) const SAMPLE_SEEDS: u64 = 40;

#[cfg(test)]
pub(super) const MIN_GENERATED_KEYS: usize = 3;

#[cfg(test)]
pub(super) const GENERATED_KEY_SPREAD: u64 = 6;

#[cfg(test)]
pub(super) const PERCENT: u64 = 100;

#[cfg(test)]
pub(super) const EVERY_THIRD_KEY: u64 = 3;

#[cfg(test)]
pub(super) const SAMPLE_ENCODED_BYTES: [u8; 2] = [0xE7, 0xE3];
