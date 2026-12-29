// A model, a texture or another file of the game, packed as a whole. `hex survey` finds the packed part, and
// `hex unpack` takes it out.
#pragma description Packed model or textures (.wtd, .wdr, .wdd, .wft, .wbn)
#pragma endian little
#pragma magic [ 52 53 43 05 ] @ 0x00

#include <std/mem.pat>

enum Kind : u32 {
    PathsOrAnimations = 1, Textures = 8, Collision = 32, Models = 110, ModelsInParts = 112
};

fn unpacked_size(u32 count, u32 step) {
    return count << (step + 8);
};

struct Resource {
    char mark[4];
    Kind kind;
    u32 sizes [[comment("How large it is once it is unpacked: 11 bits a count and 4 bits its step, first of the structures, then of the pixels and corners")]];
    u8 packed[std::mem::size() - $] [[comment("As in a .zip, with the two bytes of zlib before it")]];
};

Resource resource @ 0x00;
u32 structures_size = unpacked_size(resource.sizes & 0x7FF, (resource.sizes >> 11) & 0xF);
u32 pixels_size = unpacked_size((resource.sizes >> 15) & 0x7FF, (resource.sizes >> 26) & 0xF);
std::print("Unpacked: {} bytes of structures, {} bytes of pixels and corners", structures_size, pixels_size);
