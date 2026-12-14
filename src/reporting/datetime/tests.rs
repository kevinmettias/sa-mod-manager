//! Unit tests for the human-readable UTC timestamp formatter.

use super::*;

const ONE_DAY_UNIX: u64 = SECONDS_PER_DAY;

const BILLION_SECONDS_UNIX: u64 = 1_000_000_000;

const RECENT_SAMPLE_UNIX: u64 = 1_700_000_000;

#[test]
fn human_datetime_formats_known_timestamps()
{
    assert_eq!(human_datetime(0), "—");
    assert_eq!(human_datetime(ONE_DAY_UNIX), "1970-01-02 00:00:00 UTC");
    assert_eq!(
        human_datetime(BILLION_SECONDS_UNIX),
        "2001-09-09 01:46:40 UTC"
    );
    assert_eq!(
        human_datetime(RECENT_SAMPLE_UNIX),
        "2023-11-14 22:13:20 UTC"
    );
}
