
/// The first download link in an instruction line or its wrapped continuation.
/// A line that tells the user to install something it does not ship, and points
/// at a URL, is an external download rather than a package copy.
pub(crate) fn external_download_url(line: &str, continuation: Option<&str>) -> Option<String>
{
    let mut text = line.to_string();
    if let Some(continuation) = continuation
    {
        text.push(' ');
        text.push_str(continuation);
    }
    for word in text.split_whitespace()
    {
        let cleaned = word.trim_matches(|character: char| {
            !character.is_alphanumeric() && character != ':' && character != '/' && character != '.'
                && character != '-' && character != '_' && character != '?' && character != '='
                && character != '&'
        });
        let lower = cleaned.to_ascii_lowercase();
        if lower.starts_with("https://") || lower.starts_with("http://")
        {
            return Some(cleaned.to_string());
        }
    }
    return None;
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
}
