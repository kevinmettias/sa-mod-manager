//! Tests of mod.json generation, re-import merging and in-place edits, one file per behavior, and the temp roots they share.

use super::*;
use super::merge::merge_mod_config;
use crate::prelude::FixtureValue;

mod temp_roots;
mod reimport_fields;
mod reimport_roots;
mod review;
mod install_root_edits;
mod readme_constraints;
mod stored_options;
mod unplanned_payloads;

use self::temp_roots::test_root;
use self::temp_roots::remove_directory_if_exists;
