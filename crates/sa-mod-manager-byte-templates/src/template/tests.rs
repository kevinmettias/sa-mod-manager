//! Whole templates over small files that are made here.

mod damaged;
mod editor;
mod patterns;
mod scripts;
mod speed;
mod templates;

use super::*;
use crate::dialect::NoIncludes;
use crate::field::FieldValue;
use crate::trials::{at, found, notes, shown};

/// Bytes put together from what stands in a file.
#[derive(Default)]
struct Made(Vec<u8>);

impl Made
{
    fn text(mut self, text: &str) -> Self
    {
        self.0.extend_from_slice(text.as_bytes());
        return self;
    }

    fn bytes(mut self, bytes: &[u8]) -> Self
    {
        self.0.extend_from_slice(bytes);
        return self;
    }

    fn u16(self, number: u16) -> Self
    {
        return self.bytes(&number.to_le_bytes());
    }

    fn u32(self, number: u32) -> Self
    {
        return self.bytes(&number.to_le_bytes());
    }

    fn u32_big(self, number: u32) -> Self
    {
        return self.bytes(&number.to_be_bytes());
    }

    fn up_to(mut self, length: usize) -> Self
    {
        self.0.resize(length, 0);
        return self;
    }
}

fn png() -> Vec<u8>
{
    return Made::default()
        .bytes(b"\x89PNG\r\n\x1A\n")
        .u32_big(13)
        .text("IHDR")
        .u32_big(640)
        .u32_big(480)
        .bytes(&[8, 6, 0, 0, 0])
        .u32_big(0x1122_3344)
        .u32_big(9)
        .text("tEXt")
        .bytes(b"Title\0Map")
        .u32_big(1)
        .u32_big(0)
        .text("IEND")
        .u32_big(0xAE42_6082)
        .0;
}

/// Two entries of one sector each, behind a list of names.
fn img() -> Vec<u8>
{
    return Made::default()
        .text("VER2")
        .u32(2)
        .u32(1)
        .u16(1)
        .u16(0)
        .text("player.dff")
        .up_to(12 + 28)
        .up_to(40)
        .u32(2)
        .u16(1)
        .u16(0)
        .text("player.txd")
        .up_to(8 + 64)
        .up_to(2048)
        .text("first")
        .up_to(4096)
        .text("second")
        .up_to(6144)
        .0;
}

fn zip() -> Vec<u8>
{
    let local = |name: &str, body: &str| {
        return Made::default()
            .u32(0x0403_4B50)
            .u16(20)
            .u16(0)
            .u16(0)
            .u16(0x6A5C)
            .u16(0x5921)
            .u32(0xCAFE)
            .u32(u32::try_from(body.len()).expect("short"))
            .u32(u32::try_from(body.len()).expect("short"))
            .u16(u16::try_from(name.len()).expect("short"))
            .u16(0)
            .text(name)
            .text(body)
            .0;
    };
    let end = Made::default().u32(0x0605_4B50).u16(0).u16(0).u16(0).u16(0).u32(0).u32(0).u16(2).text("hi").0;
    return [local("a.txt", "Hello"), local("b.txt", ""), end].concat();
}

fn wav() -> Vec<u8>
{
    return Made::default()
        .text("RIFF")
        .u32(40)
        .text("WAVEfmt ")
        .u32(16)
        .u16(1)
        .u16(2)
        .u32(44_100)
        .u32(176_400)
        .u16(4)
        .u16(16)
        .text("data")
        .u32(4)
        .bytes(&[1, 0, 0xFF, 0xFF])
        .0;
}

fn bmp() -> Vec<u8>
{
    return Made::default()
        .text("BM")
        .u32(54 + 16)
        .u32(0)
        .u32(54)
        .u32(40)
        .u32(2)
        .u32(2)
        .u16(1)
        .u16(24)
        .u32(0)
        .u32(16)
        .u32(2835)
        .u32(2835)
        .u32(0)
        .u32(0)
        .bytes(&[1, 2, 3, 4, 5, 6, 0, 0])
        .bytes(&[7, 8, 9, 10, 11, 12, 0, 0])
        .0;
}
