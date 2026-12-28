//! Text in the few ways games keep it.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextKind
{
    Utf8,
    /// One byte for each character, the first 256 of Unicode.
    Latin,
    Utf16,
    Utf16Big,
}

impl TextKind
{
    pub const ALL: [Self; 4] = [Self::Utf8, Self::Latin, Self::Utf16, Self::Utf16Big];

    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::Utf8 => "text",
            Self::Latin => "latin1",
            Self::Utf16 => "utf16",
            Self::Utf16Big => "utf16be",
        };
    }

    #[must_use]
    pub fn from_id(name: &str) -> Option<Self>
    {
        // dispatch-table: allow: the names of a fixed vocabulary
        return match name
        {
            "utf8" | "utf-8" | "string" | "ascii" => Some(Self::Utf8),
            "wstring" | "unicode" | "utf-16" => Some(Self::Utf16),
            _ => Self::ALL.into_iter().find(|kind| return kind.id() == name),
        };
    }

    /// # Errors
    /// When a character has no byte of its own in this kind of text.
    pub fn encode(self, text: &str) -> Result<Vec<u8>, String>
    {
        return match self
        {
            Self::Utf8 => Ok(text.as_bytes().to_vec()),
            Self::Latin => text
                .chars()
                .map(|character| return u8::try_from(character).map_err(|_| return format!("latin1 has no `{character}`")))
                .collect(),
            Self::Utf16 => Ok(text.encode_utf16().flat_map(u16::to_le_bytes).collect()),
            Self::Utf16Big => Ok(text.encode_utf16().flat_map(u16::to_be_bytes).collect()),
        };
    }

    /// The text of `bytes`, up to the first that is nothing. What is no text is shown as `\u{FFFD}`.
    #[must_use]
    pub fn decode(self, bytes: &[u8]) -> String
    {
        let units = |of: fn([u8; 2]) -> u16| {
            let units = bytes.as_chunks::<2>().0.iter().map(|pair| return of(*pair));
            let units: Vec<u16> = units.take_while(|unit| return *unit != 0).collect();
            return String::from_utf16_lossy(&units);
        };
        let until_nothing = bytes.split(|byte| return *byte == 0).next().unwrap_or_default();
        return match self
        {
            Self::Utf8 => String::from_utf8_lossy(until_nothing).into_owned(),
            Self::Latin => until_nothing.iter().copied().map(char::from).collect(),
            Self::Utf16 => units(u16::from_le_bytes),
            Self::Utf16Big => units(u16::from_be_bytes),
        };
    }
}
