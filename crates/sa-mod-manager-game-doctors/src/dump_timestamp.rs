//! Reads the timestamp embedded in a Saints Row crash-dump name.

/// A crash-dump timestamp is `YYYYMMDDHHMMSS`.
const DUMP_TIMESTAMP_BYTES: usize = 14;
const DUMP_YEAR_AT: usize = 0;
const DUMP_MONTH_AT: usize = 4;
const DUMP_DAY_AT: usize = 6;
const DUMP_HOUR_AT: usize = 8;
const DUMP_MINUTE_AT: usize = 10;
const DUMP_SECOND_AT: usize = 12;

/// The split `YYYYMMDD-HHMMSS` halves.
const SPLIT_DATE_DIGITS: usize = 8;
const SPLIT_TIME_DIGITS: usize = 6;

/// Render the timestamp embedded in a crash-dump name (`sr2_pc.exe.20261121210612.dmp`
/// or `SRTTR_20261122-130045`) as `YYYY-MM-DD HH:MM:SS`.
pub(crate) fn format_dump_timestamp(name: &str) -> Option<String>
{
    let bytes = name.as_bytes();
    let format = |digits: &str| {
        format!(
            "{}-{}-{} {}:{}:{} UTC",
            &digits[DUMP_YEAR_AT..DUMP_MONTH_AT],
            &digits[DUMP_MONTH_AT..DUMP_DAY_AT],
            &digits[DUMP_DAY_AT..DUMP_HOUR_AT],
            &digits[DUMP_HOUR_AT..DUMP_MINUTE_AT],
            &digits[DUMP_MINUTE_AT..DUMP_SECOND_AT],
            &digits[DUMP_SECOND_AT..DUMP_TIMESTAMP_BYTES]
        )
    };
    let embedded = bytes
        .windows(DUMP_TIMESTAMP_BYTES)
        .find(|window| window.iter().all(u8::is_ascii_digit))
        .and_then(|window| std::str::from_utf8(window).ok());
    if let Some(digits) = embedded
    {
        return Some(format(digits));
    }
    let (date, time) = name.split_once('-')?;
    let date: String = date.chars().filter(char::is_ascii_digit).collect();
    let time: String = time.chars().filter(char::is_ascii_digit).collect();
    let date_start = date.len().checked_sub(SPLIT_DATE_DIGITS)?;
    let date = date.get(date_start..)?;
    let time = time.get(..SPLIT_TIME_DIGITS)?;
    return Some(format(&format!("{date}{time}")));
}
