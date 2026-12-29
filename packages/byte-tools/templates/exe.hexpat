// A program or library of Windows: its headers, its sections, and which other libraries it uses.
#pragma description Program or library of Windows (.exe, .dll, .asi)
#pragma endian little
#pragma magic [ 4D 5A ] @ 0x00

#include <std/mem.pat>

enum Machine : u16 { X86 = 0x014C, X64 = 0x8664, Arm64 = 0xAA64 };
enum Kind : u16 { Bits32 = 0x010B, Bits64 = 0x020B };
enum Subsystem : u16 { Native = 1, Window = 2, Console = 3 };

struct DosHeader {
    char mark[2];
    u16 bytes_on_last_page;
    u16 pages;
    padding[54];
    u32 header_at [[comment("Where the header of the program begins")]];
};

struct Directory { u32 address; u32 size; };

struct Header {
    char mark[4];
    Machine machine;
    u16 section_count;
    u32 made_at [[comment("When it was built, in seconds since 1970")]];
    u32 symbols_at;
    u32 symbol_count;
    u16 optional_size;
    u16 flags;
    Kind kind;
    u8 linker_major;
    u8 linker_minor;
    u32 code_size;
    u32 data_size;
    u32 empty_size;
    u32 entry [[comment("Where it begins to run, counted from the base")]];
    u32 code_base;
    if (kind == Kind::Bits32) {
        u32 data_base;
        u32 base [[comment("The address it wants to be loaded at")]];
    } else {
        u64 base [[comment("The address it wants to be loaded at")]];
    }
    u32 section_step;
    u32 file_step;
    u16 system_major;
    u16 system_minor;
    u16 own_major;
    u16 own_minor;
    u16 needs_major;
    u16 needs_minor;
    u32 reserved;
    u32 whole_size;
    u32 headers_size;
    u32 checksum;
    Subsystem subsystem;
    u16 protection;
    if (kind == Kind::Bits32) { u32 stack[2]; u32 heap[2]; } else { u64 stack[2]; u64 heap[2]; }
    u32 loader_flags;
    u32 directory_count;
    Directory directories[directory_count];
};

struct Section {
    char name[8];
    u32 size_in_memory;
    u32 address [[comment("Counted from the base")]];
    u32 size;
    u32 at [[comment("Where its bytes are in the file")]];
    u32 relocations_at;
    u32 lines_at;
    u16 relocation_count;
    u16 line_count;
    u32 flags;
};

DosHeader dos @ 0x00;
Header header @ dos.header_at;
Section sections[header.section_count] @ dos.header_at + 24 + header.optional_size;
