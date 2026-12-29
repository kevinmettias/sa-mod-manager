//! In the language of `ImHex`.

use super::*;

pub const PNG: &str = r#"
#pragma description PNG picture
#pragma endian big
#pragma magic [ 89 50 4E 47 0D 0A 1A 0A ] @ 0x00
#pragma MIME image/png

import std.mem;
import std.string;

enum ColorType : u8 {
    Grayscale = 0x0,
    RGBTriple = 0x2,
    Palette,
    GrayscaleAlpha,
    RGBA = 0x6
};

enum Interlacing : u8 { None, Adam7 };

struct header_t {
    u32 width [[comment("Width of the picture")]];
    u32 height;
    u8 bit_depth;
    ColorType color_type;
    u8 compression_method;
    u8 filter_method;
    Interlacing interlacing;
};

struct text_t {
    char keyword[];
    char text[parent.length - ($ - addressof(keyword))];
};

struct chunk_t {
    u32 length [[color("17BECF")]];
    char name[4];

    #define IHDR_k "IHDR"
    if (name == IHDR_k) {
        header_t header;
    } else if (name == "tEXt") {
        text_t text;
    } else if (length > 0) {
        u8 data[length];
    }
    u32 crc [[format("hexadecimal")]];
} [[format("describe")]];

fn hexadecimal(auto value) {
    return std::format("{:#010x}", value);
};

fn describe(ref auto chunk) {
    return std::format("{}, {} bytes", chunk.name, chunk.length);
};

struct Png {
    type::Magic<"\x89PNG\r\n\x1A\n"> signature;
    chunk_t chunks[while(!std::mem::eof())];
};

Png png @ 0x00;
std::assert(std::core::member_count(png.chunks) == 3, "there are three");
std::print("{} by {}", png.chunks[0].header.width, png.chunks[0].header.height);
"#;

#[test]
fn a_png_is_a_row_of_chunks()
{
    let bytes = png();
    let outcome = found(PNG, Dialect::Pattern, &bytes);
    assert_eq!(notes(&outcome), ["640 by 480"]);
    assert_eq!(shown(&outcome, "png/chunks/[0]/header/width", &bytes), "640");
    assert_eq!(shown(&outcome, "png/chunks/[0]/header/color_type", &bytes), "RGBA (6)");
    assert_eq!(shown(&outcome, "png/chunks/[0]", &bytes), "IHDR, 13 bytes");
    assert_eq!(shown(&outcome, "png/chunks/[1]/text/keyword", &bytes), "Title");
    assert_eq!(shown(&outcome, "png/chunks/[1]/text/text", &bytes), "Map");
    assert_eq!(shown(&outcome, "png/chunks/[2]/crc", &bytes), "0xae426082");
    assert_eq!(at(&outcome, "png/chunks/[0]/length").color, Some([0x17, 0xBE, 0xCF]));
    assert_eq!(at(&outcome, "png/chunks/[0]/header/width").comment.as_deref(), Some("Width of the picture"));
    let png = at(&outcome, "png");
    assert_eq!((png.at, png.length), (0, u64::try_from(bytes.len()).expect("short")));
    let path: Vec<&str> = outcome.field_at(17).iter().map(|field| return field.name.as_str()).collect();
    assert_eq!(path, ["png", "chunks", "[0]", "header", "width"]);
}

#[test]
fn a_png_that_is_none_says_what_is_wrong_and_keeps_what_was_found()
{
    let template = Template::parse(PNG, Dialect::Pattern, &NoIncludes).expect("known");
    assert_eq!(template.description(), Some("PNG picture"));
    assert_eq!(template.magic()[0].0.to_string(), "89 50 4E 47 0D 0A 1A 0A");
    let fault = template.run(&b"GIF89a and more".as_slice(), &RunOptions::default()).fault.expect("no png");
    assert!(fault.message.contains("is expected at 0x0"), "{fault}");
    let mut short = png();
    short.truncate(40);
    let outcome = template.run(&short.as_slice(), &RunOptions::default());
    // `ImHex` goes on with zeros too, but it is said that there is nothing.
    assert_eq!(outcome.fault.as_ref().expect("cut off").message, "there are three");
    assert!(outcome.messages.iter().any(|message| return message.text.contains("the file has only 40 bytes")), "{:?}", outcome.messages);
    assert!(outcome.walk().all(|walked| return walked.field.at + walked.field.length <= 40));
    assert_eq!(at(&outcome, "png/chunks/[1]/length").at, 33);
}

pub const IMG: &str = r#"
#include <std/io.pat>
#include <std/mem.pat>
#include <type/size.pat>

#define SECTOR 2048

struct Entry {
    u32 offset [[transform("sectors"), comment("in bytes")]];
    u16 streaming_size;
    u16 archive_size [[hidden]];
    char name[24];
    u8 data[streaming_size * SECTOR] @ offset [[sealed]];
} [[name(name)]];

fn sectors(u32 count) { return count * SECTOR; };

struct Archive {
    char magic[4];
    std::assert(magic == "VER2", "this is no archive of version 2");
    u32 count;
    Entry entries[count];
};

Archive archive @ 0;
"#;

