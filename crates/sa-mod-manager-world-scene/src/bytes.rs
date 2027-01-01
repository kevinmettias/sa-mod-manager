//! Writing and reading the byte form: numbers of four bytes with the lowest byte first,
//! texts and lists with their length in front.

/// What was written last does not have the form that is read, so a list that was kept
/// by another version of the program is not taken for one of this.
pub(crate) const FORM: u32 = 2;
/// The form of a world whose things have a scale and name their simple versions.
pub(crate) const LINKED_FORM: u32 = 3;

pub(crate) const NUMBER_BYTES: usize = 4;

#[derive(Default)]
pub(crate) struct Writer
{
    pub(crate) bytes: Vec<u8>,
}

impl Writer
{
    /// A writer whose bytes begin with the number of the form.
    pub(crate) fn with_form() -> Self
    {
        return Self::of_form(FORM);
    }

    pub(crate) fn of_form(form: u32) -> Self
    {
        let mut writer = Self::default();
        writer.number(form);
        return writer;
    }

    pub(crate) fn number(&mut self, number: u32)
    {
        self.bytes.extend_from_slice(&number.to_le_bytes());
    }

    /// The length of a list. One that is longer than the form can say is said to be
    /// empty, which makes what follows unreadable instead of wrong.
    pub(crate) fn count(&mut self, count: usize)
    {
        self.number(u32::try_from(count).unwrap_or(0));
    }

    pub(crate) fn floats(&mut self, floats: &[f32])
    {
        self.numbers(floats.len(), floats.iter().map(|float| return float.to_bits()));
    }

    /// So many numbers after each other. A shape has some hundred thousand of them, and a
    /// module that writes one at a time takes longer for that than for all else.
    pub(crate) fn numbers(&mut self, count: usize, numbers: impl Iterator<Item = u32>)
    {
        let start = self.bytes.len();
        self.bytes.resize(start.saturating_add(count.saturating_mul(NUMBER_BYTES)), 0);
        let places = self.bytes.get_mut(start..).unwrap_or_default().as_chunks_mut::<NUMBER_BYTES>().0;
        for (place, number) in places.iter_mut().zip(numbers)
        {
            *place = number.to_le_bytes();
        }
    }

    pub(crate) fn block(&mut self, bytes: &[u8])
    {
        self.count(bytes.len());
        self.bytes.extend(bytes);
    }

    pub(crate) fn text(&mut self, text: &str)
    {
        self.block(text.as_bytes());
    }
}

/// Reads from the front; every answer is `None` once the bytes are cut short.
pub(crate) struct Reader<'a>
{
    rest: &'a [u8],
}

impl<'a> Reader<'a>
{
    /// `None` when the bytes do not begin with the number of the form.
    pub(crate) fn with_form(bytes: &'a [u8]) -> Option<Self>
    {
        return Self::of_form(bytes, &[FORM]).map(|(reader, _)| return reader);
    }

    /// The same for bytes that may have any of these forms, with the one they have.
    pub(crate) fn of_form(bytes: &'a [u8], forms: &[u32]) -> Option<(Self, u32)>
    {
        let mut reader = Self { rest: bytes };
        let form = reader.number()?;
        return forms.contains(&form).then_some((reader, form));
    }

    pub(crate) fn is_at_the_end(&self) -> bool
    {
        return self.rest.is_empty();
    }

    pub(crate) fn number(&mut self) -> Option<u32>
    {
        let (number, rest) = self.rest.split_first_chunk::<NUMBER_BYTES>()?;
        self.rest = rest;
        return Some(u32::from_le_bytes(*number));
    }

    /// The length of a list whose items take at least `least` bytes each. One that
    /// cannot fit into what is left is refused before anything is made for it.
    pub(crate) fn count(&mut self, least: usize) -> Option<usize>
    {
        let count = usize::try_from(self.number()?).ok()?;
        return (count.checked_mul(least)? <= self.rest.len()).then_some(count);
    }

    /// `N` numbers with a point; `None` as well when one of them is no number.
    pub(crate) fn floats<const N: usize>(&mut self) -> Option<[f32; N]>
    {
        let mut floats = [0.0; N];
        for float in &mut floats
        {
            *float = f32::from_bits(self.number()?);
        }
        return floats.iter().all(|float| return float.is_finite()).then_some(floats);
    }

    pub(crate) fn exactly<const N: usize>(&mut self) -> Option<[u8; N]>
    {
        let (bytes, rest) = self.rest.split_first_chunk::<N>()?;
        self.rest = rest;
        return Some(*bytes);
    }

    pub(crate) fn block(&mut self) -> Option<&'a [u8]>
    {
        let length = self.count(1)?;
        let (block, rest) = self.rest.split_at_checked(length)?;
        self.rest = rest;
        return Some(block);
    }

    pub(crate) fn text(&mut self) -> Option<String>
    {
        return String::from_utf8(self.block()?.to_vec()).ok();
    }
}
