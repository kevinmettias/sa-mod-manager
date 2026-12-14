//! Tests of package extraction, entry reading and listing, one file per behaviour they check.

mod fixtures;
mod os_metadata;
mod entry_path_safety;
mod named_staging;
mod seven_zip;
mod zip_reading;
mod extract_budget;
mod backend_selection;
mod nested_unpacking;
mod zip_extraction;
mod legacy_code_pages;

use self::fixtures::SAMPLE_READ_LIMIT;
use self::fixtures::zip_bytes;
use self::fixtures::write_zip_package;
use self::fixtures::test_root;
use self::fixtures::remove_directory_if_exists;
