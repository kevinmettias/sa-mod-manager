//! Everything the bytes at one place could be: the table beside a byte view.

use crate::source::ByteSource;
use crate::values::{Endian, NumberKind, TextKind, ValueKind, hex};

/// The longest thing that is read at one place.
const LONGEST: usize = 16;
const TEXT_BYTES: usize = 32;
const SECONDS_OF_A_DAY: i64 = 86_400;
/// Windows counts from 1601, in tenths of a microsecond.
const WINDOWS_TICKS_OF_A_SECOND: i64 = 10_000_000;
const SECONDS_FROM_1601: i64 = 11_644_473_600;

/// One way to read the bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading
{
    pub name: &'static str,
    pub text: String,
    /// The kind a new value can be written as, where it can.
    pub kind: Option<ValueKind>,
}

/// What stands at `at`, read in every way for which there are enough bytes.
#[must_use]
pub fn readings(source: &dyn ByteSource, at: u64, endian: Endian) -> Vec<Reading>
{
    let bytes = source.bytes_up_to(at, LONGEST);
    let mut rows = Vec::new();
    let mut add = |name: &'static str, text: Option<String>, kind: Option<ValueKind>| {
        rows.extend(text.map(|text| return Reading { name, text, kind }));
    };
    add("binary", bytes.first().map(|byte| return format!("{byte:08b}")), None);
    for number in NumberKind::ALL
    {
        let kind = ValueKind::Number(number, endian);
        add(number.id(), kind.show(&bytes), Some(kind));
    }
    add("bool", bytes.first().and_then(|byte| return ["false", "true"].get(usize::from(*byte))).map(ToString::to_string), None);
    let text = source.bytes_up_to(at, TEXT_BYTES);
    for kind in [TextKind::Utf8, if endian == Endian::Little { TextKind::Utf16 } else { TextKind::Utf16Big }]
    {
        let shown = kind.decode(&text);
        let is_text = !shown.is_empty() && !shown.chars().any(|character| return character.is_control() || character == '\u{FFFD}');
        add(kind.id(), is_text.then_some(shown), Some(ValueKind::Text(kind)));
    }
    let whole = |kind: NumberKind| return kind.decode(&bytes, endian).and_then(|number| return i64::try_from(number.as_whole()?).ok());
    add("unix time", whole(NumberKind::U32).and_then(moment), None);
    add("unix time 64", whole(NumberKind::I64).and_then(moment), None);
    add("windows time", whole(NumberKind::I64).and_then(windows_moment), None);
    add("dos time", whole(NumberKind::U32).and_then(dos_moment), None);
    add("uleb128", unsigned_leb(&bytes), None);
    add("guid", guid(&bytes), None);
    add("color", bytes.get(..4).map(|color| return format!("#{}", hex(color).replace(' ', ""))), None);
    return rows;
}

/// `2004-10-26 12:00:00` for the seconds since 1970, in the years a file can be from.
fn moment(seconds: i64) -> Option<String>
{
    let days = seconds.checked_div_euclid(SECONDS_OF_A_DAY)?;
    let rest = seconds.checked_rem_euclid(SECONDS_OF_A_DAY)?;
    let (year, month, day) = day_of(days)?;
    let is_likely = (1970..=9999).contains(&year);
    return is_likely.then(|| return format!("{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}", rest / 3600, rest / 60 % 60, rest % 60));
}

/// The date that is `days` after the first of 1970, counted in years that begin in March.
fn day_of(days: i64) -> Option<(i64, i64, i64)>
{
    let shifted = days.checked_add(719_468)?;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let leaps = (of_era / 1460).checked_sub(of_era / 36_524)?.checked_add(of_era / 146_096)?;
    let year_of_era = of_era.checked_sub(leaps)? / 365;
    let before = year_of_era.checked_mul(365)?.checked_add(year_of_era / 4)?.checked_sub(year_of_era / 100)?;
    let of_year = of_era.checked_sub(before)?;
    let from_march = of_year.checked_mul(5)?.checked_add(2)? / 153;
    let day = of_year.checked_sub(from_march.checked_mul(153)?.checked_add(2)? / 5)?.checked_add(1)?;
    let month = if from_march < 10 { from_march.checked_add(3)? } else { from_march.checked_sub(9)? };
    let year = year_of_era.checked_add(era.checked_mul(400)?)?.checked_add(i64::from(month <= 2))?;
    return Some((year, month, day));
}

