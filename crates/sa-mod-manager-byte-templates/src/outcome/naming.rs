//! Finding a field by what it is called.

use super::Outcome;
use crate::field::{Field, FieldValue};

impl Outcome
{
    /// The fields that a name stands for, each with its whole name: `garage.cars[3].health`, or as much of its end as is
    /// needed to tell it from others, such as `health`. An entry of an array of plain numbers is one as well. What is
    /// reached in two ways, as through a pointer, is found once.
    #[must_use]
    pub fn named(&self, name: &str) -> Vec<(String, Field)>
    {
        let name = name.trim().replace('/', ".").replace(".[", "[");
        let (array, index) = split_index(&name).map_or((None, 0), |(array, index)| return (Some(array), index));
        let mut found: Vec<(String, Field)> = Vec::new();
        let mut exact = None;
        self.walk_named(&mut |whole, field| {
            // The whole name is meant before one that only ends like it.
            if whole == name
            {
                exact.get_or_insert_with(|| return (whole.to_string(), field.clone()));
            }
            if exact.is_some()
            {
                return false;
            }
            let is_array = array.is_some_and(|array| return matches!(field.value, FieldValue::Row { .. }) && ends_with_name(whole, array));
            let new = match (ends_with_name(whole, &name), is_array)
            {
                (true, _) => Some((whole.to_string(), field.clone())),
                (false, true) => field.entry(index).map(|entry| return (format!("{whole}[{index}]"), entry)),
                (false, false) => None,
            };
            let is_known = |new: &Field| return found.iter().any(|(_, known)| return (known.at, known.length, &known.value) == (new.at, new.length, &new.value));
            let new = new.filter(|(_, new)| return !is_known(new));
            found.extend(new);
            return true;
        });
        return exact.map_or(found, |exact| return vec![exact]);
    }

