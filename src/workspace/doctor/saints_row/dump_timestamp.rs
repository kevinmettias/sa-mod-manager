//! Reads the timestamp embedded in a Saints Row crash-dump name.

/// A crash-dump timestamp is `YYYYMMDDHHMMSS`.
pub(in crate::workspace::doctor) const DUMP_TIMESTAMP_BYTES: usize = 14;

pub(in crate::workspace::doctor) const DUMP_YEAR_AT: usize = 0;

pub(in crate::workspace::doctor) const DUMP_MONTH_AT: usize = 4;

pub(in crate::workspace::doctor) const DUMP_DAY_AT: usize = 6;

pub(in crate::workspace::doctor) const DUMP_HOUR_AT: usize = 8;

pub(in crate::workspace::doctor) const DUMP_MINUTE_AT: usize = 10;

pub(in crate::workspace::doctor) const DUMP_SECOND_AT: usize = 12;

/// The split `YYYYMMDD-HHMMSS` halves.
pub(in crate::workspace::doctor) const SPLIT_DATE_DIGITS: usize = 8;

pub(in crate::workspace::doctor) const SPLIT_TIME_DIGITS: usize = 6;

/// Render the timestamp embedded in a crash-dump name (`sr2_pc.exe.20261121210612.dmp`
/// or `SRTTR_20261122-130045`) as `YYYY-MM-DD HH:MM:SS`.
pub(in crate::workspace::doctor) fn format_dump_timestamp(name: &str) -> Option<String>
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
    for start in 0..bytes.len().saturating_sub(DUMP_TIMESTAMP_BYTES - 1)
    {
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if bytes[start..start + DUMP_TIMESTAMP_BYTES].iter().all(u8::is_ascii_digit)
            && name.is_char_boundary(start)
            && name.is_char_boundary(start + DUMP_TIMESTAMP_BYTES)
        {
            return Some(format(&name[start..start + DUMP_TIMESTAMP_BYTES]));
        }
    }
    // `YYYYMMDD-HHMMSS`: combine the date and time halves.
    let (date, time) = name.split_once('-')?;
    let date: String = date.chars().filter(char::is_ascii_digit).collect();
    let time: String = time.chars().filter(char::is_ascii_digit).collect();
    if date.len() >= SPLIT_DATE_DIGITS && time.len() >= SPLIT_TIME_DIGITS
    {
        let date = &date[date.len() - SPLIT_DATE_DIGITS..];
        let time = &time[..SPLIT_TIME_DIGITS];
        return Some(format(&format!("{date}{time}")));
    }
    return None;
}
