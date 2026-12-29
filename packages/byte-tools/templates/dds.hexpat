// A texture as graphics cards take it: its size, how its pixels are packed, and the pixels.
#pragma description Texture (.dds)
#pragma endian little
#pragma magic [ 44 44 53 20 7C 00 00 00 ] @ 0x00

#include <std/mem.pat>

struct PixelKind {
    u32 size;
    u32 flags [[comment("1: some pixels can be seen through; 4: packed, see packing; 64: plain colours")]];
    char packing[4] [[comment("DXT1, DXT3, DXT5 and so on; DX10 when newer facts follow")]];
    u32 bits_of_a_pixel;
    u32 red_bits;
    u32 green_bits;
    u32 blue_bits;
    u32 clear_bits;
};

struct NewerFacts {
    u32 format [[comment("DXGI: 71 to 73 BC1, 74 to 76 BC2, 77 to 79 BC3, 80 and 81 BC4, 83 and 84 BC5, 95 and 96 BC6, 98 and 99 BC7")]];
    u32 dimensions [[comment("3 is a flat picture")]];
    u32 flags [[comment("4 when it is a cube")]];
    u32 count;
    u32 clear_kind;
};

struct Texture {
    char mark[4];
    u32 head_size;
    u32 flags;
    u32 height;
    u32 width;
    u32 first_size [[comment("Bytes of the largest size of it, or of one of its rows")]];
    u32 depth;
    u32 levels [[comment("How many sizes of it there are, each half as large as the one before")]];
    padding[44];
    PixelKind pixel;
    u32 kind;
    u32 cube [[comment("Which sides of a cube there are")]];
    padding[12];
    if (pixel.packing == "DX10") {
        NewerFacts newer;
    }
    u8 pixels[std::mem::size() - $];
};

Texture texture @ 0x00;