    /// Go through all the fields, each with its whole name and before those that are in it. `visit` says whether it
    /// wants to see those.
    pub(super) fn walk_named<'f>(&'f self, visit: &mut dyn FnMut(&str, &'f Field) -> bool)
    {
        let mut whole = String::new();
        // The fields beside each other that are still to be seen, with the length of the name of what they are in.
        let mut open = vec![(self.fields.iter(), 0)];
        while let Some((fields, length)) = open.last_mut()
        {
            whole.truncate(*length);
            let Some(field) = fields.next() else
            {
                open.pop();
                continue;
            };
            if !whole.is_empty() && !field.name.starts_with('[')
            {
                whole.push('.');
            }
            whole.push_str(&field.name);
            if visit(&whole, field)
            {
                open.push((field.children.iter(), whole.len()));
            }
        }
    }
}

/// `scores[3]` as `scores` and 3.
fn split_index(name: &str) -> Option<(&str, u64)>
{
    let (array, index) = name.strip_suffix(']')?.rsplit_once('[')?;
    return index.parse().ok().filter(|_| return !array.is_empty()).map(|index| return (array, index));
}

fn ends_with_name(whole: &str, name: &str) -> bool
{
    let before = whole.strip_suffix(name).filter(|_| return !name.is_empty());
    return before.is_some_and(|before| return before.is_empty() || before.ends_with('.') || name.starts_with('['));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use crate::trials::found_pattern;

    const TEXT: &str = "
        enum Gang : u8 { Grove = 1, Ballas = 5 };
        bitfield Bits { low : 3; high : 9; rest : 4; };
        struct Man { char name[6]; u16 health; Gang gang; bool alive; };
        struct All { Man men[2]; u16 scores[3]; Bits bits; be u16 turned; Man *leader : u32; u32 money; };
        All all @ 0; u32 money @ 0x30;";

    fn bytes() -> Vec<u8>
    {
        let mut bytes = Vec::new();
        for (name, health, gang) in [(b"carl\0\0", 100_u16, 1_u8), (b"smoke\0", 60, 5)]
        {
            bytes.extend(name);
            bytes.extend(health.to_le_bytes());
            bytes.extend([gang, 1]);
        }
        bytes.extend([1, 0, 2, 0, 3, 0]);
        bytes.extend(0b1010_0000_0011_0101_u16.to_le_bytes());
        bytes.extend(500_u16.to_be_bytes());
        bytes.extend(10_u32.to_le_bytes());
        bytes.extend(7_u32.to_le_bytes());
        bytes.resize(0x30, 0);
        bytes.extend(9_u32.to_le_bytes());
        return bytes;
    }

    /// Change one field, and read the whole file again.
    fn changed(name: &str, text: &str) -> Result<(String, Vec<u8>), String>
    {
        let mut bytes = bytes();
        let mut found = found_pattern(TEXT, &bytes).named(name);
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        let (whole, field) = found.pop().expect("one");
        let new = field.changed(text, &bytes)?;
        assert_eq!(u64::try_from(new.len()), Ok(field.length), "{name}");
        let at = usize::try_from(field.at).expect("small");
        bytes[at..at + new.len()].copy_from_slice(&new);
        let (_, again) = found_pattern(TEXT, &bytes).named(&whole).pop().expect("still there");
        return Ok((again.typed_value(&bytes).unwrap_or_default(), bytes));
    }

    #[test]
    fn a_field_is_found_by_the_end_of_its_name()
    {
        let outcome = found_pattern(TEXT, &bytes());
        let names = |name: &str| return outcome.named(name).into_iter().map(|(whole, _)| return whole).collect::<Vec<_>>();
        assert_eq!(names("health"), ["all.men[0].health", "all.men[1].health"], "the leader is one of them");
        assert_eq!(names("leader.*leader.health"), ["all.leader.*leader.health"]);
        assert_eq!(names("men[1].health"), ["all.men[1].health"]);
        assert_eq!(names("all/men/[1]/health"), ["all.men[1].health"]);
        assert_eq!(names("scores[2]"), ["all.scores[2]"]);
        assert_eq!(names("money"), ["money"], "the one of just that name is meant");
        assert_eq!(names("all.money"), ["all.money"]);
        assert_eq!(names("ealth"), [] as [&str; 0]);
        assert_eq!(names("scores[3]"), [] as [&str; 0]);
        assert_eq!(names(""), [] as [&str; 0]);
    }

    #[test]
    fn every_kind_of_value_is_written_as_it_is_read()
    {
        let says = |name: &str, text: &str| return changed(name, text).map(|(shown, _)| return shown);
        assert_eq!(says("men[1].health", "999"), Ok("999".to_string()));
        assert_eq!(says("men[0].name", "sweet"), Ok("sweet".to_string()));
        assert_eq!(says("men[0].gang", "ballas"), Ok("Ballas".to_string()));
        assert_eq!(says("men[0].gang", "1"), Ok("Grove".to_string()));
        assert_eq!(says("men[0].alive", "no"), Ok("false".to_string()));
        assert_eq!(says("all.scores", "7, 8,9"), Ok("7, 8, 9".to_string()));
        assert_eq!(says("scores[1]", "0x10"), Ok("16".to_string()));
        assert_eq!(says("turned", "258"), Ok("258".to_string()));
        assert_eq!(says("leader", "0"), Ok("0x0".to_string()));
    }

    #[test]
    fn bits_change_and_leave_those_beside_them()
    {
        let (shown, bytes) = changed("bits.high", "0x1FF").expect("changed");
        assert_eq!((shown.as_str(), u16::from_le_bytes([bytes[26], bytes[27]])), ("511", 0b1010_1111_1111_1101));
        assert!(changed("bits.low", "8").expect_err("refused").contains("go up to 7"));
        assert_eq!(changed("bits.low", "-1").map(|(shown, _)| return shown), Ok("7".to_string()));
        assert!(changed("bits.low", "-5").is_err());
    }

    #[test]
    fn what_does_not_fit_is_refused()
    {
        let why = |name: &str, text: &str| return changed(name, text).expect_err("refused");
        assert!(why("men[0].name", "far too long").contains("the place has 6"));
        assert!(why("men[0].health", "70000").contains("70000"));
        assert!(why("men[0].gang", "police").contains("Grove, Ballas"));
        assert!(why("all.scores", "1, 2").contains("has 3 values, and these are 2"));
        assert!(why("men[0]", "1").contains("holds other fields"));
        let outcome = found_pattern(TEXT, &bytes());
        let (_, field) = outcome.named("bits.low").pop().expect("found");
        assert!(field.changed("1", &vec![0; 64]).expect_err("refused").contains("run the template again"));
    }

    #[test]
    fn a_text_without_a_length_of_its_own_keeps_it()
    {
        let bytes = b"one\0two\0".to_vec();
        let outcome = found_pattern("import std.string; struct Two { std::string::NullString first; std::string::NullString second; }; Two two @ 0;", &bytes);
        let (_, field) = outcome.named("first").pop().unwrap_or_else(|| panic!("{outcome:?}"));
        assert_eq!(field.typed_value(&bytes).as_deref(), Some("one"));
        assert_eq!(field.changed("six", &bytes), Ok(b"six\0".to_vec()));
        assert!(field.changed("a", &bytes).expect_err("refused").contains("3 letters"), "{field:?}");
    }
}
