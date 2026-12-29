//! How a number of a save is written for somebody who only looks at it.

/// A number with two decimals at most. The game counts in fractions that a player
/// never sees, and what is not a number stays as it is.
pub(super) fn short(value: &str) -> String
{
    // Two decimals are cents, and a sum of money keeps them.
    let has_other = value.split_once('.').is_some_and(|(_, decimals)| return decimals.len() != 2);
    return match value.parse::<f64>()
    {
        Ok(number) if has_other && number.is_finite() =>
        {
            let rounded = format!("{number:.2}");
            rounded.trim_end_matches('0').trim_end_matches('.').to_string()
        }
        _ => value.to_string(),
    };
}

/// A number to look at and not to type: [`short`], and `1,938,525` from five digits on.
#[must_use]
pub fn figure(value: &str) -> String
{
    const GROUP: usize = 3;
    const UNGROUPED: usize = 4;
    let short = short(value);
    let (sign, rest) = short.strip_prefix('-').map_or(("", short.as_str()), |rest| return ("-", rest));
    let (whole, decimals) = rest.split_once('.').map_or((rest, None), |(whole, decimals)| return (whole, Some(decimals)));
    if whole.len() <= UNGROUPED || !whole.bytes().all(|byte| return byte.is_ascii_digit())
    {
        return short;
    }
    let mut grouped = String::new();
    for (place, digit) in whole.chars().enumerate()
    {
        if place > 0 && whole.len().saturating_sub(place).is_multiple_of(GROUP)
        {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    return format!("{sign}{grouped}{}", decimals.map_or_else(String::new, |decimals| return format!(".{decimals}")));
}

/// A figure with what it counts: `$1,938,525`, as the checklist writes money, or `466,231.38 m`.
pub(super) fn with_unit(value: &str, unit: &str) -> String
{
    let figure = figure(value);
    return match (unit, figure.strip_prefix('-'))
    {
        ("", _) => figure,
        ("$", Some(owed)) => format!("-${owed}"),
        ("$", None) => format!("${figure}"),
        _ => format!("{figure} {unit}"),
    };
}

#[cfg(test)]
mod tests
{
    use super::{figure, with_unit};

    #[test]
    fn a_figure_stands_with_what_it_counts()
    {
        let told = [("162574.75", "$"), ("-45.25", "$"), ("466231.38", "m"), ("22232", ""), ("8-Track", "")].map(|(value, unit)| return with_unit(value, unit));
        assert_eq!(told, ["$162,574.75", "-$45.25", "466,231.38 m", "22,232", "8-Track"]);
    }

    #[test]
    fn a_figure_has_no_more_decimals_than_a_player_reads_and_its_thousands_apart()
    {
        let told = ["0", "5783", "10383", "1938525.0", "223190.984375", "24785.49", "-12345.5", "120.099998", "true", "GTASAsf1"].map(figure);
        assert_eq!(told, ["0", "5783", "10,383", "1,938,525", "223,190.98", "24,785.49", "-12,345.5", "120.1", "true", "GTASAsf1"]);
    }
}
