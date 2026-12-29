//! The numbers that tell whether bytes are the ones they should be.

pub(crate) mod cyclic;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use self::cyclic::{Cyclic, CyclicKind};
use crate::source::ByteSource;
use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};
use std::ops::Range;

const WINDOW: usize = 1 << 20;
/// The largest prime below 2^16, which Adler's sum counts by.
const ADLER_PRIME: u32 = 65_521;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigestKind
{
    Sum8,
    Sum16,
    Sum32,
    Xor8,
    Crc16,
    Crc16Modbus,
    Crc32,
    Crc32c,
    Crc64,
    Adler32,
    Fnv1a32,
    Fnv1a64,
    Md5,
    Sha1,
    Sha256,
    Sha512,
}

enum Running
{
    Sum { total: u32, digits: usize },
    Xor(u8),
    Cyclic(Cyclic),
    Adler { low: u32, high: u32 },
    Fnv32(u32),
    Fnv64(u64),
    Md5(Md5),
    Sha1(Sha1),
    Sha256(Sha256),
    Sha512(Box<Sha512>),
}

impl DigestKind
{
    pub const ALL: [Self; 16] = [
        Self::Sum8, Self::Sum16, Self::Sum32, Self::Xor8, Self::Crc16, Self::Crc16Modbus, Self::Crc32, Self::Crc32c, Self::Crc64,
        Self::Adler32, Self::Fnv1a32, Self::Fnv1a64, Self::Md5, Self::Sha1, Self::Sha256, Self::Sha512,
    ];

    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::Sum8 => "sum8",
            Self::Sum16 => "sum16",
            Self::Sum32 => "sum32",
            Self::Xor8 => "xor8",
            Self::Crc16 => "crc16-ccitt",
            Self::Crc16Modbus => "crc16-modbus",
            Self::Crc32 => "crc32",
            Self::Crc32c => "crc32c",
            Self::Crc64 => "crc64-xz",
            Self::Adler32 => "adler32",
            Self::Fnv1a32 => "fnv1a-32",
            Self::Fnv1a64 => "fnv1a-64",
            Self::Md5 => "md5",
            Self::Sha1 => "sha1",
            Self::Sha256 => "sha256",
            Self::Sha512 => "sha512",
        };
    }

    #[must_use]
    pub fn from_id(name: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|kind| return kind.id() == name);
    }

    fn start(self) -> Running
    {
        return match self
        {
            Self::Sum8 => Running::Sum { total: 0, digits: 2 },
            Self::Sum16 => Running::Sum { total: 0, digits: 4 },
            Self::Sum32 => Running::Sum { total: 0, digits: 8 },
            Self::Xor8 => Running::Xor(0),
            Self::Crc16 => Running::Cyclic(Cyclic::new(CyclicKind::Ccitt16)),
            Self::Crc16Modbus => Running::Cyclic(Cyclic::new(CyclicKind::Modbus16)),
            Self::Crc32 => Running::Cyclic(Cyclic::new(CyclicKind::Ieee32)),
            Self::Crc32c => Running::Cyclic(Cyclic::new(CyclicKind::Castagnoli32)),
            Self::Crc64 => Running::Cyclic(Cyclic::new(CyclicKind::Xz64)),
            Self::Adler32 => Running::Adler { low: 1, high: 0 },
            Self::Fnv1a32 => Running::Fnv32(0x811C_9DC5),
            Self::Fnv1a64 => Running::Fnv64(0xCBF2_9CE4_8422_2325),
            Self::Md5 => Running::Md5(Md5::new()),
            Self::Sha1 => Running::Sha1(Sha1::new()),
            Self::Sha256 => Running::Sha256(Sha256::new()),
            Self::Sha512 => Running::Sha512(Box::new(Sha512::new())),
        };
    }
}

impl Running
{
    fn take(&mut self, bytes: &[u8])
    {
        match self
        {
            Self::Sum { total, .. } => *total = bytes.iter().fold(*total, |sum, byte| return sum.wrapping_add(u32::from(*byte))),
            Self::Xor(value) => *value = bytes.iter().fold(*value, |value, byte| return value ^ byte),
            Self::Cyclic(cyclic) => cyclic.take(bytes),
            Self::Adler { low, high } => {
                for byte in bytes
                {
                    *low = low.wrapping_add(u32::from(*byte)) % ADLER_PRIME;
                    *high = high.wrapping_add(*low) % ADLER_PRIME;
                }
            }
            Self::Fnv32(value) => *value = bytes.iter().fold(*value, |value, byte| return (value ^ u32::from(*byte)).wrapping_mul(0x0100_0193)),
            Self::Fnv64(value) => {
                *value = bytes.iter().fold(*value, |value, byte| return (value ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01B3));
            }
            Self::Md5(state) => state.update(bytes),
            Self::Sha1(state) => state.update(bytes),
            Self::Sha256(state) => state.update(bytes),
            Self::Sha512(state) => state.update(bytes),
        }
    }

    fn finish(self) -> String
    {
        return match self
        {
            Self::Sum { total, digits } => {
                let text = format!("{total:08x}");
                text.get(text.len().saturating_sub(digits)..).unwrap_or_default().to_string()
            }
            Self::Xor(value) => format!("{value:02x}"),
            Self::Cyclic(cyclic) => cyclic.finish(),
            Self::Adler { low, high } => format!("{:08x}", (high << 16) | low),
            Self::Fnv32(value) => format!("{value:08x}"),
            Self::Fnv64(value) => format!("{value:016x}"),
            Self::Md5(state) => plain_hex(&state.finalize()),
            Self::Sha1(state) => plain_hex(&state.finalize()),
            Self::Sha256(state) => plain_hex(&state.finalize()),
            Self::Sha512(state) => plain_hex(&state.finalize()),
        };
    }
}

fn plain_hex(bytes: &[u8]) -> String
{
    return bytes.iter().map(|byte| return format!("{byte:02x}")).collect();
}

/// The digests of a stretch, read once for all of them.
///
/// # Errors
/// When some of it cannot be read.
pub fn digests(source: &dyn ByteSource, range: Range<u64>, kinds: &[DigestKind]) -> Result<Vec<(DigestKind, String)>, String>
{
    let mut running: Vec<(DigestKind, Running)> = kinds.iter().map(|kind| return (*kind, kind.start())).collect();
    let mut at = range.start;
    let end = range.end.min(source.end());
    while at < end
    {
        let left = usize::try_from(end.saturating_sub(at)).unwrap_or(usize::MAX);
        let bytes = source.bytes(at, left.min(WINDOW)).ok_or_else(|| return format!("nothing can be read at {at:#x}"))?;
        for (_, state) in &mut running
        {
            state.take(&bytes);
        }
        at = at.saturating_add(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    }
    return Ok(running.into_iter().map(|(kind, state)| return (kind, state.finish())).collect());
}
