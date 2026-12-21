//! Tests of save sets, one file per operation under judgment, and the fixture game roots and saves they build on.

use super::*;

mod fixtures;
mod capture;
mod restore;
mod object_gc;
mod revision_import;
mod artifact_links;
mod revision_labels;
mod branching;
mod profile_binding;
mod revision_diff;
#[cfg(feature = "game-support")]
mod save_times;

use self::fixtures::SAMPLE_FILE_COUNT;
use self::fixtures::fixture;
use self::fixtures::write_save;
