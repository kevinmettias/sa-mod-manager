# Saints Row: The Third: the city as it stands

What stands where in Steelport, and its shapes and textures, for the satellite view of the
map. **Observed** means measured read-only on the owner's Steam install of Saints Row: The
Third Remastered on 2026-12-28 and 29. Nothing from the game is committed (OD3); tests build
synthetic files in these layouts. The archives are described in
[saints-row-3-packfiles.md](saints-row-3-packfiles.md), zones and their objects in
[saints-row-3-city.md](saints-row-3-city.md).

All numbers are little-endian.

## Where it is

| In `cache\` | What is taken from it |
|---|---|
| `sr3_city_0.vpp_pc`, container `awld_compact.str2_pc` | the city as it is seen from afar: for each square the zones `sr3_city~s<number>~al` with its ground and `sr3_city~f<number>~al` with its buildings, and the coarsest version (`~l2`) of 457 models |
| the same, `sr3_city_awld.cpeg_pc` and `.gpeg_pc` | the textures for it |
| `sr3_city_1.vpp_pc`, containers `<number>.str2_pc` | the zones `sr3_city~s<number>` with the ground in parts and `~f<number>` with what stands on it, 468 each, the models of the square as `~l1` and their textures |
| the same, containers `<number>h<part>.str2_pc` | the models with all detail, without an ending in `~`, and their textures |

Eight squares (1208, 1307 to 1309, 1407 to 1409 and 2003) have their containers in
`sr3_city_0.vpp_pc` instead.

The number has two digits for the column and two for the row of the square. A name with a
`^word` is the same square after something happened in the story (`^nuke1`, `^burn`); one with
`!` or `$` is a room or a place of a mission. None of these is taken.

## What stands where, section `0x2233` of a zone (`.czn_pc`)

| Offset | Type | Meaning |
|---|---|---|
| 0x00 | `u32` | count of things |
| 0x08 | `u32` | bytes of the names |
| 0x10 | | the names, each up to a zero |
| next multiple of 16 | 16 bytes each | where in the names the thing's own is, `u32`, and zeros |
| after them | 176 bytes each | the things |

| Offset in a thing | Type | Meaning |
|---|---|---|
| 0x00 | `u64` | handle. Its upper half is the same for all things of one model |
| 0x10 | `u32` | where its own name begins |
| 0x18 | 3 × `f32` | x, height, z |
| 0x24 | 4 × `f32` | turn as x, y, z, w |

The names of the models a zone uses are in its `.czh_pc` file from 0x20 on, and their length is
the `u32` at 4. Behind them its head begins with `SR3Z`: 0x10 on are x, height and z of the middle
of the zone, and 0x58 on a row of 14 bytes for each thing, in the order of the things: three `i16`,
the place from that middle in 64ths, two `u16` zero, one not understood, and where the name of its
model begins (`u16`). *Verified*: all 93,228 things of the 468 zones have the same place in both
files, and all 1,320 models they name are there. A model
`house_15.lmeshx` is in the files `house_15<version>.clmesh_pc` and `.glmesh_pc`.

## The ground, section `0x2237` of a zone `~s`

Streets, crossings, pavements, grass and cliffs. The whole square is two parts in a zone `~al`
(`AL mesh 1/1` and `AL mesh uniq 1/1`), and some hundred in the others.

| Offset | Meaning |
|---|---|
| 0x00 | `u32` count of parts, 0 for a square without ground |
| 0x08 | `u32` count of materials |
| 0x10 | `u32` bytes of the names of the parts |
| 0x18 | the names, each up to a zero |
| next multiple of 16 | 16 bytes for each part |
| after them | `u32` bytes of the names of the textures, and these |
| next multiple of 16 | 8 bytes zero for each material |
| next multiple of 16 | the materials |
| after them | 8 bytes zero for each part |
| next multiple of 16 | for each part 8 bytes zero, the count of its materials (`u32`), 4 bytes zero, the numbers of these (`u32`), filled up to 16 |
| after them | for each part a thing of 176 bytes with its place and turn, as in section `0x2233` |
| after them | the heads of the parts, whose bytes are in the `.gzn_pc` file |

The sea is at height 0: the squares without land are one flat part there. *Verified*: this fits all 468 zones `~s…~al` and 49 of 49 others to the last byte.

## The square as one model, section `0x2252` of a zone `~al`

The buildings of the square, simplified and joined. 117 of the 468 squares have one, and it
gives the whole city from the airport to the star fort. *Observed*, painted corner by corner.

| Offset | Type | Meaning |
|---|---|---|
| 0x08 | 3 × `f32` | the place that everything in it is counted from |
| 0x20 | | the model, built as in a file `.clmesh_pc`; its corners and triangles are the file `.gzn_pc` |

## Models (`.clmesh_pc`, `.glmesh_pc`)

The first file has the names of the textures from 0x20 on, their length is the `u32` at 4.
After them come the model's ball and box, the materials and the parts. The second file begins
with the sum of the first part, and the head of that part is where 9 and this sum stand in the
first file. Behind the bytes of the part the next one begins. *Verified*: this accounts for all
bytes of all 117 squares.

| Offset in a part | Type | Meaning |
|---|---|---|
| 0x00 | `u32` | 9 |
| 0x04 | `u32` | a sum, the same as at the beginning of the part's bytes in the other file |
| 0x08 | `u32` | bytes of this head |
| 0x10 | `u32` | bytes of the part in the other file. The parts lie there one after the other |
| 0x20 | `u32` | 1 |
| 0x24 | `u32` | count of groups of pieces, 1 or 2. The second one is all of the first once more, coarser, for farther away |
| 0x28 | `u32` | where the groups are, from the head |
| 0x30 | `u32` | count of kinds of corners |
| 0x38 | `u32` | where they are, 0x90 |
| 0x40 | `u32` | count of numbers of corners |
| 0x48 | `u32` | where they are in the part's bytes, 0x40 |
| 0x50 | `u16` | bytes of each of them, 2 or 4 |
| 0x52 | `u16` | count of pieces, of all groups together |

A kind of corners has 24 bytes: `u32` count, `u8` bytes of a corner, `u8` form, `u16` count of
places on textures, 8 bytes zero, `u32` where they are in the part's bytes, `u32` zero.

| Form | What a corner has, in this order |
|---|---|
| 0x00 | place 3 × `f32`, look (4 bytes), places on textures |
| 0x02 | place, look, a second direction (4 bytes), places on textures |
| 0x04 | place, places on textures |
| 0x19 | place, look, a colour (4 bytes), 4 bytes more: only in the squares `~al` |

A place on a texture is two `i16`, 1024 for once across the texture.

A group has 48 bytes: the count of its pieces (`u32`) and a box (6 × `f32`). Behind the last
group the pieces of all groups follow, 20 bytes each: `u16` material, `u16` kind of corners, `u32` first number, `u32` count of
numbers, `u32` least and greatest corner. The numbers of a piece are a strip: each corner
makes a triangle with the two before it, every second one the other way round, and one with
the same corner twice is none.

The material of a piece is a place in the part's own list. That list stands before the head:
its length, 0, then a `u32` each. `0xFFFFFFFF` is no material.

## Materials

Their count (`u32`) stands 0x10 before the names of the textures of a square. A material:

| Offset | Type | Meaning |
|---|---|---|
| 0x00 | `u32` | its bytes, to the next one |
| 0x08 | `u32` | hash of the program that draws it |
| 0x10 | `u32` | where the textures are, 0x40 |
| 0x14 | `u8` | count of textures |

Its byte at 0x16 is the count of its values. Behind the textures, on a multiple of 16, are the
hashes of these, `u32` each, and behind them, on a multiple of 16, the values, four `f32` each.
`0x03E0B860` is the colour of the surface.

A texture there has 12 bytes: `u32` where its name begins, one before it; `u32` hash of what
it is for; `u32` its place. *Observed*: `0x69B48F91` is the picture, `0x2808EB90` the bumps
(`_n`), `0xE8A48838` the shine (`_arm`).

A surface with the picture `wave_killer.tga` lies on the water of some bays and tells the game to
keep it calm there. It is not seen in the game, so the reader leaves it out.

## Textures

`.cvbm_pc`, `.cvbl_pc` and `sr3_city_awld.cpeg_pc` are the texture header of version 13
([saints-row-3-packfiles.md](saints-row-3-packfiles.md)) with one texture or many: from 0x18 on 72
bytes for each, then their names, each up to a zero.

| Offset | Type | Meaning |
|---|---|---|
| 0x00 | `u64` | where its pixels are in the other file |
| 0x08, 0x0A | `u16` | width and height |
| 0x0C | `u16` | form |
| 0x23 | `u8` | count of sizes |
| 0x24 | `u32` | bytes of all sizes |

*Observed*: 1,551 textures in `sr3_city_awld`. All that are the picture of the ground have the form
400 or 402, DXT1 and DXT5. The ground from afar uses 63 pictures, and 62 of them are in there; the
other one is `white.tga`.

## Open questions

1. What the second part of the ground of a square is for (`AL mesh uniq 1/1`).
2. What the four bytes behind a colour say. The colour is red, green, blue: the roofs and the
   fort come out in the colours the game has.
