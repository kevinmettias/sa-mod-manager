//! What the numbers in machine code stand for: functions of other files, texts, and values that a calculation
//! uses. And the other way round: which code uses a place. For a program as a file and while it runs.

use sa_mod_manager_byte_editing::source::ByteSource;
use sa_mod_manager_machine_code::image::Image;
use sa_mod_manager_machine_code::reading::{Flow, Instruction, LONGEST, instructions, uses};
use std::collections::HashMap;

/// Hands out the bytes that stand at an address, as many as there are up to the length.
pub type ReadAt<'bytes> = dyn Fn(u64, usize) -> Vec<u8> + 'bytes;

const LONGEST_TEXT: usize = 120;
/// Fewer letters in a row are mostly chance.
const SHORTEST_TEXT: usize = 4;
/// So much code is read at once.
const STRIDE: usize = 1 << 20;
const MOST_USES: usize = 5000;

/// A place that uses another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeUse
{
    pub at: u64,
    /// The instruction, or what else has the address in it.
    pub text: String,
    pub is_code: bool,
}

/// The names that are known in one program or library.
pub struct CodeNames
{
    image: Image,
    /// Where it stands, which can be somewhere else than where it was built for.
    base: u64,
    names: HashMap<u64, String>,
}

fn as_text(letters: &[char]) -> String
{
    // As it stands there, so that it can be looked for. Only what would break the line is written otherwise.
    let shown: String = letters.iter().collect();
    return format!("\"{}\"", shown.replace('\r', "\\r").replace('\n', "\\n").replace('\t', "\\t"));
}

fn is_letter(byte: u8) -> bool
{
    return matches!(byte, b' '..=b'~' | b'\n' | b'\r' | b'\t');
}

/// The text that begins there and has a zero at its end, of one or two bytes for each letter.
fn text_at(bytes: &[u8]) -> Option<String>
{
    let narrow = bytes.iter().position(|byte| return !is_letter(*byte)).unwrap_or(bytes.len());
    let has_end = bytes.get(narrow).is_none_or(|end| return *end == 0);
    if narrow >= SHORTEST_TEXT && has_end
    {
        let letters: Vec<char> = bytes.iter().take(narrow).map(|byte| return char::from(*byte)).collect();
        return Some(as_text(&letters));
    }
    let wide: Vec<char> = bytes.chunks_exact(2).map_while(|two| return matches!(two, [low, 0] if is_letter(*low)).then(|| return two.first().copied().map_or(' ', char::from))).collect();
    let end = bytes.get(wide.len().saturating_mul(2)..).and_then(|rest| return rest.first_chunk::<2>());
    return (wide.len() >= SHORTEST_TEXT && end.is_none_or(|end| return *end == [0, 0])).then(|| return as_text(&wide));
}

/// How wide the real number is that an instruction calculates with, when it does.
fn real_width(text: &str) -> Option<usize>
{
    let word = text.split_whitespace().next()?;
    // The old unit for real numbers has words that begin with f, and the new one such that end with ss or sd.
    let is_real = word.starts_with('f') || word.ends_with("ss") || word.ends_with("sd") || word.ends_with("ss2sd") || word.ends_with("sd2ss");
    let is_whole = word.starts_with("fi") || word.starts_with("cvtsi");
    return match (is_real && !is_whole, text.contains("qword ptr"), text.contains("dword ptr"))
    {
        (true, true, _) => Some(8),
        (true, false, true) => Some(4),
        _ => None,
    };
}

