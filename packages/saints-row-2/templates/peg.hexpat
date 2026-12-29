// A list of textures. Their pixels are in the file with the same name and `g_` before the ending.
#pragma description List of textures (.peg_pc)
#pragma endian little
#pragma magic [ 47 45 4B 56 0A 00 00 00 ] @ 0x00

enum Packing : u16 {
    DXT1 = 400, DXT3 = 401, DXT5 = 402, BlueGreenRedClear = 407
};

struct Texture {
    u32 at [[comment("Where its pixels begin in the file with the pixels")]];
    u16 width;
    u16 height;
    Packing packing;
    u8 not_known[38];
};

struct Name {
    char name[];
};

struct List {
    char mark[4];
    u32 version;
    u32 size;
    u32 pixels_size [[comment("How long the file with the pixels is")]];
    u16 count;
    u8 not_known[6];
    Texture textures[count];
    Name names[count] [[comment("In the order of the textures")]];
};

List list @ 0x00;
