# GTA San Andreas radar map tiles and marks

The facts the codecs `gta-sa.radar-tiles` and `gta-sa.map-icons` rely on.
**Observed** means measured read-only on the owner's Steam install, the tiles on
2026-12-23 and the marks on 2026-12-27. Nothing from the game is committed (OD3);
tests build synthetic files in this layout.

## The archive, `models\gta3.img`

Little-endian. *Observed.*

- `VER2`, then a `u32` entry count, then 32 bytes per entry: `u32` first sector,
  `u16` size in sectors, `u16` `0`, and a NUL-terminated name of up to 24 bytes.
  A sector is 2,048 bytes.
- The map is the 144 entries `radar00.txd` to `radar143.txd`: `radar`, the tile
  number with at least two digits, `.txd`. Other entries have `radar` in their
  names too, such as `a51_radarroom.dff`, so a name search is not enough.

## A tile

A RenderWare texture dictionary. Every section starts with three `u32`s: type,
size without these 12 bytes, and library version (`0x1803FFFF`). *Observed: all
144 tiles have the same shape.*

1. Section `0x16`, the dictionary.
2. In it, section `0x01` with a `u16` texture count, `1`, and a `u16`.
3. Section `0x15`, the native texture, and in it section `0x01` with:

| Offset | Type | Meaning | Value in all 144 |
|---|---|---|---|
| `0` | `u32` | platform | `9`, Direct3D 9 |
| `4` | `u32` | filter and addressing | `0x1101` |
| `8` | `char[32]` | texture name | the entry's name without `.txd` |
| `40` | `char[32]` | mask name | empty |
| `72` | `u32` | raster format | `0x200` |
| `76` | `char[4]` | compression | `DXT1` |
| `80`, `82` | `u16` | width, height | `128`, `128` |
| `84` | `u8` × 4 | depth, mip levels, raster type, flags | `16`, `1`, `4`, `8` |
| `88` | `u32` | size of the first level | `8192` |
| `92` | bytes | the pixels | |

## How the tiles join

Tile 0 is the north-west corner. The numbers run east, then south, in 12 columns
and 12 rows, which gives 1536 × 1536 pixels. *Verified on the pixels: the mean
colour difference across a seam is 8.5 between tiles `k` and `k + 1` and 10.6
between `k` and `k + 12`, and about 65 when the two are swapped.*

## The marks of the map, `models\hud.txd`

A texture dictionary as above, with 69 textures. The 62 whose name begins with
`radar_` are the marks: 16 × 16 pixels, one level, 58 in `DXT1` and 4 in `DXT3`.
In `DXT1` a colour of a block can be transparent. `radar_centre` is the player and
`radar_north` the letter at the edge. A mod that draws them larger replaces the
file, and may use four plain bytes a pixel (Direct3D format 21 or 22), blue first.
*Observed; the plain formats from the Direct3D 9 numbers.*

Which mark is whose is in the main script, `data\script\main.scm`: it makes the
marks of the missions, the schools, the gyms and the shops with the number of the
mark, and those numbers are in the order of the game's table of names. *Observed
for everything `packages/gta-sa/world-map.toml` does not call a guess.* The game
marks no tags, snapshots, horseshoes, oysters or stunt jumps on its map.
