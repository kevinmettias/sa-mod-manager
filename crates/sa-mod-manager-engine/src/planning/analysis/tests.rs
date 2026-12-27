//! Tests for package analysis, one file per topic; the package fixtures they build on live in `fixtures`.

mod fixtures;
mod wrap_manifest;
mod archive_inspection;
mod package_metadata;
mod manual_payloads;
mod bootstrap_steps;
mod option_selection;
mod include_exclude_filters;
mod readme;
mod classification;

use self::fixtures::{
    REVIEW_CONFIDENCE_ASSERTION, SAMPLE_LEVELS, SAMPLE_LEVELS_02, SAMPLE_THREE, SAMPLE_THREE_02, SAMPLE_TWO,
    SAMPLE_TWO_02, describe_plan, plan_without_includes, remove_directory_if_exists, test_root, write_zip_package,
};
