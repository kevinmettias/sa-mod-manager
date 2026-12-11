include!("actions_parts/part_01.rs");
include!("actions_parts/part_02.rs");
include!("actions_parts/part_03.rs");
include!("actions_parts/part_04.rs");
include!("actions_parts/part_05.rs");

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;

    /// A finished (stale) UI run: its journal records one materialized file.
    struct StaleUiRun
    {
        journal: PathBuf,
        materialized: PathBuf,
    }
/// Fixture values: the UI state under judgment is what these name.
const STALE_WATCH_SECS: u64 = 3;
const SAMPLE_LOAD_ORDER: i32 = 100;
const CONFIDENCE_HIGH: f32 = 0.90;
const CONFIDENCE_MEDIUM: f32 = 0.72;
const CONFIDENCE_LOW: f32 = 0.40;
const SAMPLE_LINE: usize = 8;

    include!("actions_parts/part_04_tests_01.rs");
}
