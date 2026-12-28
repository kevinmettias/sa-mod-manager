//! What Windows reads from a program file besides its code: the icon that a folder, a
//! shortcut and the taskbar show, and the name that the Task Manager lists. The linker
//! takes them as a file of resources, `.res`, whose parts are written here one after another.

use super::pixels;

/// The sides that Windows asks an icon for, at the usual scales of a screen.
const SIDES: [u16; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

const PROGRAM: &str = "SA Mod Manager";

/// The kinds of resources, by the numbers that Windows has for them.
const ICON: u16 = 3;
const GROUP_OF_ICONS: u16 = 14;
const VERSION: u16 = 16;

/// American English, and text in UTF-16.
const LANGUAGE: u16 = 0x0409;
const TEXT_IN: u16 = 0x04B0;

/// The resources of the program with this version, as `1.2.3`, for its linker.
#[must_use]
pub fn program_resources(version: &str) -> Vec<u8>
{
    // An empty one says that the rest is in the format of 32 bits.
    let mut file = resource(0, 0, &[]);
    // Those of one icon begin with their number, their kind and how many there are.
    let mut group = words(&[0, 1, short(SIDES.len())]);
    for (id, side) in (1u16..).zip(SIDES)
    {
        let image = icon_image(side);
        // 256 does not fit into a byte, and is written as none.
        let side = u8::try_from(side).unwrap_or(0);
        group.extend([side, side, 0, 0]);
        group.extend(words(&[1, 32]));
        group.extend(long(image.len()).to_le_bytes());
        group.extend(id.to_le_bytes());
        file.extend(resource(ICON, id, &image));
    }
    file.extend(resource(GROUP_OF_ICONS, 1, &group));
    file.extend(resource(VERSION, 1, &version_block(version)));
    return file;
}

fn short(length: usize) -> u16
{
    return u16::try_from(length).unwrap_or(u16::MAX);
}

fn long(length: usize) -> u32
{
    return u32::try_from(length).unwrap_or(u32::MAX);
}

fn words(words: &[u16]) -> Vec<u8>
{
    return words.iter().flat_map(|word| return word.to_le_bytes()).collect();
}

/// Everything begins at a multiple of four bytes.
fn fill_up(bytes: &mut Vec<u8>)
{
    bytes.resize(bytes.len().next_multiple_of(4), 0);
}

/// One resource with its head: how long both are, its kind and its number.
fn resource(kind: u16, id: u16, content: &[u8]) -> Vec<u8>
{
    const HEAD: u32 = 32;
    const IS_A_NUMBER: u16 = 0xFFFF;
    let mut bytes: Vec<u8> = long(content.len()).to_le_bytes().into();
    bytes.extend(HEAD.to_le_bytes());
    bytes.extend(words(&[IS_A_NUMBER, kind, IS_A_NUMBER, id]));
    bytes.extend(0u32.to_le_bytes());
    // It can be moved in memory, which nothing asks for any more.
    bytes.extend(words(if kind == 0 { &[0, 0] } else { &[0x0030, LANGUAGE] }));
    bytes.extend([0; 8]);
    bytes.extend(content);
    fill_up(&mut bytes);
    return bytes;
}

/// One size of the icon, as a bitmap: its rows go from the lowest up, each pixel is blue,
/// green, red and how opaque it is, and a mask from the days before that follows.
fn icon_image(side: u16) -> Vec<u8>
{
    const HEAD: u32 = 40;
    let mut bytes: Vec<u8> = HEAD.to_le_bytes().into();
    bytes.extend(u32::from(side).to_le_bytes());
    // The mask counts as well.
    bytes.extend(u32::from(side).saturating_mul(2).to_le_bytes());
    bytes.extend(words(&[1, 32]));
    bytes.extend([0; 24]);
    let picture = pixels(side);
    for row in picture.chunks_exact(usize::from(side).saturating_mul(4)).rev()
    {
        bytes.extend(row.as_chunks::<4>().0.iter().flat_map(|[red, green, blue, opaque]| return [*blue, *green, *red, *opaque]));
    }
    // One bit for a pixel, and nothing is cut out.
    let row_of_mask = usize::from(side).div_ceil(32).saturating_mul(4);
    bytes.resize(bytes.len().saturating_add(row_of_mask.saturating_mul(usize::from(side))), 0);
    return bytes;
}

/// The part of a block that is not other blocks.
enum Value
{
    Nothing,
    Bytes(Vec<u8>),
    Text(String),
}

/// A block of the version: its length, its name, its value and the blocks within it.
fn block(name: &str, value: &Value, within: &[Vec<u8>]) -> Vec<u8>
{
    let text_of = |text: &str| return text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // The length of a text is counted in letters, that of anything else in bytes.
    let (length, is_text, value) = match value
    {
        Value::Nothing => (0, 1, Vec::new()),
        Value::Bytes(bytes) => (short(bytes.len()), 0, bytes.clone()),
        Value::Text(text) => (short(text_of(text).len()), 1, words(&text_of(text))),
    };
    let mut bytes = words(&[length, is_text]);
    bytes.extend(words(&text_of(name)));
    // The whole length stands before all this, and takes two bytes.
    let mut whole = vec![0, 0];
    whole.append(&mut bytes);
    fill_up(&mut whole);
    whole.extend(value);
    for block in within
    {
        fill_up(&mut whole);
        whole.extend(block);
    }
    let length = short(whole.len()).to_le_bytes();
    whole.splice(0..2, length);
    return whole;
}

fn version_block(version: &str) -> Vec<u8>
{
    let mut numbers = version.split('.').map(|number| return number.parse::<u16>().unwrap_or(0)).chain([0, 0, 0]);
    let mut next = || return numbers.next().unwrap_or(0);
    let [major, minor, patch] = [next(), next(), next()];
    // The two numbers of each half are the wrong way round.
    let number = words(&[minor, major, 0, patch]);
    let mut fixed = words(&[0x04BD, 0xFEEF, 0, 1]);
    fixed.extend(number.iter().chain(&number));
    // No flags; a program for Windows; no date.
    for part in [0x3Fu32, 0, 0x0004_0004, 1, 0, 0, 0]
    {
        fixed.extend(part.to_le_bytes());
    }
    let texts = [("FileDescription", PROGRAM), ("ProductName", PROGRAM), ("FileVersion", version), ("ProductVersion", version)];
    let texts: Vec<Vec<u8>> = texts.iter().map(|(name, text)| return block(name, &Value::Text((*text).to_string()), &[])).collect();
    let table = block(&format!("{LANGUAGE:04X}{TEXT_IN:04X}"), &Value::Nothing, &texts);
    let texts = block("StringFileInfo", &Value::Nothing, &[table]);
    let languages = block("VarFileInfo", &Value::Nothing, &[block("Translation", &Value::Bytes(words(&[LANGUAGE, TEXT_IN])), &[])]);
    return block("VS_VERSION_INFO", &Value::Bytes(fixed), &[texts, languages]);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// The kind, the number and the length of each resource in such a file.
    fn listed(mut file: &[u8]) -> Vec<(u16, u16, usize)>
    {
        let mut listed = Vec::new();
        while let Some((head, rest)) = file.split_first_chunk::<32>()
        {
            let number = |at: usize| return head.iter().skip(at).take(2).rev().fold(0u16, |sum, byte| return (sum << 8) | u16::from(*byte));
            assert_eq!(number(4), 32, "each head has this length");
            let length = usize::from(number(0)) | (usize::from(number(2)) << 16);
            listed.push((number(10), number(14), length));
            file = rest.split_at(length.next_multiple_of(4)).1;
        }
        assert!(file.is_empty());
        return listed;
    }

    #[test]
    fn the_file_has_an_icon_of_every_size_their_group_and_the_version()
    {
        let listed = listed(&program_resources("0.1.0"));
        let kinds: Vec<(u16, u16)> = listed.iter().map(|(kind, id, _)| return (*kind, *id)).collect();
        let icons = (1u16..=9).map(|id| return (ICON, id));
        assert_eq!(kinds, [(0, 0)].into_iter().chain(icons).chain([(GROUP_OF_ICONS, 1), (VERSION, 1)]).collect::<Vec<_>>());
        // The head, the pixels, and a mask of whole words.
        assert_eq!(listed.get(1).map(|(_, _, length)| return *length), Some(40 + 16 * 16 * 4 + 16 * 4));
        assert_eq!(listed.get(10).map(|(_, _, length)| return *length), Some(6 + 9 * 14));
    }

    #[test]
    fn a_block_of_the_version_says_how_long_it_is_with_all_that_is_in_it()
    {
        let inner = block("A", &Value::Text("bc".to_string()), &[]);
        assert_eq!(inner, [18, 0, 3, 0, 1, 0, b'A', 0, 0, 0, 0, 0, b'b', 0, b'c', 0, 0, 0]);
        let outer = block("D", &Value::Nothing, &[inner.clone(), inner]);
        assert_eq!(outer.first(), Some(&50), "a head of 12, then 18, 2 to fill up, and 18");
        assert_eq!(outer.len(), 50);
    }
}
