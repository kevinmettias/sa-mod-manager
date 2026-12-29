//! The ways to compute a checksum that games use, more of them than are shown for a download.

use crate::digest::cyclic::{Cyclic, CyclicKind};
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256};

const ADLER_PRIME: u32 = 65_521;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way
{
    Sum8,
    Sum16,
    Sum32,
    /// Numbers of four bytes added up.
    SumOfWords,
    Xor8,
    XorOfWords,
    Crc16,
    Crc16Modbus,
    Crc32,
    /// As the usual one, without the last step.
    Crc32Jam,
    /// Beginning with nothing instead of with all bits.
    Crc32Zero,
    Crc32ZeroTurned,
    Crc32c,
    /// Each byte from its high end.
    Crc32Bzip2,
    Crc32Mpeg2,
    Crc32High,
    Adler32,
    Fnv1a32,
    Fnv132,
    Djb2,
    Crc64,
    Fnv1a64,
    Md5,
    Sha1,
    Sha256,
}

impl Way
{
    pub const ALL: [Self; 25] = [
        Self::Sum8, Self::Sum16, Self::Sum32, Self::SumOfWords, Self::Xor8, Self::XorOfWords, Self::Crc16, Self::Crc16Modbus, Self::Crc32, Self::Crc32Jam,
        Self::Crc32Zero, Self::Crc32ZeroTurned, Self::Crc32c, Self::Crc32Bzip2, Self::Crc32Mpeg2, Self::Crc32High, Self::Adler32, Self::Fnv1a32, Self::Fnv132,
        Self::Djb2, Self::Crc64, Self::Fnv1a64, Self::Md5, Self::Sha1, Self::Sha256,
    ];

    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::Sum8 => "sum8",
            Self::Sum16 => "sum16",
            Self::Sum32 => "sum32",
            Self::SumOfWords => "sum32-words",
            Self::Xor8 => "xor8",
            Self::XorOfWords => "xor32-words",
            Self::Crc16 => "crc16-ccitt",
            Self::Crc16Modbus => "crc16-modbus",
            Self::Crc32 => "crc32",
            Self::Crc32Jam => "crc32-jam",
            Self::Crc32Zero => "crc32-zero",
            Self::Crc32ZeroTurned => "crc32-zero-turned",
            Self::Crc32c => "crc32c",
            Self::Crc32Bzip2 => "crc32-bzip2",
            Self::Crc32Mpeg2 => "crc32-mpeg2",
            Self::Crc32High => "crc32-high",
            Self::Adler32 => "adler32",
            Self::Fnv1a32 => "fnv1a-32",
            Self::Fnv132 => "fnv1-32",
            Self::Djb2 => "djb2",
            Self::Crc64 => "crc64-xz",
            Self::Fnv1a64 => "fnv1a-64",
            Self::Md5 => "md5",
            Self::Sha1 => "sha1",
            Self::Sha256 => "sha256",
        };
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|way| return way.id() == id);
    }

    /// How many bytes it takes.
    #[must_use]
    pub fn size(self) -> usize
    {
        return match self
        {
            Self::Sum8 | Self::Xor8 => 1,
            Self::Sum16 | Self::Crc16 | Self::Crc16Modbus => 2,
            Self::Crc64 | Self::Fnv1a64 => 8,
            Self::Md5 => 16,
            Self::Sha1 => 20,
            Self::Sha256 => 32,
            _ => 4,
        };
    }

    /// Whether it is a number, which can be kept with either end first, and not a row of bytes.
    #[must_use]
    pub fn is_number(self) -> bool
    {
        return !matches!(self, Self::Md5 | Self::Sha1 | Self::Sha256);
    }
}

/// Something that goes through bytes once and gives the checksums of one or more ways.
#[derive(Clone)]
pub(super) enum Machine
{
    Sum(u32),
    Words
    {
        sum: u32,
        xor: u32,
        /// The bytes of a number that is not whole yet.
        begun: Vec<u8>,
    },
    Xor(u8),
    Cyclic(CyclicKind, Cyclic),
    Adler { low: u32, high: u32 },
    Fnv32 { value: u32, multiplies_first: bool },
    Fnv64(u64),
    Djb2(u32),
    Md5(Md5),
    Sha1(Sha1),
    Sha256(Sha256),
}

impl Machine
{
    /// One for every way.
    pub(super) fn all() -> Vec<Self>
    {
        let cyclic = |kind: CyclicKind| return Self::Cyclic(kind, Cyclic::new(kind));
        return vec![
            Self::Sum(0), Self::Words { sum: 0, xor: 0, begun: Vec::new() }, Self::Xor(0), cyclic(CyclicKind::Ccitt16), cyclic(CyclicKind::Modbus16),
            cyclic(CyclicKind::Ieee32), cyclic(CyclicKind::Zero32), cyclic(CyclicKind::High32), cyclic(CyclicKind::HighZero32), cyclic(CyclicKind::Castagnoli32),
            Self::Adler { low: 1, high: 0 }, Self::Fnv32 { value: 0x811C_9DC5, multiplies_first: false }, Self::Fnv32 { value: 0x811C_9DC5, multiplies_first: true },
            Self::Djb2(5381), cyclic(CyclicKind::Xz64), Self::Fnv64(0xCBF2_9CE4_8422_2325), Self::Md5(Md5::new()), Self::Sha1(Sha1::new()), Self::Sha256(Sha256::new()),
        ];
    }

    /// The one that computes this way.
    pub(super) fn of(way: Way) -> Self
    {
        return Self::all().into_iter().find(|machine| return machine.ways().contains(&way)).unwrap_or(Self::Sum(0));
    }

