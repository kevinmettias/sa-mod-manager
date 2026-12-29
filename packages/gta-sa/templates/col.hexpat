// The shapes that things bump into: one after the other, each with the name of its model.
#pragma description Collision of models (.col)
#pragma endian little
#pragma magic [ 43 4F 4C ?? ?? ?? 00 00 ] @ 0x00

#include <std/mem.pat>

u8 kind;
u64 begins;
u64 end_of_model;

struct Place {
    float x;
    float y;
    float z;
};

struct Surface {
    u8 material [[comment("What it is made of, a line of surface.dat")]];
    u8 flag;
    u8 brightness;
    u8 light;
};

struct Ball {
    Place center;
    float radius;
    Surface surface;
};

struct Box {
    Place least;
    Place most;
    Surface surface;
};

struct Face {
    u16 a;
    u16 b;
    u16 c;
    u8 material;
    u8 light;
};

struct OldBall {
    float radius;
    Place center;
    Surface surface;
};

struct OldFace {
    u32 a;
    u32 b;
    u32 c;
    Surface surface;
};

// Some files of the game have models whose counts are wrong. What cannot be there is left out.
fn has_room(u64 count, u64 size) {
    return $ + count * size <= end_of_model;
};

struct OldShapes {
    float radius;
    Place center;
    Place least;
    Place most;
    u32 ball_count;
    if (has_room(ball_count, 20)) {
        OldBall balls[ball_count];
        u32 line_count;
        u32 box_count;
        if (has_room(box_count, 28)) {
            Box boxes[box_count];
            u32 corner_count;
            if (has_room(corner_count, 12)) {
                Place corners[corner_count];
                u32 face_count;
                if (has_room(face_count, 16)) {
                    OldFace faces[face_count];
                }
            }
        }
    }
};

struct Shapes {
    Place least;
    Place most;
    Place center;
    float radius;
    u16 ball_count;
    u16 box_count;
    u16 face_count;
    u8 line_count;
    padding[1];
    u32 flags [[comment("2: it has shapes; 8: groups of faces; 16: a shadow")]];
    u32 balls_at [[comment("Counted from the length of the model, 4 bytes after its beginning")]];
    u32 boxes_at;
    u32 lines_at;
    u32 corners_at [[comment("Three s16 for each corner, in steps of 1/128")]];
    u32 faces_at;
    u32 planes_at;
    if (kind >= 0x33) {
        u32 shadow_face_count;
        u32 shadow_corners_at;
        u32 shadow_faces_at;
    }
    if (ball_count > 0) {
        Ball balls[ball_count] @ begins + balls_at;
    }
    if (box_count > 0) {
        Box boxes[box_count] @ begins + boxes_at;
    }
    if (face_count > 0) {
        Face faces[face_count] @ begins + faces_at;
    }
};

struct Model {
    char mark[3];
    u8 version [[comment("L is the first one, then 2, 3 and 4")]];
    begins = $;
    kind = version;
    u32 size;
    end_of_model = $ + size;
    char name[22];
    u16 model;
    if (version == 0x4C) {
        OldShapes shapes;
    } else {
        Shapes shapes;
    }
    $ = end_of_model;
};

// What follows the last model only fills the file up.
Model models[while(!std::mem::eof() && std::mem::read_unsigned($, 3) == 0x4C4F43)] @ 0x00;
