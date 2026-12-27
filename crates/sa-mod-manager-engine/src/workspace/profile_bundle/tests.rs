//! Tests of exporting a profile as a bundle and importing it back, grouped by what each import must decide.

use super::*;

mod fixtures;
mod round_trip;
mod mod_sources;
mod companion_files;
mod owner_decisions;
mod game_mismatch;

use self::fixtures::SAMPLE_LOAD_ORDER;
use self::fixtures::bundle_root;
use self::fixtures::write_empty_profile;