    /// What it gives values for.
    pub(super) fn ways(&self) -> &'static [Way]
    {
        return match self
        {
            Self::Sum(_) => &[Way::Sum8, Way::Sum16, Way::Sum32],
            Self::Words { .. } => &[Way::SumOfWords, Way::XorOfWords],
            Self::Xor(_) => &[Way::Xor8],
            Self::Cyclic(kind, _) => match kind
            {
                CyclicKind::Ccitt16 => &[Way::Crc16],
                CyclicKind::Modbus16 => &[Way::Crc16Modbus],
                CyclicKind::Ieee32 => &[Way::Crc32, Way::Crc32Jam],
                CyclicKind::Zero32 => &[Way::Crc32Zero, Way::Crc32ZeroTurned],
                CyclicKind::High32 => &[Way::Crc32Bzip2, Way::Crc32Mpeg2],
                CyclicKind::HighZero32 => &[Way::Crc32High],
                CyclicKind::Castagnoli32 => &[Way::Crc32c],
                CyclicKind::Xz64 => &[Way::Crc64],
            },
            Self::Adler { .. } => &[Way::Adler32],
            Self::Fnv32 { multiplies_first: false, .. } => &[Way::Fnv1a32],
            Self::Fnv32 { multiplies_first: true, .. } => &[Way::Fnv132],
            Self::Fnv64(_) => &[Way::Fnv1a64],
            Self::Djb2(_) => &[Way::Djb2],
            Self::Md5(_) => &[Way::Md5],
            Self::Sha1(_) => &[Way::Sha1],
            Self::Sha256(_) => &[Way::Sha256],
        };
    }

    pub(super) fn take(&mut self, bytes: &[u8])
    {
        const PRIME: u32 = 0x0100_0193;
        match self
        {
            Self::Sum(total) => *total = bytes.iter().fold(*total, |sum, byte| return sum.wrapping_add(u32::from(*byte))),
            Self::Words { sum, xor, begun } => take_words(sum, xor, begun, bytes),
            Self::Xor(value) => *value = bytes.iter().fold(*value, |value, byte| return value ^ byte),
            Self::Cyclic(_, cyclic) => cyclic.take(bytes),
            Self::Adler { low, high } =>
            {
                for byte in bytes
                {
                    *low = low.wrapping_add(u32::from(*byte)) % ADLER_PRIME;
                    *high = high.wrapping_add(*low) % ADLER_PRIME;
                }
            }
            Self::Fnv32 { value, multiplies_first: false } => *value = bytes.iter().fold(*value, |value, byte| return (value ^ u32::from(*byte)).wrapping_mul(PRIME)),
            Self::Fnv32 { value, multiplies_first: true } => *value = bytes.iter().fold(*value, |value, byte| return value.wrapping_mul(PRIME) ^ u32::from(*byte)),
            Self::Fnv64(value) => *value = bytes.iter().fold(*value, |value, byte| return (value ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3)),
            Self::Djb2(value) => *value = bytes.iter().fold(*value, |value, byte| return value.wrapping_mul(33).wrapping_add(u32::from(*byte))),
            Self::Md5(state) => state.update(bytes),
            Self::Sha1(state) => state.update(bytes),
            Self::Sha256(state) => state.update(bytes),
        }
    }

    /// The checksum so far, with its highest byte first. Nothing for a way that this one does not compute.
    pub(super) fn value(&self, way: Way) -> Option<Vec<u8>>
    {
        if !self.ways().contains(&way)
        {
            return None;
        }
        let number: u64 = match self
        {
            Self::Sum(total) => u64::from(*total),
            Self::Words { sum, xor, begun } =>
            {
                let (mut sum, mut xor) = (*sum, *xor);
                // The bytes behind the last whole number count as one with zeros behind them.
                let missing = 4_usize.saturating_sub(begun.len());
                take_words(&mut sum, &mut xor, &mut begun.clone(), &vec![0; if begun.is_empty() { 0 } else { missing }]);
                u64::from(if way == Way::XorOfWords { xor } else { sum })
            }
            Self::Xor(value) => u64::from(*value),
            Self::Cyclic(_, cyclic) =>
            {
                let is_turned = matches!(way, Way::Crc32 | Way::Crc32ZeroTurned | Way::Crc32c | Way::Crc32Bzip2 | Way::Crc64);
                if is_turned { !cyclic.raw() } else { cyclic.raw() }
            }
            Self::Adler { low, high } => u64::from((high << 16) | low),
            Self::Fnv32 { value, .. } | Self::Djb2(value) => u64::from(*value),
            Self::Fnv64(value) => *value,
            Self::Md5(state) => return Some(state.clone().finalize().to_vec()),
            Self::Sha1(state) => return Some(state.clone().finalize().to_vec()),
            Self::Sha256(state) => return Some(state.clone().finalize().to_vec()),
        };
        return number.to_be_bytes().get(8_usize.saturating_sub(way.size())..).map(<[u8]>::to_vec);
    }
}

fn take_words(sum: &mut u32, xor: &mut u32, begun: &mut Vec<u8>, bytes: &[u8])
{
    let mut add = |word: [u8; 4]| {
        let word = u32::from_le_bytes(word);
        *sum = sum.wrapping_add(word);
        *xor ^= word;
    };
    let count = if begun.is_empty() { 0 } else { 4_usize.saturating_sub(begun.len()).min(bytes.len()) };
    let (first, rest) = bytes.split_at_checked(count).unwrap_or((bytes, &[]));
    begun.extend_from_slice(first);
    if let Ok(word) = <[u8; 4]>::try_from(begun.as_slice())
    {
        add(word);
        begun.clear();
    }
    let (words, left) = rest.as_chunks::<4>();
    words.iter().for_each(|word| add(*word));
    begun.extend_from_slice(left);
}
