//! Where every line of a script ends up, and its bytes. A jump is shorter when its goal
//! is near, and how near that is depends on the lengths of the jumps between, so this is
//! gone through until nothing moves any more.

use super::found;
use super::reading::{Command, Datum, Line};
use crate::place::Names;
use crate::space::Space;
use sa_mod_manager_machine_code::Width;
use sa_mod_manager_machine_code::writing::{Naming, PlainNumbers, far_leap_bytes, instruction_bytes};
use std::collections::{BTreeMap, BTreeSet};

const MOST_ROUNDS: usize = 32;
const NO_OPERATION: u8 = 0x90;
/// Nobody skips more, and it must not fill the memory of the manager.
const MOST_BYTES: usize = 1 << 24;

pub(super) struct Laid
{
    /// Every name of the script with its place.
    pub(super) names: Names,
    pub(super) writes: Vec<(u64, Vec<u8>)>,
}

/// The labels without a name, `@@`, are told apart by the line they stand in.
fn unnamed(number: usize) -> String
{
    return format!("@@{number}");
}

pub(super) fn laid_out(space: &dyn Space, lines: &[&Line], known: &Names) -> Result<Laid, String>
{
    let mut names = known.clone();
    let mut labels: BTreeMap<String, u64> = BTreeMap::new();
    for turn in 0..MOST_ROUNDS
    {
        let is_first = turn == 0;
        let (writes, now) = round(space, lines, &names, &labels, is_first)?;
        let is_settled = !is_first && now == labels;
        names.extend(now.clone());
        labels = now;
        if is_settled
        {
            return Ok(Laid { names, writes: joined(writes) });
        }
    }
    return Err("the jumps of the script do not come to rest; write `jmp long` nowhere and give labels a place each".to_string());
}

type Written = Vec<(u64, Vec<u8>)>;

fn round(space: &dyn Space, lines: &[&Line], names: &Names, labels: &BTreeMap<String, u64>, is_first: bool) -> Result<(Written, BTreeMap<String, u64>), String>
{
    let mut writes: Written = Vec::new();
    let mut now = BTreeMap::new();
    let mut at: Option<u64> = None;
    // A label further down has no place in the first round, and stands for the line that names it.
    let own: BTreeSet<&str> = lines.iter().filter_map(|line| return if let Command::Label(name) = &line.command { Some(name.as_str()) } else { None }).collect();
    let is_waiting = |name: &str| return is_first && (own.contains(name) || name.starts_with('@'));
    for line in lines
    {
        let refused = |why: String| return format!("line {}: {why}", line.number);
        match &line.command
        {
            // One that was reserved or found begins there; any other is where the script is.
            Command::Label(name) if !name.starts_with("@@") && names.contains_key(name) && !labels.contains_key(name) => at = names.get(name).copied(),
            Command::Label(name) => {
                let place = at.ok_or_else(|| return refused(format!("`{name}` stands before the script says where to write")))?;
                let name = if name.starts_with("@@") { unnamed(line.number) } else { name.clone() };
                if now.insert(name.clone(), place).is_some()
                {
                    return Err(refused(format!("`{name}` is there twice")));
                }
            }
            Command::Place(place) => at = Some(found(space, place, names).map_err(refused)?),
            command => {
                let place = at.ok_or_else(|| return refused("the script does not say where to write this".to_string()))?;
                let place_of = |name: &str| return place_of(name, line.number, names, labels, space).or_else(|| return is_waiting(name).then_some(place));
                let bytes = bytes_of(space, command, place, &place_of, names).map_err(refused)?;
                at = Some(place.saturating_add(u64::try_from(bytes.len()).unwrap_or(0)));
                writes.push((place, bytes));
            }
        }
    }
    return Ok((writes, now));
}

/// The place of a name: `@f` is the next label without a name, `@b` the last one.
fn place_of(name: &str, line: usize, names: &Names, labels: &BTreeMap<String, u64>, space: &dyn Space) -> Option<u64>
{
    let unnamed_labels = || return labels.iter().filter_map(|(label, at)| return Some((label.strip_prefix("@@")?.parse::<usize>().ok()?, *at)));
    // dispatch-table: allow: the two words of the language
    return match name.to_ascii_lowercase().as_str()
    {
        "@f" => unnamed_labels().filter(|(number, _)| return *number > line).min().map(|(_, at)| return at),
        "@b" => unnamed_labels().filter(|(number, _)| return *number <= line).max().map(|(_, at)| return at),
        _ => labels.get(name).or_else(|| return names.get(name)).copied().or_else(|| return space.module(name).map(|module| return module.base)),
    };
}

