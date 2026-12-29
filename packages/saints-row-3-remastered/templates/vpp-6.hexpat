// An archive of game files of the Remastered. The list of files, their names and the files themselves each begin at a
// multiple of 4096 bytes.
#pragma description Archive of game files (.vpp_pc, .str2_pc)
#pragma endian little
#pragma magic [ CE 0A 89 51 06 00 00 00 ] @ 0x00

#define SECTOR 4096
#define ROW 48

fn next_sector(u64 at) {
    return (at + SECTOR - 1) / SECTOR * SECTOR;
};

u64 names_at;

struct Entry {
    u64 name_at;
    u64 runtime;
    u64 at [[comment("Counted from the first file, as if nothing was packed")]];
    u64 size;
    u64 packed_size [[comment("All ones when it is not packed")]];
    u64 parent;
    char name[] @ names_at + name_at;
};

struct Archive {
    u32 mark;
    u32 version;
    u8 not_known[0x144];
    u32 flags [[comment("1: its files are packed; 2: they follow each other without room between them")]];
    padding[8];
    u64 count;
    u64 size;
    u64 list_size [[comment("48 bytes for each file")]];
    u64 names_size;
    u64 files_size;
    u64 packed_files_size [[comment("All ones when they are not packed")]];
    // The game before the Remastered has shorter numbers here, which are not known well enough.
    if (count * ROW == list_size) {
        names_at = next_sector(SECTOR + list_size);
        Entry entries[count] @ SECTOR;
    }
};

Archive archive @ 0x00;
