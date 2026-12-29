//! In the language of the 010 Editor.

use super::*;
use crate::outcome::Level;

pub const PNG: &str = r#"
//------------------------------------------------
//--- 010 Editor Binary Template
//      File: PNG.bt
//------------------------------------------------
RequiresVersion(8);

typedef uint32 U32 <format=hex>;

typedef enum <byte> { None = 0, Adam7 = 1 } INTERLACE;
typedef enum <byte> pngColorType { Grayscale = 0, TrueColor = 2, Indexed, TrueColorAlpha = 6 } PNG_COLOR;

typedef struct {
    uint32 width;
    uint32 height;
    ubyte bits;
    PNG_COLOR color;
    ubyte method, filter;
    INTERLACE interlace;
} IHDR <read=readIHDR>;

string readIHDR(IHDR &ihdr) {
    local string s;
    SPrintf(s, "%i x %i (x%i)", ihdr.width, ihdr.height, ihdr.bits);
    return s;
}

typedef union {
    U32 number;
    char text[4];
} CTYPE <read=readType>;

string readType(local CTYPE &type) { return type.text; }

typedef struct {
    local int64 start = FTell();
    uint32 length;
    CTYPE type;
    if (type.text == "IHDR")
        IHDR ihdr;
    else if (type.text == "tEXt") {
        string label;
        char data[length - Strlen(label) - 1];
    }
    else if (length > 0)
        ubyte data[length];
    local int64 behind = FTell();
    U32 crc;
} CHUNK <read=readChunk>;

string readChunk(local CHUNK &chunk) {
    local string text;
    SPrintf(text, "%s (%d)", chunk.type.text, chunk.length);
    return text;
}

char signature[8] <bgcolor=cLtGray, name="PNG signature">;
if (Memcmp(signature, "\x89PNG\r\n\x1A\n", 8) != 0) {
    Warning("File is not a PNG image. Template stopped.");
    return -1;
}
BigEndian();
local int count = 0;
while (!FEof()) {
    CHUNK chunk;
    count++;
    if (chunk.type.text == "IEND")
        break;
}
Printf("%d chunks, ", count);
Printf("first is %s\n", chunk[0].type.text);
"#;

#[test]
fn a_png_is_a_row_of_chunks()
{
    let bytes = png();
    let outcome = found(PNG, Dialect::Template, &bytes);
    assert_eq!(notes(&outcome), ["3 chunks, first is IHDR"]);
    let names: Vec<&str> = outcome.fields.iter().map(|field| return field.name.as_str()).collect();
    assert_eq!(names, ["PNG signature", "chunk[0]", "chunk[1]", "chunk[2]"]);
    assert_eq!(outcome.fields[0].color, Some([0xE0, 0xE0, 0xE0]));
    assert_eq!(shown(&outcome, "chunk[0]/ihdr", &bytes), "640 x 480 (x8)");
    assert_eq!(shown(&outcome, "chunk[0]", &bytes), "IHDR (13)");
    assert_eq!(shown(&outcome, "chunk[1]/label", &bytes), "Title");
    assert_eq!(shown(&outcome, "chunk[1]/data", &bytes), "Map");
    assert_eq!(shown(&outcome, "chunk[2]/crc", &bytes), "0xAE426082");
    assert_eq!(shown(&outcome, "chunk[0]/ihdr/color", &bytes), "TrueColorAlpha (6)");
    let other = Template::parse(PNG, Dialect::Template, &NoIncludes).expect("known").run(&b"GIF89a and more".as_slice(), &RunOptions::default());
    assert_eq!(other.fault, None);
    assert_eq!(other.messages[0].level, Level::Warning);
}

pub const BMP: &str = r##"
    #define BI_RGB 0
    typedef struct {
        char    bfType[2];
        DWORD   bfSize;
        WORD    bfReserved1;
        WORD    bfReserved2;
        DWORD   bfOffBits;
    } BITMAPFILEHEADER;
    typedef struct bmpInfo {
        DWORD biSize; LONG biWidth; LONG biHeight;
        WORD biPlanes; WORD biBitCount;
        DWORD biCompression; DWORD biSizeImage;
        LONG biXPelsPerMeter; LONG biYPelsPerMeter;
        DWORD biClrUsed; DWORD biClrImportant;
    } BITMAPINFOHEADER;
    typedef struct { UBYTE rgbBlue; UBYTE rgbGreen; UBYTE rgbRed; } RGBTRIPLE <read=ReadRGBTRIPLE>;
    string ReadRGBTRIPLE(RGBTRIPLE &a) {
        string s;
        SPrintf(s, "#%02X%02X%02X", a.rgbRed, a.rgbGreen, a.rgbBlue);
        return s;
    }
    LittleEndian();
    SetBackColor(cLtGray);
    BITMAPFILEHEADER bmfh;
    BITMAPINFOHEADER bmih;
    if (bmfh.bfType != "BM") { Warning("no BMP"); return -1; }
    if (bmih.biClrUsed > 0) RGBTRIPLE aColors[bmih.biClrUsed];
    SetBackColor(cNone);
    local int bytesPerLine = (int)Ceil(bmih.biWidth * bmih.biBitCount / 8.0);
    local int padding = 4 - (bytesPerLine % 4);
    if (padding == 4) padding = 0;
    FSeek(bmfh.bfOffBits);
    struct BITMAPLINE {
        RGBTRIPLE colors[bmih.biWidth];
        if (padding != 0) UCHAR padBytes[padding];
    } lines[bmih.biHeight] <optimize=true>;