fn bytes_of(space: &dyn Space, command: &Command, at: u64, place_of: &dyn Fn(&str) -> Option<u64>, names: &Names) -> Result<Vec<u8>, String>
{
    let naming = Naming { place_of, numbers: PlainNumbers::Hex };
    return match command
    {
        Command::Data(data) => data.iter().map(|datum| return datum_bytes(datum, &naming)).collect::<Result<Vec<_>, _>>().map(|parts| return parts.concat()),
        Command::Skip { count } if *count <= MOST_BYTES => Ok(vec![NO_OPERATION; *count]),
        Command::Copy { place, size } if *size <= MOST_BYTES => {
            space.bytes(found(space, place, names)?, *size).ok_or_else(|| return format!("nothing can be read at `{place}`"))
        }
        Command::Instruction(text) => written(text, at, space.width(), &naming),
        _ => Err("that is more than a script may write".to_string()),
    };
}

fn written(text: &str, at: u64, width: Width, naming: &Naming) -> Result<Vec<u8>, String>
{
    // `jmp far x` and `jmp short x` say how long the jump is, which follows from the goal here.
    let mut words = text.split_whitespace();
    let is_jump = words.next().is_some_and(|word| return word.to_ascii_lowercase().starts_with('j'));
    let length = words.next().filter(|word| return is_jump && ["far", "short", "long", "near"].iter().any(|length| return word.eq_ignore_ascii_case(length)));
    let text = length.map_or_else(|| return text.to_string(), |length| return text.replacen(length, "", 1));
    let usual = instruction_bytes(&text, at, width, naming);
    return usual.or_else(|why| return far_leap_bytes(&text, width, naming).ok_or(why));
}

fn datum_bytes(datum: &Datum, naming: &Naming) -> Result<Vec<u8>, String>
{
    let (word, width) = match datum
    {
        Datum::Bytes(bytes) => return Ok(bytes.clone()),
        Datum::Word(word, width) => (word, *width),
    };
    let refused = || return format!("`{word}` does not fit into {width} bytes, or is no number");
    if let Some(real) = word.strip_prefix("(float)").or_else(|| return word.strip_prefix("(double)"))
    {
        let is_double = word.starts_with("(double)");
        let bytes = if is_double { real.parse::<f64>().map(|real| return real.to_le_bytes().to_vec()) } else { real.parse::<f32>().map(|real| return real.to_le_bytes().to_vec()) };
        let mut bytes = bytes.map_err(|_| return refused())?;
        if bytes.len() > width
        {
            return Err(refused());
        }
        bytes.resize(width, 0);
        return Ok(bytes);
    }
    let (is_minus, digits) = word.strip_prefix('-').map_or((false, word.as_str()), |digits| return (true, digits));
    let decimal = digits.strip_prefix('#').map(str::to_string).or_else(|| return digits.strip_prefix("(int)").map(str::to_string));
    let hex = digits.trim_start_matches("0x").trim_start_matches('$');
    let number = match decimal
    {
        Some(decimal) => decimal.parse::<u64>().ok(),
        None => (naming.place_of)(digits).filter(|_| return u64::from_str_radix(hex, 16).is_err()).or_else(|| return u64::from_str_radix(hex, 16).ok()),
    };
    let number = number.ok_or_else(refused)?;
    let raw = if is_minus { number.wrapping_neg() } else { number };
    let (own, rest) = raw.to_le_bytes().split_at_checked(width).map(|(own, rest)| return (own.to_vec(), rest.to_vec())).ok_or_else(refused)?;
    let is_fitting = is_minus || rest.iter().all(|byte| return *byte == 0);
    return if is_fitting { Ok(own) } else { Err(refused()) };
}

/// Lines that follow each other as one write.
fn joined(writes: Written) -> Written
{
    let mut joined: Written = Vec::new();
    for (at, bytes) in writes
    {
        let follows = |(last, own): &&mut (u64, Vec<u8>)| return last.checked_add(u64::try_from(own.len()).unwrap_or(u64::MAX)) == Some(at);
        match joined.last_mut().filter(follows)
        {
            Some((_, last)) => last.extend(bytes),
            None => joined.push((at, bytes)),
        }
    }
    return joined;
}
