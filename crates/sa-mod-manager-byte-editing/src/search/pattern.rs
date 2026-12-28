//! A row of bytes of which some, or some halves, may be anything.

use std::fmt;

/// The bit that makes a letter small.
const CASE_BIT: u8 = 0x20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place
{
    value: u8,
    /// The bits that have to be as in `value`.
    mask: u8,
}

/// `DE AD ?? 4? ?F`: a byte in hex, or `?` for what may be anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BytePattern
{
    places: Vec<Place>,
    /// The place that is looked for first, which is one that few bytes match.
    anchor: Option<(usize, u8)>,
}

impl BytePattern
{
    fn new(places: Vec<Place>) -> Self
    {
        // These fill whole stretches of a program or a save.
        let is_common = |value: u8| return matches!(value, 0x00 | 0xFF | 0xCC | 0x90);
        let full = || return places.iter().enumerate().filter(|(_, place)| return place.mask == u8::MAX);
        let anchor = full().find(|(_, place)| return !is_common(place.value)).or_else(|| return full().next());
        let anchor = anchor.map(|(index, place)| return (index, place.value));
        return Self { places, anchor };
    }

    #[must_use]
    pub fn exact(bytes: &[u8]) -> Self
    {
        return Self::new(bytes.iter().map(|value| return Place { value: *value, mask: u8::MAX }).collect());
    }

    /// Letters match in both cases.
    #[must_use]
    pub fn in_any_case(bytes: &[u8]) -> Self
    {
        let place = |value: &u8| {
            let mask = if value.is_ascii_alphabetic() { !CASE_BIT } else { u8::MAX };
            return Place { value: *value & mask, mask };
        };
        return Self::new(bytes.iter().map(place).collect());
    }

    /// # Errors
    /// When something in it is neither hex nor `?`.
    pub fn parse(text: &str) -> Result<Self, String>
    {
        let text = text.replace("\\x", " ").replace("0x", " ").replace("0X", " ").replace(',', " ");
        let mut places = Vec::new();
        for word in text.split_whitespace()
        {
            if matches!(word, "?" | "*")
            {
                places.push(Place { value: 0, mask: 0 });
                continue;
            }
            let halves: Vec<char> = word.chars().collect();
            for pair in halves.chunks(2)
            {
                let [high, low] = pair else
                {
                    return Err(format!("`{word}` has half a byte too many"));
                };
                let refused = || return format!("`{high}{low}` is no byte in hex");
                let (high_value, high_mask) = half(*high).ok_or_else(refused)?;
                let (low_value, low_mask) = half(*low).ok_or_else(refused)?;
                places.push(Place { value: (high_value << 4) | low_value, mask: (high_mask << 4) | low_mask });
            }
        }
        return Ok(Self::new(places));
    }

    #[must_use]
    pub fn length(&self) -> usize
    {
        return self.places.len();
    }

    /// The bytes, when none of them is left open.
    #[must_use]
    pub fn exact_bytes(&self) -> Option<Vec<u8>>
    {
        return self.places.iter().map(|place| return (place.mask == u8::MAX).then_some(place.value)).collect();
    }

    /// `over` with what this leaves open, and the bytes of this everywhere else.
    #[must_use]
    pub fn laid_over(&self, over: &[u8]) -> Vec<u8>
    {
        let laid = |(place, under): (&Place, &u8)| return place.value | (under & !place.mask);
        return self.places.iter().zip(over).map(laid).collect();
    }

    #[must_use]
    pub fn matches(&self, bytes: &[u8]) -> bool
    {
        return bytes.len() >= self.places.len() && self.places.iter().zip(bytes).all(|(place, byte)| return byte & place.mask == place.value);
    }

    #[must_use]
    pub fn first_in(&self, bytes: &[u8], from: usize) -> Option<usize>
    {
        let last = bytes.len().checked_sub(self.places.len())?;
        let mut start = from;
        while start <= last
        {
            if let Some((index, value)) = self.anchor
            {
                let rest = bytes.get(start.saturating_add(index)..)?;
                start = start.saturating_add(rest.iter().position(|byte| return *byte == value)?);
            }
            if start <= last && self.matches(bytes.get(start..)?)
            {
                return Some(start);
            }
            start = start.saturating_add(1);
        }
        return None;
    }
}

/// The value and the mask of one half of a byte.
fn half(character: char) -> Option<(u8, u8)>
{
    if matches!(character, '?' | '*')
    {
        return Some((0, 0));
    }
    return u8::try_from(character.to_digit(16)?).ok().map(|value| return (value, 0xF));
}

impl fmt::Display for BytePattern
{
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        for (index, place) in self.places.iter().enumerate()
        {
            let shown = |value: u8, mask: u8| return if mask == 0 { "?".to_string() } else { format!("{value:X}") };
            let space = if index == 0 { "" } else { " " };
            write!(into, "{space}{}{}", shown(place.value >> 4, place.mask >> 4), shown(place.value & 0xF, place.mask & 0xF))?;
        }
        return Ok(());
    }
}
