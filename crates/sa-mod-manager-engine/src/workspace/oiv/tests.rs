//! Tests of reading and exporting `.oiv` packages, and the fixture values they share.

use super::*;

/// Fixture values shared by the test modules: the OpenIV assembly under
/// judgment is what these name.
#[cfg(test)]
const SAMPLE_TARGET_COUNT: usize = 3;

#[cfg(test)]
const THIRD_TARGET_INDEX: usize = 2;

#[cfg(test)]
mod package_export;

#[cfg(test)]
mod assembly_reading;
