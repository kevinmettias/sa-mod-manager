// A list of textures without their pixels. Those are in the file with the same name and `g` in place of the first letter
// of the ending. Only lists of one texture were seen so far.
#pragma description List of textures (.cvbm_pc, .cpeg_pc)
#pragma endian little
#pragma magic [ 47 45 4B 56 0D 00 00 00 ] @ 0x00

enum Packing : u16 {
    DXT1 = 400, DXT5 = 402, FourBytes = 407
};

struct Texture {
    u64 at [[comment("Where its pixels begin in the file with the pixels")]];
    u16 width;
    u16 height;
    Packing packing;
    u8 not_known[58];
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
