//! Cyclic redundancy checks of 16, 32 and 64 bits.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CyclicKind
{
    Ccitt16,
    Modbus16,
    Ieee32,
    /// The usual one, beginning with nothing.
    Zero32,
    /// The usual one, with each byte from its high end.
    High32,
    HighZero32,
    Castagnoli32,
    Xz64,
}

/// What one of them is made of.
#[derive(Clone)]
struct Shape
{
    bits: u32,
    polynomial: u64,
    start: u64,
    last_xor: u64,
    is_low_first: bool,
}

const TABLE_LENGTH: usize = 256;

#[derive(Clone)]
pub(crate) struct Cyclic
{
    shape: Shape,
    table: Vec<u64>,
    value: u64,
}

impl CyclicKind
{
    fn shape(self) -> Shape
    {
        return match self
        {
            Self::Ccitt16 => Shape { bits: 16, polynomial: 0x1021, start: 0xFFFF, last_xor: 0, is_low_first: false },
            Self::Modbus16 => Shape { bits: 16, polynomial: 0xA001, start: 0xFFFF, last_xor: 0, is_low_first: true },
            Self::Ieee32 => Shape { bits: 32, polynomial: 0xEDB8_8320, start: 0xFFFF_FFFF, last_xor: 0xFFFF_FFFF, is_low_first: true },
            Self::Zero32 => Shape { bits: 32, polynomial: 0xEDB8_8320, start: 0, last_xor: 0, is_low_first: true },
            Self::High32 => Shape { bits: 32, polynomial: 0x04C1_1DB7, start: 0xFFFF_FFFF, last_xor: 0, is_low_first: false },
            Self::HighZero32 => Shape { bits: 32, polynomial: 0x04C1_1DB7, start: 0, last_xor: 0, is_low_first: false },
            Self::Castagnoli32 => Shape { bits: 32, polynomial: 0x82F6_3B78, start: 0xFFFF_FFFF, last_xor: 0xFFFF_FFFF, is_low_first: true },
            Self::Xz64 => Shape { bits: 64, polynomial: 0xC96C_5795_D787_0F42, start: u64::MAX, last_xor: u64::MAX, is_low_first: true },
        };
    }
}

impl Shape
{
    /// What one byte does to a check that is nothing so far.
    fn step(&self, byte: u64) -> u64
    {
        let top = 1_u64.rotate_left(self.bits.saturating_sub(1));
        let shifted = byte.checked_shl(self.bits.saturating_sub(8)).unwrap_or(0);
        let mut value = if self.is_low_first { byte } else { shifted };
        for _ in 0..8
        {
            let is_out = value & (if self.is_low_first { 1 } else { top }) != 0;
            value = if self.is_low_first { value >> 1 } else { value << 1 };
            value ^= if is_out { self.polynomial } else { 0 };
        }
        return value;
    }
}

impl Cyclic
{
    pub(crate) fn new(kind: CyclicKind) -> Self
    {
        let shape = kind.shape();
        let table = (0..=u64::from(u8::MAX)).map(|byte| return shape.step(byte)).collect();
        let value = shape.start;
        return Self { shape, table, value };
    }

    pub(crate) fn take(&mut self, bytes: &[u8])
    {
        for byte in bytes
        {
            let high = self.value.checked_shr(self.shape.bits.saturating_sub(8)).unwrap_or(0);
            let index = (if self.shape.is_low_first { self.value } else { high } ^ u64::from(*byte)) & 0xFF;
            let step = usize::try_from(index).ok().and_then(|index| return self.table.get(index)).copied().unwrap_or(0);
            debug_assert_eq!(self.table.len(), TABLE_LENGTH, "one for each byte");
            self.value = step ^ if self.shape.is_low_first { self.value >> 8 } else { self.value << 8 };
        }
    }

    /// The number so far, before the last step. Bits above its own mean nothing.
    pub(crate) fn raw(&self) -> u64
    {
        return self.value;
    }

    pub(super) fn finish(&self) -> String
    {
        let digits = usize::try_from(self.shape.bits / 4).unwrap_or(16);
        let text = format!("{:016x}", self.value ^ self.shape.last_xor);
        return text.get(text.len().saturating_sub(digits)..).unwrap_or_default().to_string();
    }
}
