// An archive of game files: a list of names, and where each file is, counted in sectors of 2048 bytes.
#pragma description Archive of models and textures (.img, VER2)
#pragma endian little
#pragma magic [ 56 45 52 32 ] @ 0x00

#define SECTOR 2048

struct Entry {
    u32 at_sector [[comment("Where the file begins, times 2048")]];
    u16 sectors [[comment("How long it is, times 2048")]];
    u16 sectors_in_archive;
    char name[24];
};

struct Archive {
    char mark[4];
    u32 count;
    Entry entries[count];
};

Archive archive @ 0x00;
