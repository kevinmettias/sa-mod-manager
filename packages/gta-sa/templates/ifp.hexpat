// Animations: for each one the bones that move, and for each bone where it is at which time.
#pragma description Animations (.ifp, ANP3)
#pragma endian little
#pragma magic [ 41 4E 50 33 ] @ 0x00

struct Bone {
    char name[24];
    u32 kind [[comment("3 turns, 4 turns and moves")]];
    u32 frame_count;
    s32 bone;
    if (kind == 4) {
        s16 frames[frame_count * 8] [[comment("Eight for each time: how it is turned (x, y, z, w in steps of 1/4096), the time (1/60 of a second), and where it is (x, y, z in steps of 1/1024)")]];
    } else {
        s16 frames[frame_count * 5] [[comment("Five for each time: how it is turned (x, y, z, w in steps of 1/4096), and the time (1/60 of a second)")]];
    }
};

struct Animation {
    char name[24];
    u32 bone_count;
    u32 frames_size;
    u32 is_packed;
    Bone bones[bone_count];
};

struct Pack {
    char mark[4];
    u32 size;
    char name[24];
    u32 count;
    Animation animations[count];
};

Pack pack @ 0x00;
