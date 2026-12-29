// The texts of the game in one language. A text is found by the checksum of its name, whose remainder says which list
// it is in.
#pragma description Texts of the game (.le_strings)
#pragma endian little
#pragma magic [ 73 7F 4C A8 01 00 ] @ 0x00

struct Text {
    be u32 checksum [[comment("Of the name that the game uses for the text")]];
    be char16 text[];
};

struct TextPlace {
    u32 at;
    Text text @ at;
};

struct TextList {
    u32 count;
    u32 at;
    if (count > 0) {
        TextPlace texts[count] @ at;
    }
};

struct Texts {
    u32 mark;
    u16 version;
    u16 list_count;
    u32 text_count;
    TextList lists[list_count];
};

Texts file @ 0x00;
