//! Unit tests for profile compatibility checks, one child per area, with the fixture values they share.

use super::*;

mod fixture_values;
mod manual_steps;
mod explain;
mod file_conflicts;
mod provider_differences;
mod content_hazards;
mod catalog_rules;

use self::fixture_values::SAMPLE_LOAD_ORDER;
use self::fixture_values::SAMPLE_FILE_COUNT;
use self::fixture_values::SAMPLE_PAIR_COUNT;
use self::fixture_values::SAMPLE_SHARED;
use self::fixture_values::SAMPLE_UNDECIDED;
use self::fixture_values::SAMPLE_SECOND_LOAD_ORDER;
use self::fixture_values::SAMPLE_FIRST_LOAD_ORDER;
use self::fixture_values::SAMPLE_NEXT_LOAD_ORDER;
use self::fixture_values::SAMPLE_FIRST_MATCHING_LINE;
use self::fixture_values::SAMPLE_NEXT_MATCHING_LINE;
