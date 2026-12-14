//! Tests for declared-dependency evaluation and `deps --satisfy`; the fixture writers and each tested behavior live under `tests/`.

use super::*;
use crate::reporting::state_directory;
use crate::workspace::load_profile_for_edit;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

mod fixtures;
mod status_classification;
mod platform_dependencies;
mod version_constraints;
mod provider_selection;
mod satisfy;

use self::fixtures::{
    DeclaredFixture, ModLinks, ProfileRowState, declared_entry, fixture_root, status_of,
    write_json, write_mod, write_mod_fixture, write_profile_row,
};
