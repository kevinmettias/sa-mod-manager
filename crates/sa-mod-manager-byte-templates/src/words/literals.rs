//! Numbers and texts as they are written in a template.

use super::Word;
use crate::dialect::Dialect;
use std::sync::Arc;

/// The number that `text` begins with, and how long it is.
pub(super) fn number(text: &str, dialect: Dialect) -> (Word, usize)
{
    let length = number_length(text);
    let written = text.get(..length).unwrap_or_default();
    let cleaned: String = written.chars().filter(|character| return !matches!(character, '\'' | '_')).collect();
    let word = read_number(&cleaned.to_ascii_lowercase(), dialect);
    return (word.unwrap_or_else(|| return Word::Bad(Arc::from(format!("`{written}` is no number")))), length);
}

fn number_length(text: &str) -> usize
{
    let is_prefixed = matches!(text.as_bytes(), [b'0', b'x' | b'X' | b'b' | b'B' | b'o' | b'O', ..]);
    let mut has_point = false;
    let mut before = ' ';
    let mut characters = text.char_indices().peekable();
    while let Some((index, character)) = characters.next()
    {
        let next = characters.peek().map_or(' ', |(_, next)| return *next);
        let belongs = match character
        {
            '_' => true,
            '\'' => next.is_ascii_alphanumeric() && text.get(index.saturating_add(2)..).is_none_or(|rest| return !rest.starts_with('\'')),
            // `1...5` is a range and `x[1].y` a member, so a point needs a digit or nothing behind it.
            '.' if !has_point && !is_prefixed && next != '.' && (!next.is_alphabetic() || matches!(next, 'f' | 'F' | 'd' | 'D' | 'e' | 'E')) => {
                has_point = true;
                true
            }
            '+' | '-' => !is_prefixed && matches!(before, 'e' | 'E') && next.is_ascii_digit() && !text.get(..index).unwrap_or_default().contains(['x', 'h']),
            _ => character.is_ascii_alphanumeric(),
        };
        if !belongs
        {
            return index;
        }
        before = character;
    }
    return text.len();
}

fn read_number(text: &str, dialect: Dialect) -> Option<Word>
{
    let whole = |digits: &str, radix: u32| {
        let digits = digits.trim_end_matches(['u', 'l']);
        // The upper half of 128 bits is kept as the bits it has.
        let number = u128::from_str_radix(digits, radix).ok()?;
        return Some(Word::Whole(number.cast_signed()));
    };
    if let Some(digits) = text.strip_prefix("0x")
    {
        return whole(digits, 16);
    }
    if let Some(digits) = text.strip_suffix('h')
    {
        return whole(digits, 16);
    }
    if let Some(digits) = text.strip_prefix("0b")
    {
        return whole(digits, 2);
    }
    if let Some(digits) = text.strip_prefix("0o")
    {
        return whole(digits, 8);
    }
    if text.bytes().all(|byte| return matches!(byte, b'0'..=b'9' | b'u' | b'l'))
    {
        let is_octal = dialect == Dialect::Template && text.len() > 1 && text.starts_with('0') && !text.contains(['8', '9']);
        return whole(text, if is_octal { 8 } else { 10 });
    }
    if let Some(digits) = text.strip_suffix('b').filter(|digits| return digits.bytes().all(|byte| return matches!(byte, b'0' | b'1')))
    {
        return whole(digits, 2);
    }
    let digits = text.trim_end_matches(['f', 'd', 'l']);
    return digits.parse().ok().map(Word::Real);
}

/// The text or the character that `text` begins with, and how long it is with its quotes.
pub(crate) fn quoted(text: &str, quote: char, dialect: Dialect) -> (Word, usize)
{
    let mut bytes = Vec::new();
    let mut last = 0;
    let mut characters = text.char_indices().skip(1).peekable();
    while let Some((index, character)) = characters.next()
    {
        // `'''` is the character `'`, since nothing else begins with two of them.
        let is_itself = quote == '\'' && index == 1 && text.get(2..).is_some_and(|rest| return rest.starts_with(quote));
        if character == quote && !is_itself
        {
            let length = index.saturating_add(1);
            return (if quote == '"' { Word::Text(Arc::from(bytes)) } else { character_of(&bytes, last) }, length);
        }
        if character == '\n'
        {
            return (Word::Bad(Arc::from("this text has no quote at its end")), index);
        }
        last = u32::from(character);
        if character != '\\'
        {
            bytes.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
            continue;
        }
        let Some((_, escaped)) = characters.next() else
        {
            break;
        };
        let mut hex = |most: usize| {
            let mut value = 0_u32;
            for _ in 0..most
            {
                let Some(digit) = characters.peek().and_then(|(_, digit)| return digit.to_digit(16)) else
                {
                    break;
                };
                value = (value << 4) | digit;
                characters.next();
            }
            return value;
        };
        let byte = match escaped
        {
            'n' => b'\n',
            't' => b'\t',
            'r' => b'\r',
            // `\033` in octal is C, which only the templates follow.
            '0'..='7' if dialect == Dialect::Template => {
                let mut value = escaped.to_digit(8).unwrap_or_default();
                for _ in 0..2
                {
                    let Some(digit) = characters.peek().and_then(|(_, digit)| return digit.to_digit(8)) else
                    {
                        break;
                    };
                    value = (value << 3) | digit;
                    characters.next();
                }
                u8::try_from(value & 0xFF).unwrap_or_default()
            }
            '0' => 0,
            'a' => 7,
            'b' => 8,
            'f' => 12,
            'v' => 11,
            'e' => 27,
            'x' => u8::try_from(hex(2)).unwrap_or_default(),
            'u' => {
                last = hex(4);
                let character = char::from_u32(last).unwrap_or(char::REPLACEMENT_CHARACTER);
                bytes.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
                continue;
            }
            other => {
                last = u32::from(other);
                bytes.extend_from_slice(other.encode_utf8(&mut [0; 4]).as_bytes());
                continue;
            }
        };
        last = u32::from(byte);
        bytes.push(byte);
    }
    return (Word::Bad(Arc::from("this text has no quote at its end")), text.len());
}

/// `'a'` is a character, and `'RIFF'` the number whose bytes those are.
fn character_of(bytes: &[u8], last: u32) -> Word
{
    let is_one = bytes.len() <= 1 || std::str::from_utf8(bytes).is_ok_and(|text| return text.chars().count() == 1);
    return match bytes
    {
        [] => Word::Bad(Arc::from("there is no character between these quotes")),
        _ if is_one => Word::Character(last),
        _ if bytes.len() <= 8 => Word::Whole(bytes.iter().fold(0_i128, |number, byte| return (number << 8) | i128::from(*byte))),
        _ => Word::Bad(Arc::from("this is too long for a character; a text stands in `\"`")),
    };
}
