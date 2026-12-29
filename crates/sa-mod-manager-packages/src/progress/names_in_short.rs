//! The names of many items in a line: what they have in common is said once.

/// What stands for one item or for several.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortName
{
    pub text: String,
    /// `Oyster Bay` of `Oyster Bay (oyster 4, 9)`, for a line that says what they are.
    pub place: String,
    /// How many items it stands for.
    pub count: usize,
}

/// Several items whose names begin alike, by the first of them.
struct Alike<'n>
{
    /// What they begin with, or the whole name of an item that is like no other.
    beginning: &'n str,
    /// What stands in brackets at the end, before its number.
    kind: Option<&'n str>,
    numbers: Vec<u64>,
    count: usize,
}

/// The names, those that begin alike and end in a number as one: `Taxi, level 6–10`, and
/// `Oyster Bay (oyster 4, 9)` where the number stands in brackets.
pub fn names_in_short<'n>(names: impl IntoIterator<Item = &'n str>) -> Vec<ShortName>
{
    let mut found: Vec<Alike<'n>> = Vec::new();
    for name in names
    {
        let bracket = name.strip_suffix(')').and_then(|name| return name.rsplit_once(" ("));
        let (kind, number) = with_its_number(bracket.map_or(name, |(_, inside)| return inside));
        let (beginning, kind) = bracket.map_or((kind, None), |(place, _)| return (place, Some(kind)));
        let is_alike = |alike: &&mut Alike<'_>| return (alike.beginning, alike.kind) == (beginning, kind) && alike.numbers.is_empty() == number.is_none();
        let known = found.iter_mut().find(is_alike);
        match known
        {
            Some(alike) =>
            {
                alike.numbers.extend(number);
                alike.count = alike.count.saturating_add(1);
            }
            None => found.push(Alike { beginning, kind, numbers: number.into_iter().collect(), count: 1 }),
        }
    }
    return found.into_iter().map(Alike::in_short).collect();
}

/// These names one behind the other. What stands before a colon is said once for those that
/// follow each other: `Hitman: Shannon, Roje`.
#[must_use]
pub fn in_one_line(names: &[String]) -> String
{
    let mut line = String::new();
    let mut before = None;
    for name in names
    {
        let parts = name.split_once(": ");
        let giver = parts.map(|(giver, _)| return giver);
        let is_said = giver.is_some() && giver == before;
        let told = parts.filter(|_| return is_said).map_or(name.as_str(), |(_, own)| return own);
        line.push_str(if line.is_empty() { "" } else { ", " });
        line.push_str(told);
        before = giver;
    }
    return line;
}

/// `Taxi, level` and 6 for "Taxi, level 6". A name without a number behind a space is whole.
fn with_its_number(name: &str) -> (&str, Option<u64>)
{
    let number = name.rsplit_once(' ').and_then(|(beginning, end)| {
        // "007" is no number to count with.
        let is_plain = end == "0" || !end.starts_with('0');
        return Some((beginning, end.parse::<u64>().ok().filter(|_| return is_plain && end.bytes().all(|byte| return byte.is_ascii_digit()))?));
    });
    return number.map_or((name, None), |(beginning, number)| return (beginning, Some(number)));
}

impl Alike<'_>
{
    fn in_short(self) -> ShortName
    {
        let Self { beginning, kind, mut numbers, count } = self;
        numbers.sort_unstable();
        numbers.dedup();
        let runs = numbers.chunk_by(|one, next| return one.checked_add(1) == Some(*next));
        let runs: Vec<String> = runs.map(run_in_short).collect();
        let counted = |what: &str| return if runs.is_empty() { what.to_string() } else { format!("{what} {}", runs.join(", ")) };
        return match kind
        {
            Some(kind) => ShortName { text: format!("{beginning} ({})", counted(kind)), place: beginning.to_string(), count },
            None => ShortName { text: counted(beginning), place: counted(beginning), count },
        };
    }
}

/// `6`, `6, 7` or `6–10`.
fn run_in_short(run: &[u64]) -> String
{
    return match run
    {
        [first, _, .., last] => format!("{first}\u{2013}{last}"),
        few => few.iter().map(u64::to_string).collect::<Vec<_>>().join(", "),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn told(names: &[&str]) -> Vec<(String, usize)>
    {
        return names_in_short(names.iter().copied()).into_iter().map(|name| return (name.text, name.count)).collect();
    }

    #[test]
    fn numbers_that_follow_each_other_are_one_piece()
    {
        let names = ["Taxi, level 6", "Taxi, level 7", "Tow truck, level 1", "Taxi, level 8", "Tag 41", "Tag 36", "Tag 42"];
        assert_eq!(told(&names), [("Taxi, level 6\u{2013}8".to_string(), 3), ("Tow truck, level 1".to_string(), 1), ("Tag 36, 41, 42".to_string(), 3)]);
    }

    #[test]
    fn what_stands_before_a_colon_is_said_once()
    {
        let line = |names: &[&str]| return in_one_line(&names.iter().map(|name| return name.to_string()).collect::<Vec<_>>());
        assert_eq!(line(&["Barrio: James", "Park: Shannon", "Park: Roje", "Super Taxi", "Park: Ann"]), "Barrio: James, Park: Shannon, Roje, Super Taxi, Park: Ann");
        assert_eq!((line(&["One", "Two"]), line(&[])), ("One, Two".to_string(), String::new()));
    }

    #[test]
    fn a_place_is_named_once_and_any_other_name_as_it_is()
    {
        let names = ["Oyster Bay (oyster 4)", "Oyster Bay (oyster 9)", "Super Taxi", "Earn 10,000", "Agent 007"];
        let whole = |name: &str, count: usize| return (name.to_string(), count);
        assert_eq!(told(&names), [whole("Oyster Bay (oyster 4, 9)", 2), whole("Super Taxi", 1), whole("Earn 10,000", 1), whole("Agent 007", 1)]);
        assert_eq!(told(&["Hill (north)", "Hill 3", "Hill 4"]), [whole("Hill (north)", 1), whole("Hill 3, 4", 2)], "a place and a number are two things");
        let places: Vec<String> = names_in_short(names).into_iter().map(|name| return name.place).collect();
        assert_eq!(places, ["Oyster Bay", "Super Taxi", "Earn 10,000", "Agent 007"]);
    }
}
