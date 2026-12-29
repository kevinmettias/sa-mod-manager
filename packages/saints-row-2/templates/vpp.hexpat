// An archive of game files. The list of files, their names, their endings and the files themselves each begin at a
// multiple of 2048 bytes.
#pragma description Archive of game files (.vpp_pc)
#pragma endian little
#pragma magic [ CE 0A 89 51 04 00 00 00 ] @ 0x00

#define SECTOR 2048

fn next_sector(u64 at) {
    return (at + SECTOR - 1) / SECTOR * SECTOR;
};

u64 names_at;
u64 endings_at;

struct Entry {
    u32 name_at;
    u32 ending_at;
    u32 runtime;
    u32 at [[comment("Counted from the first file")]];
    u32 size;
    u32 packed_size [[comment("All ones when it is not packed")]];
    u32 parent;
    char name[] @ names_at + name_at;
    char ending[] @ endings_at + ending_at;
};

struct Archive {
    u32 mark;
    u32 version;
    char short_name[65];
    char path[256];
    padding[3];
    u32 flags [[comment("2 when its files are packed together")]];
    u32 sector;
    u32 count;
    u32 size;
    u32 list_size [[comment("28 bytes for each file")]];
    u32 names_size;
    u32 endings_size;
    u32 files_size;
    u32 packed_files_size [[comment("All ones when they are not packed")]];
    names_at = next_sector(SECTOR + list_size);
    endings_at = next_sector(names_at + names_size);
    u64 files_at = next_sector(endings_at + endings_size);
    Entry entries[count] @ SECTOR;
};

Archive archive @ 0x00;