#[test]
fn an_archive_shows_what_its_entries_point_at()
{
    let bytes = img();
    let outcome = found(IMG, Dialect::Pattern, &bytes);
    assert_eq!(shown(&outcome, "archive/magic", &bytes), "VER2");
    let entry = at(&outcome, "archive/entries/player.txd");
    assert_eq!((entry.at, entry.length), (40, 32));
    let data = at(&outcome, "archive/entries/player.txd/data");
    assert_eq!((data.at, data.length), (4096, 2048));
    assert_eq!(shown(&outcome, "archive/entries/player.txd/offset", &bytes), "4096");
    assert!(at(&outcome, "archive/entries/player.dff/archive_size").is_hidden);
    assert_eq!(at(&outcome, "archive").length, 8 + 64);
}

pub const ZIP: &str = r"
import std.mem;
import std.core;
import type.time;

enum Compression : u16 { None = 0, Shrunk = 1, Reduced = 2 ... 5, Deflated = 8 };

bitfield Flags {
    encrypted : 1;
    compression : 2;
    descriptor : 1;
    padding : 12;
};

namespace zip {
    struct LocalFile {
        u32 signature;
        u16 version;
        Flags flags;
        Compression compression;
        type::DOSTime time;
        type::DOSDate date;
        u32 crc;
        u32 compressed;
        u32 uncompressed;
        u16 nameLength;
        u16 extraLength;
        char name[nameLength];
        if (extraLength > 0)
            u8 extra[extraLength];
        if (compressed > 0)
            char data[compressed];
    };
    struct End {
        u32 signature;
        u16 disk; u16 startDisk; u16 entriesHere; u16 entries;
        u32 size; u32 offset;
        u16 commentLength;
        char comment[commentLength];
    };
}

struct Zip {
    zip::LocalFile files[while(std::mem::read_unsigned($, 4, std::mem::Endian::Little) == 0x04034B50)];
    zip::End end @ std::mem::find_sequence(0, 0x50, 0x4B, 0x05, 0x06);
};
Zip zip @ 0x00;
";

#[test]
fn a_zip_is_read_from_both_ends()
{
    let bytes = zip();
    let outcome = found(ZIP, Dialect::Pattern, &bytes);
    assert_eq!(at(&outcome, "zip/files").children.len(), 2);
    assert_eq!(at(&outcome, "zip/files").type_name, "zip::LocalFile[2]");
    assert_eq!(shown(&outcome, "zip/files/[0]/data", &bytes), "Hello");
    assert_eq!(shown(&outcome, "zip/files/[0]/time", &bytes), "13:18:56");
    assert_eq!(shown(&outcome, "zip/files/[0]/date", &bytes), "2024-09-01");
    assert_eq!(shown(&outcome, "zip/files/[1]/compression", &bytes), "None (0)");
    assert_eq!(shown(&outcome, "zip/end/comment", &bytes), "hi");
}

pub const ELF: &str = r#"
#pragma base_address 0
import std.sys;

enum Class : u8 { Bits32 = 1, Bits64 = 2 };
enum Machine : u16 { X86 = 0x03, Amd64 = 0x3E };

struct Header<Address> {
    Machine machine;
    u32 version;
    Address entry;
    Address programs;
};

struct Elf {
    char magic[4];
    Class class;
    u8 data;
    padding[10];
    match (class) {
        (Class::Bits32): Header<u32> header;
        (Class::Bits64): Header<u64> header;
        (_): std::error("neither 32 nor 64 bits");
    }
};

Elf elf @ $;
u32 *program : u64 @ addressof(elf.header.programs);
"#;

#[test]
fn an_elf_header_depends_on_its_class()
{
    let bytes = Made::default().bytes(b"\x7FELF\x02\x01").up_to(16).u16(0x3E).u32(1).u32(0x1000).u32(0).u32(46).u32(0).up_to(46).u32(99).0;
    let outcome = found(ELF, Dialect::Pattern, &bytes);
    assert_eq!(shown(&outcome, "elf/header/machine", &bytes), "Amd64 (62)");
    assert_eq!(at(&outcome, "elf/header/entry").length, 8);
    assert_eq!(shown(&outcome, "program/*program", &bytes), "99");
    assert_eq!(at(&outcome, "program").value, FieldValue::Pointer { kind: sa_mod_manager_byte_editing::values::ValueKind::parse("u64").expect("known"), to: 46 });
}

pub const WAV: &str = r#"
    #pragma array_limit 0x10000
    struct Chunk {
        char id[4];
        u32 size;
        if (id == "RIFF") {
            char format[4];
            Chunk chunks[while($ < addressof(this) + 8 + size)];
        } else if (id == "fmt ") {
            u16 format; u16 channels; u32 rate; u32 perSecond; u16 align; u16 bits;
        } else {
            s16 samples[size / 2];
        }
    } [[name(std::format("{} chunk", id))]];
    Chunk riff @ 0;
"#;

#[test]
fn a_wav_is_a_tree_of_chunks()
{
    let bytes = wav();
    let outcome = found(WAV, Dialect::Pattern, &bytes);
    assert_eq!(shown(&outcome, "RIFF chunk/chunks/fmt  chunk/rate", &bytes), "44100");
    assert_eq!(shown(&outcome, "RIFF chunk/chunks/data chunk/samples", &bytes), "1, -1");
}
