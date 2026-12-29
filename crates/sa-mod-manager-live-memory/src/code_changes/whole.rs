//! What a few different bytes are a part of. One byte that is not the same may stand in the middle of an
//! instruction or of a text, and only the whole of it can be read.

use sa_mod_manager_machine_code::Width;
use sa_mod_manager_machine_code::reading::{Instruction, LONGEST, instructions};

/// A row of instructions that begins anywhere falls into step after a few of them, so it is begun this far back.
const RUN_UP: usize = 32;
/// From so many places it is begun, and most of them have to agree.
const TRIES: usize = 16;
/// A text has at least so many letters, before or after.
const LETTERS: usize = 4;

/// A text of the program that says something else now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texts
{
    pub before: String,
    pub now: String,
}

/// The bytes that can be read, up to the first that cannot.
fn readable(now: &[Option<u8>], from: usize, to: usize) -> Vec<u8>
{
    return now.get(from..to.min(now.len())).unwrap_or_default().iter().map_while(|byte| return *byte).collect();
}

/// Where the instruction begins that has the byte `into` of `code` in it. Nothing when the ways to read
/// the bytes before it do not agree, as in a table that stands between the code.
fn begin_of(code: &[u8], into: usize, width: Width) -> Option<usize>
{
    let end = into.saturating_add(LONGEST).min(code.len());
    let mut votes: Vec<(usize, usize)> = Vec::new();
    for back in RUN_UP..RUN_UP.saturating_add(TRIES)
    {
        let start = into.saturating_sub(back);
        let row = instructions(code.get(start..end)?, 0, width, usize::MAX);
        let holds = |one: &&Instruction| {
            let begin = start.saturating_add(usize::try_from(one.at).unwrap_or(usize::MAX));
            return begin <= into && into < begin.saturating_add(one.bytes.len()) && !one.text.starts_with("db ");
        };
        let Some(one) = row.iter().find(holds) else
        {
            continue;
        };
        let begin = start.saturating_add(usize::try_from(one.at).unwrap_or(0));
        match votes.iter_mut().find(|(at, _)| return *at == begin)
        {
            Some((_, count)) => *count = count.saturating_add(1),
            None => votes.push((begin, 1)),
        }
    }
    let (begin, count) = votes.into_iter().max_by_key(|(_, count)| return *count)?;
    return (count.saturating_mul(2) > TRIES).then_some(begin);
}

/// Where the row of instructions ends that begins at `from` and has everything up to `to` in it.
fn end_of(code: &[u8], from: usize, to: usize, width: Width) -> usize
{
    let bytes = code.get(from..to.saturating_add(LONGEST).min(code.len())).unwrap_or_default();
    let mut end = from;
    for one in instructions(bytes, 0, width, usize::MAX)
    {
        if end >= to
        {
            break;
        }
        end = end.saturating_add(one.bytes.len());
    }
    return end.max(to).min(code.len());
}

/// The stretches of changed bytes in code, made longer until each is whole instructions, of those that stood
/// there and of those that stand there now. Two that have a part of the same instruction become one.
pub(super) fn whole_instructions(stretches: Vec<(usize, usize)>, before: &[u8], now: &[Option<u8>], width: Width) -> Vec<(usize, usize)>
{
    let mut whole: Vec<(usize, usize)> = Vec::new();
    for (from, to) in stretches
    {
        let (from, to) = match begin_of(before, from, width)
        {
            Some(begin) =>
            {
                let read = readable(now, begin, to.saturating_add(LONGEST));
                let end_now = begin.saturating_add(end_of(&read, 0, to.saturating_sub(begin), width));
                (begin, end_of(before, begin, to, width).max(end_now))
            }
            None => (from, to),
        };
        match whole.last_mut()
        {
            Some(last) if from < last.1 => last.1 = last.1.max(to),
            _ => whole.push((from, to)),
        }
    }
    return whole;
}

/// The text that a change is in, from where to where it stands, when it was one before and is one now.
pub(super) fn text_around(before: &[u8], now: &[Option<u8>], from: usize) -> Option<(usize, usize, Texts)>
{
    // Letters of one byte, and those of Windows with two.
    return [1, 2].into_iter().find_map(|step| {
        let old = |at: usize| return letter(before.get(at..at.checked_add(step)?)?);
        let new = |at: usize| {
            let bytes: Option<Vec<u8>> = now.get(at..at.checked_add(step)?)?.iter().copied().collect();
            return letter(&bytes?);
        };
        let mut start = from;
        while let Some(at) = start.checked_sub(step).filter(|at| return old(*at).is_some() && new(*at).is_some())
        {
            start = at;
        }
        let row = |letter_at: &dyn Fn(usize) -> Option<char>| {
            return (start..).step_by(step).map_while(letter_at).collect::<String>();
        };
        let texts = Texts { before: row(&old), now: row(&new) };
        let end = |text: &str| return start.saturating_add(text.len().saturating_mul(step));
        // A text ends with a zero. Bytes that only look like letters go on with something else.
        let has_end = |byte: Option<u8>| return byte.is_none_or(|byte| return byte == 0);
        let is_ended = has_end(before.get(end(&texts.before)).copied()) && has_end(now.get(end(&texts.now)).copied().flatten());
        let is_long = texts.before.len().max(texts.now.len()) >= LETTERS && !texts.before.is_empty() && !texts.now.is_empty();
        return (is_ended && is_long).then(|| return (start, end(&texts.before).max(end(&texts.now)), texts));
    });
}

/// The letter that one or two bytes are.
fn letter(bytes: &[u8]) -> Option<char>
{
    let (first, rest) = bytes.split_first()?;
    let is_letter = (first.is_ascii_graphic() || *first == b' ') && rest.iter().all(|byte| return *byte == 0);
    return is_letter.then(|| return char::from(*first));
}
