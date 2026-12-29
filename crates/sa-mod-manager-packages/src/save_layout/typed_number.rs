//! Numbers as a person writes them, and as this program shows them.

use std::borrow::Cow;

/// What stands between the thousands of a number: a comma, or a space of any width.
const BETWEEN_THOUSANDS: [char; 4] = [',', ' ', '\u{a0}', '\u{202f}'];

/// A typed number without what only helps to read it: the dollar sign before it, and what
/// stands between its thousands. Whatever is no such number comes back as it was typed.
pub fn plain_number(typed: &str) -> Cow<'_, str>
{
    let typed = typed.trim();
    let (sign, amount) = typed.strip_prefix('-').map_or(("", typed), |amount| return ("-", amount));
    let figures = amount.strip_prefix('$').map_or(amount, str::trim_start);
    let (whole, decimals) = figures.split_once('.').map_or((figures, None), |(whole, decimals)| return (whole, Some(decimals)));
    let is_written_out = figures.len() < amount.len() || whole.contains(BETWEEN_THOUSANDS);
    let are_digits = |part: &str| return !part.is_empty() && part.bytes().all(|figure| return figure.is_ascii_digit());
    let mut groups = whole.split(BETWEEN_THOUSANDS);
    let is_number = groups.next().is_some_and(are_digits)
        && groups.all(|group| return group.len() == 3 && are_digits(group))
        && decimals.is_none_or(are_digits);
    if !is_written_out || !is_number
    {
        return Cow::Borrowed(typed);
    }
    let decimals = decimals.map(|decimals| return format!(".{decimals}")).unwrap_or_default();
    return Cow::Owned(format!("{sign}{}{decimals}", whole.replace(BETWEEN_THOUSANDS, "")));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_number_is_taken_as_the_program_shows_it()
    {
        let written = [
            ("1,000,000", "1000000"),
            ("$138,115.25", "138115.25"),
            ("$ 5000", "5000"),
            ("-$1,500", "-1500"),
            (" 700 ", "700"),
            ("1 000 000", "1000000"),
            ("12\u{202f}500", "12500"),
            // More was typed after a number that was understood already.
            ("1000,000", "1000000"),
        ];
        for (typed, plain) in written
        {
            assert_eq!(plain_number(typed), plain, "{typed}");
        }
    }

    #[test]
    fn what_could_be_another_number_is_left_to_be_refused()
    {
        for typed in ["12,5", "1,00", "1,0000", "1.000.000", "1,,000", ",500", "$", "", "1,000.5.5", "0x10", "Big Smoke", "1e3", "250", "-5", "0.5"]
        {
            assert_eq!(plain_number(typed), typed, "{typed}");
        }
    }
}