fn windows_moment(ticks: i64) -> Option<String>
{
    return moment(ticks.checked_div(WINDOWS_TICKS_OF_A_SECOND)?.checked_sub(SECONDS_FROM_1601)?);
}

/// The date in the high half and the time in the low half, as zip files have it.
fn dos_moment(both: i64) -> Option<String>
{
    let bits = |from: u32, count: u32| return (both >> from) & (1_i64 << count).saturating_sub(1);
    let (year, month, day) = (bits(25, 7).saturating_add(1980), bits(21, 4), bits(16, 5));
    let (hour, minute, second) = (bits(11, 5), bits(5, 6), bits(0, 5).saturating_mul(2));
    let is_one = (1..=12).contains(&month) && (1..=31).contains(&day) && hour < 24 && minute < 60 && second < 60;
    return is_one.then(|| return format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}"));
}

fn unsigned_leb(bytes: &[u8]) -> Option<String>
{
    let last = bytes.iter().take(10).position(|byte| return byte & 0x80 == 0)?;
    let value = bytes.get(..=last)?.iter().rev().fold(0_u128, |value, byte| return (value << 7) | u128::from(byte & 0x7F));
    return Some(format!("{value} ({} bytes)", last.saturating_add(1)));
}

fn guid(bytes: &[u8]) -> Option<String>
{
    let first = u32::from_le_bytes(*bytes.first_chunk()?);
    let [second, third] = [4..6, 6..8].map(|range| return bytes.get(range).and_then(<[u8]>::first_chunk).map(|pair| return u16::from_le_bytes(*pair)));
    let [fourth, last] = [8..10, 10..16].map(|range| return bytes.get(range).map(|part| return hex(part).replace(' ', "")));
    return Some(format!("{{{first:08X}-{:04X}-{:04X}-{}-{}}}", second?, third?, fourth?, last?));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn read(bytes: &[u8], endian: Endian, name: &str) -> Option<String>
    {
        let rows = readings(&bytes, 0, endian);
        return rows.into_iter().find(|row| return row.name == name).map(|row| return row.text);
    }

    #[test]
    fn the_bytes_of_one_place_are_read_every_way()
    {
        let bytes = [0x80, 0x86, 0x7E, 0x41, 0, 0, 0, 0];
        assert_eq!(read(&bytes, Endian::Little, "u32").as_deref(), Some("1098811008"));
        assert_eq!(read(&bytes, Endian::Little, "unix time").as_deref(), Some("2004-10-26 17:16:48"));
        assert_eq!(read(&bytes, Endian::Little, "unix time 64").as_deref(), Some("2004-10-26 17:16:48"));
        assert_eq!(read(&bytes, Endian::Big, "u16").as_deref(), Some("32902"));
        assert_eq!(read(&bytes, Endian::Little, "binary").as_deref(), Some("10000000"));
        assert_eq!(read(&bytes, Endian::Little, "guid"), None, "there are only eight");
        let sixteen: Vec<u8> = (0..16).collect();
        assert_eq!(read(&sixteen, Endian::Little, "guid").as_deref(), Some("{03020100-0504-0706-0809-0A0B0C0D0E0F}"));
        assert_eq!(read(&bytes[..1], Endian::Little, "u16"), None);
        assert_eq!(read(&[], Endian::Little, "u8"), None);
    }

    #[test]
    fn dates_are_those_of_the_calendar()
    {
        let day = |date: &str| return moment(date.parse::<i64>().expect("seconds"));
        assert_eq!(day("0").as_deref(), Some("1970-01-01 00:00:00"));
        assert_eq!(day("951782400").as_deref(), Some("2000-02-29 00:00:00"));
        assert_eq!(day("4107542399").as_deref(), Some("2100-02-28 23:59:59"));
        assert_eq!(day("-1"), None);
        assert_eq!(windows_moment(116_444_736_000_000_000).as_deref(), Some("1970-01-01 00:00:00"));
        assert_eq!(dos_moment(0x3159_6000).as_deref(), Some("2004-10-25 12:00:00"));
    }

    #[test]
    fn a_text_is_only_shown_where_there_is_one()
    {
        assert_eq!(read(b"CJ\0", Endian::Little, "text").as_deref(), Some("CJ"));
        assert_eq!(read(b"\x01\x02", Endian::Little, "text"), None);
        assert_eq!(read(&[0xE5, 0x8E, 0x26], Endian::Little, "uleb128").as_deref(), Some("624485 (3 bytes)"));
    }
}
