// The texts of the game in one language: tables, each with the keys of its texts. A key is the inverted
// checksum (CRC-32) of the name that scripts use.
#pragma description Texts of the game (.gxt)
#pragma endian little
#pragma magic [ 04 00 08 00 54 41 42 4C ] @ 0x00

#include <std/core.pat>

u32 texts_at;
bool is_first;

struct Key {
    u32 text_at [[comment("Counted from the first text of the table")]];
    u32 checksum [[comment("CRC-32 of the name of the text in capitals, every bit turned round")]];
    char text[] @ texts_at + text_at;
};

struct Table {
    // The first table has no name of its own here.
    if (!is_first) {
        char name_again[8];
    }
    char mark[4];
    u32 keys_size [[comment("8 bytes for each text")]];
    // The texts follow the keys, after a mark and their length.
    texts_at = $ + keys_size + 8;
    Key keys[keys_size / 8];
    char texts_mark[4];
    u32 texts_size [[comment("Each text ends with a zero")]];
};

struct TableEntry {
    char name[8];
    u32 at;
    is_first = std::core::array_index() == 0;
    Table table @ at;
};

struct Texts {
    u16 version;
    u16 bits_of_a_letter;
    char mark[4];
    u32 tables_size [[comment("12 bytes for each table")]];
    TableEntry tables[tables_size / 12];
};

Texts file @ 0x00;
