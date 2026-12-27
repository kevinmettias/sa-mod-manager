//! Tests that extraction stops at the byte and entry budget.

use crate::prelude::FixtureValue;
use super::super::{ExtractBudget, extract_zip_to_directory};
use super::*;

pub(super) const SAMPLE_PAYLOAD_BYTES: usize = 64;

pub(super) const SAMPLE_BUDGET_BYTES: u64 = 16;

pub(super) const SAMPLE_BUDGET_ENTRIES: usize = 100;

pub(super) const SAMPLE_LARGE_BUDGET_BYTES: u64 = 1 << 20;

#[test]
fn extraction_enforces_total_byte_budget()
{
    let root = test_root("zip_byte_budget");
    let package = root.join("big.zip");
    let payload = "x".repeat(SAMPLE_PAYLOAD_BYTES);
    write_zip_package(&package, &[("data/file.bin", payload.as_str())]);

    let budget = ExtractBudget::with_limits(SAMPLE_BUDGET_BYTES, SAMPLE_BUDGET_ENTRIES);
    let err = extract_zip_to_directory(&package, &root.join("out"), &budget)
        .unwrap_err()
        .to_string();

    assert!(err.contains("extraction limit"));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}

#[test]
fn extraction_enforces_entry_count_budget()
{
    let root = test_root("zip_entry_budget");
    let package = root.join("many.zip");
    write_zip_package(&package, &[("left.txt", "a"), ("right.txt", "b")]);

    let budget = ExtractBudget::with_limits(SAMPLE_LARGE_BUDGET_BYTES, 1);
    let err = extract_zip_to_directory(&package, &root.join("out"), &budget)
        .unwrap_err()
        .to_string();

    assert!(err.contains("extraction limit"));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
}
