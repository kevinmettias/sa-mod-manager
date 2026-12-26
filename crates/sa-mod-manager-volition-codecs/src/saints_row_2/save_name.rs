//! What the file name of a Saints Row 2 save says.

/// The digits at the end of the name: month, day, year, hour, minute, second.
const DATE_DIGITS: usize = 12;

const MONTH_DAY_DIGITS: usize = 4;
const YEAR_DIGITS: usize = 2;

/// Whether `name` is a save: `_<numbers>.bbsave`.
pub fn is_save_name(name: &str) -> bool
{
    return stem(name).is_some();
}

/// When the save was written, as the day (`yymmdd`) and the time (`hhmmss`).
/// The game puts both at the end of the name.
pub fn written_at(name: &str) -> Option<(u64, u64)>
{
    let stem = stem(name)?;
    let digits = stem.get(stem.len().checked_sub(DATE_DIGITS)?..)?;
    // Month and day, then the year, then the time.
    let (month_day, rest) = digits.split_at_checked(MONTH_DAY_DIGITS)?;
    let (year, time) = rest.split_at_checked(YEAR_DIGITS)?;
    return Some((format!("{year}{month_day}").parse().ok()?, time.parse().ok()?));
}

fn stem(name: &str) -> Option<&str>
{
    let (stem, extension) = name.rsplit_once('.')?;
    let digits = stem.strip_prefix('_')?;
    let is_save = extension.eq_ignore_ascii_case("bbsave")
        && digits.len() >= DATE_DIGITS
        && digits.bytes().all(|byte| return byte.is_ascii_digit());
    return is_save.then_some(digits);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_name_says_when_the_save_was_written()
    {
        // Made-up names in the game's form. The date counts, not the numbers
        // before it, which start with the mission and the percentage.
        let earlier = "_1080000010000000000001123125235959.bbsave";
        let later = "_1080000020000000000002010126000001.bbsave";
        assert_eq!(written_at(earlier), Some((251_231, 235_959)));
        assert_eq!(written_at(later), Some((260_101, 1)));
        assert!(written_at(later) > written_at(earlier));
    }

    #[test]
    fn other_files_are_no_saves()
    {
        for name in ["profile.dat", "_12.bbsave", "_abcdefghijklmnop.bbsave", "notes 010126000001.bbsave"]
        {
            assert!(!is_save_name(name), "{name}");
            assert_eq!(written_at(name), None, "{name}");
        }
    }
}
