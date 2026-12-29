//! Lengths, times of a way and surfaces as people say them.

/// `4 m`, `340 m` or `1.6 km`. Nothing where nobody says what the number counts: it
/// can order a list, and tells the reader nothing.
pub fn distance_in_words(length: f64, is_in_metres: bool) -> Option<String>
{
    return is_in_metres.then(|| {
        return match length
        {
            // Rounded to tens, two places next to each other would be in one.
            _ if length < 9.5 => format!("{length:.0} m"),
            _ if length < 995.0 => format!("{:.0} m", (length / 10.0).round() * 10.0),
            _ => format!("{:.1} km", length / 1000.0),
        };
    });
}

/// `45 s`, `12 min` or `1 h 5 min`.
pub fn travel_time_in_words(seconds: f64) -> String
{
    if seconds < 59.5
    {
        return format!("{seconds:.0} s");
    }
    let minutes = (seconds / 60.0).round();
    let hours = (minutes / 60.0).floor();
    let rest = minutes - hours * 60.0;
    return if hours < 1.0 { format!("{minutes:.0} min") } else { format!("{hours:.0} h {rest:.0} min") };
}

/// `59 km\u{b2}`, `4.1 km\u{b2}`, `0.35 km\u{b2}` or `4,200 m\u{b2}`.
pub fn surface_in_words(square_kilometres: f64) -> String
{
    return match square_kilometres
    {
        large if large >= 99.95 => format!("{large:.0} km\u{b2}"),
        some if some >= 0.995 => format!("{some:.1} km\u{b2}"),
        little if little >= 0.01 => format!("{little:.2} km\u{b2}"),
        // A tenth of a hectare is as exact as a map says it.
        tiny => format!("{:.0} m\u{b2}", (tiny * 10_000.0).round() * 100.0),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn lengths_have_the_unit_that_suits_them()
    {
        let words = [4.0, 432.0, 996.0, 1234.0].map(|length| return distance_in_words(length, true).unwrap_or_default());
        assert_eq!(words, ["4 m", "430 m", "1.0 km", "1.2 km"]);
        assert_eq!(distance_in_words(1234.0, false), None);
    }

    #[test]
    fn surfaces_have_as_many_figures_as_help()
    {
        let words = [123.4, 30.26, 0.9961, 0.347, 0.0042].map(surface_in_words);
        assert_eq!(words, ["123 km\u{b2}", "30.3 km\u{b2}", "1.0 km\u{b2}", "0.35 km\u{b2}", "4200 m\u{b2}"]);
    }

    #[test]
    fn times_are_told_as_people_say_them()
    {
        let words = [12.0, 59.6, 754.0, 3900.0].map(travel_time_in_words);
        assert_eq!(words, ["12 s", "1 min", "13 min", "1 h 5 min"]);
    }
}
