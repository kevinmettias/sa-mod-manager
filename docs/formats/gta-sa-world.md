# GTA San Andreas: the world

The facts the codec `gta-sa.world` relies on, which reads what stands in the world for the
satellite view of the map. **Observed** means measured read-only on the owner's Steam
install on 2026-12-27 and 28. Nothing from the game is committed (OD3); tests build
synthetic files in this layout. The archive and the texture dictionaries are described in
[`gta-sa-radar-map.md`](gta-sa-radar-map.md).

*Observed*: 11,130 models are used outside, and 38,866 things stand there by day.

## Which lists there are, `data\gta.dat`

Text, one entry a line, `#` begins a comment. `IDE <path>` names a list of models and
`IPL <path>` a list of what stands where. Paths are from the game's folder.

## Lists of models, `.ide`

Text in sections: a line with the section's name, the entries, `end`. The parts of an
entry are separated by commas. Three sections have things of the world:

| Section | Parts |
|---|---|
| `objs` | number, model, textures, distance, flags |
| `tobj` | the same, then the hour it comes and the hour it goes |
| `anim` | number, model, textures, animation, distance, flags |

- The model is `<model>.dff` and the textures are `<textures>.txd` in the archive.
- Flag `0x08` marks light that is added to what is behind it, as around a lamp.
- A `tobj` that comes at 20 and goes at 6 is there at night. The map shows noon.

## What stands where, `.ipl`

**Text.** Section `inst`, eleven parts a line: number of the model, its name, interior,
x, y, z, the turn as x, y, z, w, and the far version. The other sections are not needed.

**In the archive.** `<name of the text list>_stream<number>.ipl` belongs to the text list
of that name. Little-endian. *Observed: all 164 begin with `bnry`. Five others have no
`_stream` in their name: the story brings what is in them, so they are left out.*

| Offset | Type | Meaning |
|---|---|---|
| `0x00` | 4 bytes | `bnry` |
| `0x04` | `u32` | how many things there are |
| `0x1C` | `u32` | where they begin |

Each has 40 bytes: x, y, z as `f32`; the turn x, y, z, w as `f32`; the model as `u32`; the
interior as `i32`; the far version as `i32`.

- The lowest byte of the interior says where the thing is: `0` outside, `13` outside and in
  every building. The higher bytes say more about the thing.
- The turn is that of the world around the thing, so it is applied the other way around.
- The far version is the place of another thing in the **text** list, counted from 0, or
  `-1`. It is a simple shape that the game shows from afar in place of the thing. Some
  buildings have a roof only in the far version, because nobody sees the other one from
  above, so the painter uses it where nothing else is.

## Models, `.dff`

RenderWare sections: kind, length without these 12 bytes, and a stamp with the version, three
`u32`s. *Observed: version 3.6.0.3 (`0x1803FFFF`) in all 12,964. Eleven have a section `0x2B`
before the clump, which says how textures move.*

```text
0x10 clump
  0x01 structure
  0x0E list of parts: 0x01, then for each part 0x03 with 0x0253F2FE, its name
  0x1A list of shapes: 0x01 with their number, then for each
    0x0F shape
      0x01 structure (below)
      0x08 list of materials: 0x01 with their number and one i32 each, then the 0x07
  0x14 what belongs together: 0x01 with the part, the shape and two more numbers
```

The structure of a shape:

| Part | When |
|---|---|
| `u32` format, `u32` faces, `u32` corners, `u32` kinds of movement | always |
| three `f32` | before version 3.4 |
| red, green, blue, solid for each corner | format has `0x08` |
| two `f32` for each corner and each texture | bits 16 to 23 of the format say how many; if 0, `0x80` means two and `0x04` one |
| four `u16` for each face: second corner, first corner, material, third corner | always |
| the ball around it: x, y, z, reach as `f32` | always |
| two `u32`: whether places and directions follow | always |
| three `f32` for each corner: its place | if so |

- Format bit `0x01000000` is a shape in the form of one console. There is none on the PC.
- The light on the corners is part of the picture: the game adds only little to it by day.
- A material's `i32` is `-1` for one that follows, or the number of an earlier one that is
  used again. A `0x07` has in its `0x01` the colour from byte 4 on, and in `0x06` the name
  of its texture as the first `0x02`.
- A part with `_dam` in its name only shows once the thing is broken.

## Water, `data\water.dat`

Text. After the line `processed`, each line is a face of three or four corners with seven
numbers each: x, y, z, and four about how the water moves. One more number follows; it is
odd for water that is seen. *Observed: 604 triangles after the faces of four are cut in two.*
