// A model, a texture or another file of the RenderWare engine: parts that lie in each other, each with
// its kind, its length and the version it was written with.
#pragma description Model or textures of RenderWare (.dff, .txd)
#pragma endian little
#pragma magic [ ?? 00 00 00 ?? ?? ?? ?? ?? ?? ?? 18 ] @ 0x00

#include <std/mem.pat>
#include <std/string.pat>

enum Part : u32 {
    Data = 0x01, Text = 0x02, Extension = 0x03, Texture = 0x06, Material = 0x07, MaterialList = 0x08,
    FrameList = 0x0E, Geometry = 0x0F, Clump = 0x10, Light = 0x12, Atomic = 0x14, TextureNative = 0x15,
    TextureDictionary = 0x16, GeometryList = 0x1A, Skin = 0x0116, Animation = 0x011E, MaterialEffects = 0x0120,
    MeshList = 0x050E, Collision = 0x0253F2FA, NodeName = 0x0253F2FE, Reflection = 0x0253F2FC,
    Specular = 0x0253F2F6, Effects2d = 0x0253F2F8, Breakable = 0x0253F2FD, NightColours = 0x0253F2F9
};

fn holds_parts(Part part) {
    return part == Part::Extension || part == Part::Texture || part == Part::Material || part == Part::MaterialList
        || part == Part::FrameList || part == Part::Geometry || part == Part::Clump || part == Part::Atomic
        || part == Part::TextureDictionary || part == Part::GeometryList;
};

// What a texture is, before its pixels.
struct TextureData {
    Part part;
    u32 size;
    u32 version;
    u64 end = $ + size;
    u32 platform [[comment("8 and 9 are a PC, for Direct3D 8 and 9")]];
    u32 filter;
    char name[32];
    char alpha_name[32];
    u32 format;
    char compression[4] [[comment("DXT1, DXT3 or DXT5; something else when the pixels are not packed")]];
    u16 width;
    u16 height;
    u8 depth [[comment("Bits of a pixel")]];
    u8 levels [[comment("How many sizes of it there are, each half as large as the one before")]];
    u8 kind;
    u8 flags;
    u8 pixels[end - $];
};

struct Chunk {
    Part part;
    u32 size;
    u32 version;
    u64 end = $ + size;
    if (part == Part::TextureNative) {
        TextureData texture;
        Chunk parts[while($ < end)];
    } else if (holds_parts(part)) {
        Chunk parts[while($ < end)];
    } else if (part == Part::Text || part == Part::NodeName) {
        char text[size];
    } else if (size > 0) {
        u8 data[size];
    }
} [[name(std::string::substr(std::format("{}", part), 6, 40))]];

Chunk file @ 0x00;