"##;

#[test]
fn a_bmp_has_lines_with_padding()
{
    let bytes = bmp();
    let outcome = found(BMP, Dialect::Template, &bytes);
    assert_eq!(shown(&outcome, "bmih/biWidth", &bytes), "2");
    assert_eq!(shown(&outcome, "lines/[1]/colors/[0]", &bytes), "#090807");
    assert_eq!(at(&outcome, "lines").type_name, "BITMAPLINE[2]");
    assert_eq!((at(&outcome, "lines").at, at(&outcome, "lines").length), (54, 16));
    assert_eq!(at(&outcome, "bmfh/bfSize").color, Some([0xE0, 0xE0, 0xE0]));
    assert_eq!(at(&outcome, "lines").color, None);
}

pub const ZIP: &str = r#"
    typedef enum <short> { COMP_STORED = 0, COMP_SHRUNK = 1, COMP_DEFLATE = 8 } COMPTYPE;
    typedef struct {
        ushort encrypted : 1;
        ushort level : 2;
        ushort descriptor : 1;
        ushort : 4;
        ushort rest : 8;
    } FLAGS;
    typedef struct {
        char frSignature[4];
        ushort frVersion;
        FLAGS frFlags;
        COMPTYPE frCompression;
        DOSTIME frFileTime;
        DOSDATE frFileDate;
        uint frCrc <format=hex>;
        uint frCompressedSize;
        uint frUncompressedSize;
        ushort frFileNameLength;
        ushort frExtraFieldLength;
        if (frFileNameLength > 0) char frFileName[frFileNameLength];
        if (frExtraFieldLength > 0) uchar frExtraField[frExtraFieldLength];
        if (frCompressedSize > 0) uchar frData[frCompressedSize];
    } ZIPFILERECORD <read=ReadZIPFILERECORD, write=WriteZIPFILERECORD>;
    string ReadZIPFILERECORD(ZIPFILERECORD &file) {
        if (exists(file.frFileName)) return file.frFileName;
        else return "";
    }
    typedef struct {
        char elSignature[4];
        ushort elDiskNumber; ushort elStartDiskNumber; ushort elEntriesOnDisk; ushort elEntriesInDirectory;
        uint elDirectorySize; uint elDirectoryOffset;
        ushort elCommentLength;
        if (elCommentLength > 0) char elComment[elCommentLength];
    } ZIPENDLOCATOR;
    local uint tag;
    LittleEndian();
    while (!FEof()) {
        tag = ReadUInt(FTell());
        switch (tag) {
            case 0x04034b50: ZIPFILERECORD record; break;
            case 0x06054b50: ZIPENDLOCATOR endLocator; break;
            default:
                Warning("Unknown tag 0x%X", tag);
                return -1;
        }
    }
"#;

#[test]
fn a_zip_is_told_by_its_signatures()
{
    let bytes = zip();
    let outcome = found(ZIP, Dialect::Template, &bytes);
    assert_eq!(shown(&outcome, "record[0]", &bytes), "a.txt");
    assert_eq!(shown(&outcome, "record[0]/frFileTime", &bytes), "13:18:56");
    assert_eq!(shown(&outcome, "record[0]/frData", &bytes), "72, 101, 108, 108, 111");
    assert_eq!(shown(&outcome, "endLocator/elComment", &bytes), "hi");
    assert_eq!(at(&outcome, "record[1]/frFlags").children.len(), 4);
    assert_eq!(outcome.messages, []);
}

pub const IMG: &str = r#"
    struct DirEntry;
    struct Header { char magic[4]; uint32 count; };
    struct DirEntry {
        uint32 offset; uint16 size; uint16 unused <hidden=true>;
        char name[24];
    };
    struct File (int size) { uchar data[size * 2048]; };
    Header header;
    if (Strcmp(header.magic, "VER2")) { Warning("no archive"); return; }
    DirEntry entries[header.count] <name=EntryName, optimize=false>;
    string EntryName(DirEntry &e) { return "never called for an array"; }
    local int i;
    for (i = 0; i < header.count; i++) {
        FSeek(entries[i].offset * 2048);
        File file(entries[i].size) <comment=Comment>;
    }
    string Comment(File &file) { return Str("at %Lu", startof(file)); }
"#;

#[test]
fn an_archive_jumps_to_its_files()
{
    let bytes = img();
    let outcome = found(IMG, Dialect::Template, &bytes);
    assert_eq!(shown(&outcome, "file[1]/data", &bytes).split(',').next(), Some("115"));
    assert_eq!(at(&outcome, "file[1]").comment.as_deref(), Some("at 4096"));
    assert_eq!(at(&outcome, "file[1]").at, 4096);
}
