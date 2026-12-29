# GTA IV: the city as it stands

The facts the codec `gta-iv.world` relies on, which reads what stands in Liberty City for the
satellite view of the map. **Observed** means measured read-only on the owner's Steam install
(Complete Edition) on 2026-12-28. Nothing from the game is committed (OD3); tests build
synthetic files in this layout. The archives, the resources and the texture dictionaries are
described in [`gta-iv-save.md`](gta-iv-save.md).

*Observed*: 175,554 things stand in the city and its rooms' surroundings. 112,910 of them are
there by day with a model of their own, of 19,255 models.

All numbers are little-endian. `->` is a number that leads to another place of a resource: its
highest four bits say in which part, 5 for the first and 6 for the second, and the others how
far from its beginning.

## Which files there are

`common/data/gta.dat` is text, `#` begins a comment. `IDE <path>` names a list of models,
`IPL <path>` a list of what stands where, `WATER <path>` the water. In a path `platform:` is
the folder `pc` and `common:` the folder `common`. The lists that end in `.IPL` there are
`.wpl` files in the folder. `common/data/images.txt` names the archives, without their
ending. A file in the folder `update` goes before the one at the same place outside.

## Lists of models, `.ide`

Text in sections: a line with the section's name, the entries, `end`. The parts of an entry
are separated by commas.

| Section | Parts |
|---|---|
| `objs` | name, textures, distance, flags, a number, least corner (3), greatest corner (3), middle (3) and radius of the ball around it, file with several models |
| `tobj` | the same, then the hours |
| `anim`, `tanm` | the same two, with the name of the movement after the textures |
| `txdp` | textures, their parent |

- The model is `<name>.wdr`, or the one with this name in `<file>.wdd` unless that part is `null`.
- The textures are `<textures>.wtd`. What is not in there is in the parent, or in its parent.
- The distance is how far away the game still shows it, in metres.
- The hours have a bit for each hour of the day, the lowest for midnight. *Observed: lit windows
  have 33423487, which is 17 to 24 and 0 to 7.* The map shows noon.

## What stands where, `.wpl`

A header of 17 numbers: the version, 3, and the count of things second. Then 48 bytes for each:

| Offset | Type | Meaning |
|---|---|---|
| 0 | 3 × `f32` | place |
| 12 | 4 × `f32` | turn as x, y, z, w, of the world as the thing sees it: turn the other way |
| 28 | `u32` | hash of the model's name (Jenkins' one-at-a-time, small letters) |
| 32 | `u32` | flags |
| 36 | `i32` | its simple version: a number in the list in the folder, or -1 |

`<name>_stream<number>.wpl` and `<name>_strbig<number>.wpl` in the archives belong to the list
`<name>.wpl` in the folder. *Observed: two lists have other names, `qw_hideworks` and
`shipintro`. They are left out: the story brings what is in them.*

A simple version can have a still simpler one in the same way. *Observed: 5,690 simple versions
have one, and 2,636 have none.* From close by the things without anything that names them are
seen. The picture of the whole city has the simple version that stands directly for them, and
what has none when the game shows it from 150 metres and it reaches three metres from its middle.

## Models, `.wdr` and `.wdd`

Resources of kind 110. A `.wdr` is one model. A `.wdd` has several: `->` to the hashes of their
names at 0x10 and their count (`u16`) at 0x14, and a list of models at 0x18. A **list** is a
`->` to as many `->` as the `u16` behind it says.

| Where | Offset | Type | Meaning |
|---|---|---|---|
| Model | 0x08 | `->` | group of surfaces |
| | 0x40 | 4 × `->` | versions for four distances, the best one first: each a list of meshes |
| Group | 0x04 | `->` | textures of its own, as in a `.wtd`; 0 for none. *Observed: in one of four models* |
| | 0x08 | list | surfaces |
| Surface | 0x09 | `u8` | when it is drawn: 0 solid, 1 seen through, 2 laid on another one, 3 with holes, 4 lit, 5 light added to what is there |
| | 0x14 | `->` | what the program is given, a `->` each |
| | 0x1C | `u32` | how many that are |
| | 0x24 | `->` | what each is, a byte: 0 for a texture |
| | 0x34 | `->` | hashes of their names |
| | 0x48 | `->` | name of the program, as `gta_normal_spec.sps` |
| Mesh | 0x04 | list | pieces |
| | 0x10 | `->` | the surface of each piece, `u16` |
| Piece | 0x0C | `->` | corners |
| | 0x1C | `->` | triangles |
| | 0x2C | `u32` | how many numbers they are, three a triangle |
| Corners | 0x04 | `u16` | count |
| | 0x08 | `->` | the bytes |
| | 0x10 | `->` | what a corner has |
| Triangles | 0x08 | `->` | numbers of corners, `u16` |

- The picture of a surface is the texture given as `TextureSampler`, or `TextureSampler_layer0`
  for ground that mixes several of them. Its name is at 0x14 of the texture.
- What a corner has is a bit for each part, in this order: place (12 bytes), two sets of four
  bytes for what bends, the way it looks (12), a colour (4), a second one (4), up to eight places
  on textures (8 each). The bytes of a corner are the `u16` at 4. *Observed: one set of forms in
  all models, `0x6755555555996996` at 8.*
- The red part of the colour is how much of the sky the corner sees by day. The green part is
  the same for the lights of the night.
- A solid surface can have a texture with a fourth number for each pixel. There it says how much
  the pixel shines, and nothing is seen through it.

## Water, `common\data\water.dat`

Text, a face in each line: four corners of seven numbers, place and movement, row by row, so the
second and the third lie across from each other. Then the kind, which is odd for water that is
seen, and a number more.
