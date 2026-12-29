//! Keys that switch an entry of the table while the game is played: how they are written, and noticing
//! that one was pressed anew.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;

/// A key by the number that Windows has for it, with those that are held down with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hotkey
{
    pub code: u8,
    pub has_control: bool,
    pub has_shift: bool,
    pub has_alt: bool,
}

/// The keys with a name of their own. Letters and digits are their own name and their own number.
const NAMED: [(&str, u8); 40] = [
    ("F1", 0x70), ("F2", 0x71), ("F3", 0x72), ("F4", 0x73), ("F5", 0x74), ("F6", 0x75), ("F7", 0x76), ("F8", 0x77), ("F9", 0x78), ("F10", 0x79),
    ("F11", 0x7A), ("F12", 0x7B), ("Num0", 0x60), ("Num1", 0x61), ("Num2", 0x62), ("Num3", 0x63), ("Num4", 0x64), ("Num5", 0x65), ("Num6", 0x66),
    ("Num7", 0x67), ("Num8", 0x68), ("Num9", 0x69), ("Num*", 0x6A), ("Num+", 0x6B), ("Num-", 0x6D), ("Num.", 0x6E), ("Num/", 0x6F), ("Insert", 0x2D),
    ("Delete", 0x2E), ("Home", 0x24), ("End", 0x23), ("PageUp", 0x21), ("PageDown", 0x22), ("Up", 0x26), ("Down", 0x28), ("Left", 0x25),
    ("Right", 0x27), ("Pause", 0x13), ("Scroll", 0x91), ("Backspace", 0x08),
];

impl Hotkey
{
    /// `F5`, `Ctrl+Num1` or `Ctrl+Shift+K`.
    ///
    /// # Errors
    /// When there is no such key.
    pub fn parse(text: &str) -> Result<Self, String>
    {
        let mut key = Self { code: 0, has_control: false, has_shift: false, has_alt: false };
        let mut rest = text.trim();
        // `Num+` ends with the sign that stands between the others.
        while let Some((first, behind)) = rest.split_once('+').filter(|(_, behind)| return !behind.is_empty())
        {
            match first.trim().to_ascii_lowercase().as_str()
            {
                "ctrl" | "control" | "strg" => key.has_control = true,
                "shift" => key.has_shift = true,
                "alt" => key.has_alt = true,
                _ => return Err(format!("`{text}` is no key; before the last one there can be Ctrl, Shift and Alt")),
            }
            rest = behind.trim();
        }
        let named = NAMED.iter().find(|(name, _)| return name.eq_ignore_ascii_case(rest)).map(|(_, code)| return *code);
        let own = || return match rest.as_bytes()
        {
            [letter] if letter.is_ascii_alphanumeric() => Some(letter.to_ascii_uppercase()),
            _ => None,
        };
        key.code = named.or_else(own).ok_or_else(|| return format!("`{text}` is no key; write it as F5, Num1 or Ctrl+Shift+K"))?;
        // One letter alone is typed all the time.
        if named.is_none() && !key.has_control && !key.has_alt
        {
            return Err(format!("`{text}` alone is used while playing and typing; put Ctrl or Alt before it"));
        }
        return Ok(key);
    }
}

impl fmt::Display for Hotkey
{
    fn fmt(&self, into: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        for (is_held, name) in [(self.has_control, "Ctrl+"), (self.has_shift, "Shift+"), (self.has_alt, "Alt+")]
        {
            if is_held
            {
                into.write_str(name)?;
            }
        }
        return match NAMED.iter().find(|(_, code)| return *code == self.code)
        {
            Some((name, _)) => into.write_str(name),
            None => write!(into, "{}", char::from(self.code)),
        };
    }
}

/// Which keys were down when it was last looked, so that one that is held counts once.
#[derive(Debug, Default)]
pub struct KeysDown
{
    down: BTreeSet<Hotkey>,
}

impl KeysDown
{
    /// The keys that were pressed since the last time.
    pub fn pressed(&mut self, keys: impl IntoIterator<Item = Hotkey>, is_down: impl Fn(Hotkey) -> bool) -> Vec<Hotkey>
    {
        let now: BTreeSet<Hotkey> = keys.into_iter().filter(|key| return is_down(*key)).collect();
        let pressed = now.difference(&self.down).copied().collect();
        self.down = now;
        return pressed;
    }
}
