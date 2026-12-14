//! Adoption tests, grouped by the game or the adoption behavior each file exercises.

use super::*;

mod applied_run;
mod modloader_report;
mod profile_merge;
mod mod_matching;
mod identity_roots;
mod gta_iv;
mod saints_row;

/// Fixture values: the adopted profile under judgment is what these name.
const SAMPLE_TWO: usize = 2;
const SAMPLE_THREE: usize = 3;
