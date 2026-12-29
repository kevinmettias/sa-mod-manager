//! How a value is laid out in a text: `{:#010X}` and `%-8.2f` ask for the same things.

use std::fmt::Write;

/// A template may ask for any width, and this is wide enough.
const MOST_WIDTH: usize = 4096;
const MOST_DIGITS: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Align
{
    Left,
    Middle,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Layout
{
    pub fill: char,
    pub align: Option<Align>,
    /// `+` or a space before a number that is not negative.
    pub sign: Option<char>,
    /// `0x` before a number in hex.
    pub is_prefixed: bool,
    pub is_filled_with_zeros: bool,
    pub width: usize,
    pub precision: Option<usize>,
    /// `x`, `d`, `f`, ..., or a space when it is not said.
    pub letter: char,
}

impl Default for Layout
{
    fn default() -> Self
    {
        return Self { fill: ' ', align: None, sign: None, is_prefixed: false, is_filled_with_zeros: false, width: 0, precision: None, letter: ' ' };
    }
}

impl Layout
{
    pub fn whole(&self, number: i128) -> String
    {
        let size = number.unsigned_abs();
        let digits = match self.letter
        {
            'x' | 'p' => format!("{size:x}"),
            'X' => format!("{size:X}"),
            'o' => format!("{size:o}"),
            'b' | 'B' => format!("{size:b}"),
            _ => size.to_string(),
        };
        let prefix = match self.letter
        {
            'x' if self.is_prefixed => "0x",
            'p' => "0x",
            'X' if self.is_prefixed => "0X",
            'o' if self.is_prefixed => "0",
            'b' if self.is_prefixed => "0b",
            'B' if self.is_prefixed => "0B",
            _ => "",
        };
        // In C the precision is the least number of digits.
        let digits = format!("{digits:0>width$}", width = self.precision.unwrap_or_default().min(MOST_WIDTH));
        return self.number(number < 0, prefix, &digits);
    }

    pub fn real(&self, number: f64) -> String
    {
        let size = number.abs();
        let precision = self.precision.unwrap_or(6).min(MOST_DIGITS);
        let digits = match self.letter
        {
            _ if !size.is_finite() => size.to_string().to_lowercase(),
            'f' | 'F' => format!("{size:.precision$}"),
            'e' => with_exponent(size, precision),
            'E' => with_exponent(size, precision).to_uppercase(),
            'g' | 'G' => shortest(size, precision),
            _ => self.precision.map_or_else(|| return size.to_string(), |precision| return shortest(size, precision.min(MOST_DIGITS))),
        };
        return self.number(number.is_sign_negative() && !number.is_nan(), "", &digits);
    }

    fn number(&self, is_negative: bool, prefix: &str, digits: &str) -> String
    {
        let sign = if is_negative { "-".to_string() } else { self.sign.map_or_else(String::new, String::from) };
        let taken = sign.len().saturating_add(prefix.len());
        if self.is_filled_with_zeros && self.align.is_none()
        {
            let width = self.width.min(MOST_WIDTH).saturating_sub(taken);
            return format!("{sign}{prefix}{digits:0>width$}");
        }
        return self.placed(&format!("{sign}{prefix}{digits}"), Align::Right);
    }

    pub fn text(&self, text: &str) -> String
    {
        let cut: String = text.chars().take(self.precision.unwrap_or(usize::MAX)).collect();
        return self.placed(&cut, Align::Left);
    }

    fn placed(&self, text: &str, usual: Align) -> String
    {
        let missing = self.width.min(MOST_WIDTH).saturating_sub(text.chars().count());
        let before = match self.align.unwrap_or(usual)
        {
            Align::Left => 0,
            Align::Middle => missing / 2,
            Align::Right => missing,
        };
        let fill = |count: usize| return String::from(self.fill).repeat(count);
        return format!("{}{text}{}", fill(before), fill(missing.saturating_sub(before)));
    }
}

/// `1.500000e+03`
fn with_exponent(size: f64, precision: usize) -> String
{
    let written = format!("{size:.precision$e}");
    let (digits, exponent) = written.split_once('e').unwrap_or((&written, "0"));
    let (sign, exponent) = exponent.strip_prefix('-').map_or(('+', exponent), |exponent| return ('-', exponent));
    let mut text = digits.to_string();
    // Writing into a text cannot fail.
    let _ = write!(text, "e{sign}{exponent:0>2}");
    return text;
}

/// As many digits as `precision` says, without zeros at the end.
fn shortest(size: f64, precision: usize) -> String
{
    let precision = precision.max(1);
    let last = precision.saturating_sub(1);
    let written = format!("{size:.last$e}");
    let exponent: i64 = written.split_once('e').and_then(|(_, exponent)| return exponent.parse().ok()).unwrap_or_default();
    let trim = |digits: &str| return if digits.contains('.') { digits.trim_end_matches('0').trim_end_matches('.').to_string() } else { digits.to_string() };
    if exponent < -4 || exponent >= i64::try_from(precision).unwrap_or(i64::MAX)
    {
        let whole = with_exponent(size, last);
        let (digits, exponent) = whole.split_once('e').unwrap_or((&whole, "+00"));
        return format!("{}e{exponent}", trim(digits));
    }
    let after = usize::try_from(i64::try_from(last).unwrap_or(i64::MAX).saturating_sub(exponent)).unwrap_or_default();
    return trim(&format!("{size:.after$}"));
}
