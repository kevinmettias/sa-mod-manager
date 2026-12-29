//! The lists of models (`.ide`): the number of each, its name and its textures.

/// Sections with things that stand in the world, and in how many parts their lines come.
const THINGS: &str = "objs";
const TIMED: &str = "tobj";
const MOVING: &str = "anim";

/// Light that is added to what is behind it, as around a lamp. It is no thing.
const IS_GLOW: u32 = 0x08;

/// The hour of the day the world is seen at.
const NOON: u32 = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Listed
{
    pub(super) name: String,
    pub(super) textures: String,
    /// Some things are only there at night, as lit windows are.
    pub(super) is_seen_by_day: bool,
}

/// Every model of one list by its number.
pub(super) fn listed_models(bytes: &[u8]) -> Vec<(u32, Listed)>
{
    let text = String::from_utf8_lossy(bytes);
    let mut section = "";
    let mut listed = Vec::new();
    for line in text.lines().map(str::trim)
    {
        if line.is_empty() || line.starts_with('#')
        {
            continue;
        }
        if !line.contains(',')
        {
            section = line;
            continue;
        }
        if [THINGS, TIMED, MOVING].iter().any(|kind| return section.eq_ignore_ascii_case(kind))
        {
            listed.extend(listed_model(section, line));
        }
    }
    return listed;
}

fn listed_model(section: &str, line: &str) -> Option<(u32, Listed)>
{
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    let (number, name, textures) = (parts.first()?.parse().ok()?, parts.get(1)?, parts.get(2)?);
    let from_the_end = |place: usize| return parts.get(parts.len().checked_sub(place)?)?.parse::<u32>().ok();
    let is_timed = section.eq_ignore_ascii_case(TIMED);
    // The hours stand last, and what is said of the model before them.
    let flags = from_the_end(if is_timed { 3 } else { 1 }).unwrap_or(0);
    let is_there = !is_timed || is_noon_between(from_the_end(2)?, from_the_end(1)?);
    let is_seen_by_day = flags & IS_GLOW == 0 && is_there;
    return Some((number, Listed { name: name.to_ascii_lowercase(), textures: textures.to_ascii_lowercase(), is_seen_by_day }));
}

/// Whether it is there at noon, when it comes at one hour and goes at another. One that
/// comes at eight in the evening goes the next morning.
fn is_noon_between(comes: u32, goes: u32) -> bool
{
    return if comes <= goes { comes <= NOON && NOON < goes } else { NOON >= comes || NOON < goes };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn models_are_read_with_what_is_said_of_them()
    {
        let list = b"# a list\r\nobjs\r\n5391, laeRoad01, laeroads2s, 150, 1\r\n5400, lampglow, lamps, 150, 8\r\nend\r\n\
            tobj\r\n5661, LTSlaehospital1, nightlts_lae, 300, 140, 20, 6\r\n5662, shutters, shops, 300, 128, 6, 20\r\nend\r\n\
            2dfx\r\n5391, 0, 0, 0\r\nend\r\nanim\r\n5700, windmill, farm, spin, 150, 0\r\nend\r\n";
        let models = listed_models(list);
        let seen: Vec<(u32, &str, bool)> = models.iter().map(|(number, listed)| return (*number, listed.name.as_str(), listed.is_seen_by_day)).collect();
        assert_eq!(seen, [
            (5391, "laeroad01", true),
            (5400, "lampglow", false),
            (5661, "ltslaehospital1", false),
            (5662, "shutters", true),
            (5700, "windmill", true),
        ]);
        assert_eq!(models.first().map(|(_, listed)| return listed.textures.as_str()), Some("laeroads2s"));
    }
}
