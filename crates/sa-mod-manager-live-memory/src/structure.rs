//! What the bytes of a structure nobody has described are likely to be, one after the other.

use crate::space::{Region, Space};
use sa_mod_manager_byte_editing::values::{Endian, NumberKind, TextKind, ValueKind};
use sa_mod_manager_machine_code::Width;

/// Texts of fewer characters are more often a number that looks like one.
const SHORTEST_TEXT: usize = 4;
const LONGEST_TEXT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Likely
{
    Value(ValueKind),
    /// The address of something, and where that is.
    Pointer(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member
{
    pub offset: u64,
    pub length: usize,
    pub likely: Likely,
    pub text: String,
}

/// The members of the `length` bytes at `at`, as far as they can be read.
#[must_use]
pub fn members(space: &dyn Space, at: u64, length: usize) -> Vec<Member>
{
    let bytes = space.bytes(at, length).unwrap_or_default();
    let regions = space.regions();
    let mut members = Vec::new();
    let mut offset = 0_usize;
    while let Some(rest) = bytes.get(offset..).filter(|rest| return !rest.is_empty())
    {
        let place = u64::try_from(offset).unwrap_or(u64::MAX);
        let member = member_at(space, &regions, rest, place);
        offset = offset.saturating_add(member.length.max(1));
        members.push(member);
    }
    return members;
}

/// A member of a structure beside the same one of another, or of the same structure at another time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compared
{
    pub member: Member,
    /// What the other one has there. Nothing where it is shorter.
    pub other: Option<String>,
    pub is_same: bool,
}

/// The members of the structure at `at` beside the ones in `other`, which is as long.
#[must_use]
pub fn compared(space: &dyn Space, at: u64, other: &[u8]) -> Vec<Compared>
{
    let own = space.bytes(at, other.len()).unwrap_or_default();
    return members(space, at, other.len()).into_iter().map(|member| {
        let from = usize::try_from(member.offset).unwrap_or(usize::MAX);
        let bytes = |all: &[u8]| return all.get(from..from.saturating_add(member.length)).map(<[u8]>::to_vec);
        let there = bytes(other);
        let shown = there.as_ref().and_then(|there| return match member.likely
        {
            Likely::Value(kind) => kind.show(there),
            Likely::Pointer(_) => {
                let mut eight = [0; 8];
                eight.iter_mut().zip(there).for_each(|(into, byte)| *into = *byte);
                Some(space.name_of(u64::from_le_bytes(eight)))
            }
        });
        return Compared { is_same: there.is_some() && there == bytes(&own), other: shown, member };
    }).collect();
}

/// What one value of `length` bytes most likely says. `regions` are those of the space, asked for once.
#[must_use]
pub fn likely_text(space: &dyn Space, regions: &[Region], at: u64, length: usize) -> Option<String>
{
    let bytes = space.bytes(at, length)?;
    // Whether an address can stand there depends on where that is.
    return Some(member_at(space, regions, &bytes, at).text);
}

fn member_at(space: &dyn Space, regions: &[Region], rest: &[u8], offset: u64) -> Member
{
    let value = |kind: ValueKind, length: usize| {
        let text = kind.show(rest.get(..length).unwrap_or(rest)).unwrap_or_default();
        return Member { offset, length, likely: Likely::Value(kind), text };
    };
    let number = |kind: NumberKind| return ValueKind::Number(kind, Endian::Little);
    let width = space.width().pointer_bytes();
    let is_aligned = offset.checked_rem(u64::try_from(width).unwrap_or(1)) == Some(0);
    let raw = if width == 8 { rest.first_chunk().map(|bytes| return u64::from_le_bytes(*bytes)) } else { rest.first_chunk().map(|bytes| return u64::from(u32::from_le_bytes(*bytes))) };
    let readable = rest.iter().take(LONGEST_TEXT).take_while(|byte| return byte.is_ascii_graphic() || **byte == b' ').count();
    if readable >= SHORTEST_TEXT && rest.get(readable).is_none_or(|byte| return *byte == 0)
    {
        // The text goes on to the next word, which is where the next member is.
        let length = readable.saturating_add(1).next_multiple_of(4).min(rest.len());
        return value(ValueKind::Text(TextKind::Utf8), length);
    }
    let leads = raw.filter(|to| return is_aligned && regions.iter().any(|region| return *to >= region.at && *to < region.end()));
    if let Some(to) = leads
    {
        return Member { offset, length: width, likely: Likely::Pointer(to), text: space.name_of(to) };
    }
    let Some(four) = rest.first_chunk::<4>() else
    {
        return value(number(NumberKind::U8), 1);
    };
    let real = f32::from_le_bytes(*four);
    let is_real = real.is_finite() && (1e-4..1e7).contains(&real.abs());
    if is_real
    {
        return value(number(NumberKind::F32), 4);
    }
    let double = rest.first_chunk().map(|bytes| return f64::from_le_bytes(*bytes));
    let is_double = space.width() == Width::Bits64 && is_aligned && double.is_some_and(|double| return (1e-4..1e9).contains(&double.abs()));
    return if is_double { value(number(NumberKind::F64), 8) } else { value(number(NumberKind::I32), 4) };
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::made_up::MadeUp;

    #[test]
    fn a_structure_is_guessed_from_what_is_in_it()
    {
        let game = MadeUp::game(Width::Bits32);
        let at = 0x100_0000;
        game.put(at, &0x40_0010_u32.to_le_bytes());
        game.put(at + 4, &2495.5_f32.to_le_bytes());
        game.put(at + 8, &350_i32.to_le_bytes());
        game.put(at + 12, b"GROVE\0\xCC\xCC");
        game.put(at + 20, &(-1_i32).to_le_bytes());
        let found = members(&game, at, 24);
        let shown: Vec<(u64, &str)> = found.iter().map(|member| return (member.offset, member.text.as_str())).collect();
        assert_eq!(shown, [(0, "game.exe+0x10"), (4, "2495.5"), (8, "350"), (12, "GROVE"), (20, "-1")]);
        assert_eq!(found[0].likely, Likely::Pointer(0x40_0010));
        assert_eq!(members(&game, 0x500_0000, 24), []);
    }

    #[test]
    fn two_structures_are_told_apart_member_by_member()
    {
        let game = MadeUp::game(Width::Bits32);
        let (own, other) = (0x100_0000, 0x100_1000);
        for (at, health, is_player) in [(own, 100.0_f32, 1_i32), (other, 55.5, 0)]
        {
            game.put(at, &0x40_0010_u32.to_le_bytes());
            game.put(at + 4, &health.to_le_bytes());
            game.put(at + 8, &350_i32.to_le_bytes());
            game.put(at + 12, &is_player.to_le_bytes());
        }
        let found = compared(&game, own, &game.bytes(other, 16).expect("there"));
        let told: Vec<_> = found.iter().map(|one| return (one.member.offset, one.member.text.as_str(), one.other.as_deref(), one.is_same)).collect();
        assert_eq!(told, [(0, "game.exe+0x10", Some("game.exe+0x10"), true), (4, "100", Some("55.5"), false), (8, "350", Some("350"), true), (12, "1", Some("0"), false)]);
        assert!(compared(&game, 0x500_0000, &[0; 16]).is_empty());
    }
}