/// The text at an address, when one is there.
pub(crate) fn text_there(address: u64, read: &ReadAt<'_>) -> Option<String>
{
    return text_at(&read(address, LONGEST_TEXT));
}

impl CodeNames
{
    /// Read the names out of a program. `base` says where it stands while it runs. Nothing when it is no program.
    #[must_use]
    pub fn of(file: &[u8], base: Option<u64>) -> Option<Self>
    {
        let image = Image::of(file)?;
        let base = base.unwrap_or(image.base);
        let moved = |address: u64| return address.wrapping_sub(image.base).wrapping_add(base);
        let slots = image.import_slots(file).into_iter().map(|slot| {
            let library = slot.library.rsplit_once('.').map_or(slot.library.as_str(), |(name, _)| return name).to_string();
            return (moved(slot.address), format!("{library}.{}", slot.name));
        });
        let own = image.exports(file).into_iter().map(|(address, name)| return (moved(address), name));
        let names = own.chain(slots).collect();
        return Some(Self { image, base, names });
    }

    #[must_use]
    pub fn image(&self) -> &Image
    {
        return &self.image;
    }

    fn built_for(&self, address: u64) -> u64
    {
        return address.wrapping_sub(self.base).wrapping_add(self.image.base);
    }

    /// The bytes of the program by their addresses, out of its file.
    pub fn read_file<'source>(&'source self, source: &'source dyn ByteSource) -> impl Fn(u64, usize) -> Vec<u8> + 'source
    {
        return move |address, length| return self.image.place_of(self.built_for(address)).map(|place| return source.bytes_up_to(place, length)).unwrap_or_default();
    }

    /// What a jump at `at` leads on to, when nothing else stands there. Compilers put one before each function of
    /// another file.
    fn passed_on(&self, at: u64, read: &ReadAt<'_>) -> Option<&String>
    {
        let one = instructions(&read(at, LONGEST), at, self.image.width, 1).pop().filter(|one| return one.flow == Flow::Jump)?;
        return self.names.get(&one.memory?);
    }

    /// What an instruction speaks of, in words.
    #[must_use]
    pub fn meaning(&self, one: &Instruction, read: &ReadAt<'_>) -> Option<String>
    {
        let is_own = |address: &u64| return self.image.section_at(self.built_for(*address)).is_some();
        if let Some(name) = one.memory.and_then(|memory| return self.names.get(&memory))
        {
            return Some(name.clone());
        }
        if let Some(target) = one.target
        {
            return self.names.get(&target).or_else(|| return self.passed_on(target, read)).cloned();
        }
        if let (Some(memory), Some(width)) = (one.memory.filter(is_own), real_width(&one.text))
        {
            // Only what the program cannot change is the same whenever it is read.
            let is_fixed = self.image.section_at(self.built_for(memory)).is_some_and(|section| return !section.is_writable);
            let bytes = read(memory, width);
            let value = match width
            {
                4 => bytes.first_chunk().map(|bytes| return f32::from_le_bytes(*bytes).to_string()),
                _ => bytes.first_chunk().map(|bytes| return f64::from_le_bytes(*bytes).to_string()),
            };
            return value.filter(|_| return is_fixed);
        }
        let number = one.number.or(one.memory.filter(|_| return one.text.starts_with("lea "))).filter(is_own)?;
        return self.names.get(&number).cloned().or_else(|| return text_there(number, read));
    }

    /// The code that goes to one of these places, reads or writes it, or has its address, and the tables that have it.
    #[must_use]
    pub fn uses(&self, places: &[u64], read: &ReadAt<'_>) -> Vec<CodeUse>
    {
        let width = self.image.width;
        let mut found = Vec::new();
        for section in &self.image.sections
        {
            let start = section.address.wrapping_sub(self.image.base).wrapping_add(self.base);
            let length = usize::try_from(section.held.min(section.size)).unwrap_or(0);
            for into in (0..length).step_by(STRIDE)
            {
                let at = start.saturating_add(u64::try_from(into).unwrap_or(0));
                let bytes = read(at, STRIDE.saturating_add(LONGEST).min(length.saturating_sub(into)));
                let own = at..at.saturating_add(u64::try_from(STRIDE).unwrap_or(0));
                if section.is_code
                {
                    for used in uses(&bytes, at, width, &|named| return places.contains(&named)).iter().filter(|used| return own.contains(&used.at))
                    {
                        let from = usize::try_from(used.at.saturating_sub(at)).unwrap_or(usize::MAX);
                        let text = instructions(bytes.get(from..).unwrap_or_default(), used.at, width, 1).pop().map(|one| return one.text);
                        found.push(CodeUse { at: used.at, text: text.unwrap_or_default(), is_code: true });
                    }
                    continue;
                }
                let step = width.pointer_bytes();
                for (index, held) in bytes.chunks_exact(step).enumerate()
                {
                    let mut eight = [0; 8];
                    eight.iter_mut().zip(held).for_each(|(into, byte)| *into = *byte);
                    let place = at.saturating_add(u64::try_from(index.saturating_mul(step)).unwrap_or(0));
                    if places.contains(&u64::from_le_bytes(eight)) && own.contains(&place)
                    {
                        found.push(CodeUse { at: place, text: format!("its address, in {}", section.name), is_code: false });
                    }
                }
            }
            if found.len() >= MOST_USES
            {
                found.truncate(MOST_USES);
                break;
            }
        }
        return found;
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    /// This test is a program itself, with texts, functions of Windows and code that uses both.
    #[cfg(windows)]
    #[test]
    fn a_real_program_says_what_its_code_speaks_of()
    {
        let file = crate::prelude::fs::read(std::env::current_exe().expect("this program")).expect("it can be read");
        let names = CodeNames::of(&file, None).expect("a program");
        let read = names.read_file(&file);
        let code = names.image().sections.iter().find(|section| return section.is_code).expect("code");
        let start = usize::try_from(code.place).expect("small");
        let rows = instructions(&file[start..start + 2_000_000.min(usize::try_from(code.held).expect("small"))], code.address, names.image().width, 400_000);
        let meanings: Vec<String> = rows.iter().filter_map(|one| return names.meaning(one, &read)).collect();
        // Which functions the first part of the code calls changes with every build. Those of Windows come below.
        assert!(meanings.iter().any(|meaning| return names.names.values().any(|name| return name == meaning)), "functions of other files: {:?}", meanings.iter().take(20).collect::<Vec<_>>());
        assert!(meanings.iter().any(|meaning| return meaning.starts_with('"')), "texts");
        // And from the places where the addresses of these functions stand, the code is found that uses them.
        let mut slots: Vec<u64> = names.names.iter().filter(|(_, name)| return name.to_lowercase().starts_with("kernel32.")).map(|(at, _)| return *at).collect();
        slots.sort_unstable();
        slots.truncate(12);
        let found = names.uses(&slots, &read);
        let told = found.iter().filter(|used| return used.is_code).filter_map(|used| {
            let one = instructions(&read(used.at, LONGEST), used.at, names.image().width, 1).pop()?;
            return Some((one.text == used.text, names.meaning(&one, &read)?));
        });
        let told: Vec<(bool, String)> = told.collect();
        assert!(!told.is_empty() && told.iter().all(|(is_same, name)| return *is_same && name.to_lowercase().starts_with("kernel32.")), "{told:?}");
    }

    #[test]
    fn a_text_is_one_only_with_enough_letters_and_an_end()
    {
        assert_eq!(text_at(b"models\\gta3.img\0rest"), Some("\"models\\gta3.img\"".to_string()));
        assert_eq!(text_at(b"H\0e\0l\0p\0\0\0"), Some("\"Help\"".to_string()));
        assert_eq!(text_at(b"line\n\0"), Some("\"line\\n\"".to_string()));
        for none in [&b"abc\0"[..], b"text\x01", b"\0\0\0\0", b""]
        {
            assert_eq!(text_at(none), None, "{none:?}");
        }
    }

    #[test]
    fn only_a_calculation_with_real_numbers_has_one()
    {
        for (text, width) in [
            ("fmul dword ptr [0x858624]", Some(4)), ("fld qword ptr [0x858628]", Some(8)), ("mulss xmm0,dword ptr [0x140001000]", Some(4)), ("addsd xmm1,qword ptr [0x140001000]", Some(8)),
            ("fild dword ptr [0x858624]", None), ("mov eax,dword ptr [0x858624]", None), ("cvtsi2ss xmm0,dword ptr [0x1000]", None),
        ]
        {
            assert_eq!(real_width(text), width, "{text}");
        }
    }

    #[test]
    fn a_file_that_is_no_program_has_no_names()
    {
        assert!(CodeNames::of(b"a text", None).is_none());
        assert_eq!(sa_mod_manager_machine_code::Width::of_pointer(4), Some(sa_mod_manager_machine_code::Width::Bits32));
    }
}
