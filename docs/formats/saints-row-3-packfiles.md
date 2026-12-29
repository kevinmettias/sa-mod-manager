# Saints Row: The Third packfiles and the pause-map texture

The facts the `saints-row-3-saves.vbm-pc` codec relies on. **Observed** means measured
read-only on the owner's Steam install of Saints Row: The Third Remastered on
2026-12-23. Nothing from the game is committed (OD3); tests build synthetic files
in these layouts.

Companion pages: [saints-row-2-packfiles.md](saints-row-2-packfiles.md) (the
version 4 archives and the older texture header),
[saints-row-3-city.md](saints-row-3-city.md) (what the picture lies over, and where
everything is) and
[saints-row-3-save.md](saints-row-3-save.md) (the save file).

## Where the map is

| Game | Archive | Entry |
|---|---|---|
| Saints Row: The Third | `packfiles\pc\cache\interface.vpp_pc` | `ui_map_world_city.cvbm_pc` and `.gvbm_pc` |
| Remastered | `cache\interface.vpp_pc` | the same two files inside the entry `ui_map_world_city.str2_pc`, which is an archive itself |

The Remastered row is observed. ORIGINALROW

## `.vpp_pc` version 6, the Remastered's 64-bit layout

Both layouts carry magic `0x51890ACE` and version `6`. The Remastered's has
`u64` fields, little-endian, at these places. The codec tells the two apart by
the index size: here it equals the entry count × 48.

| Offset | Meaning | Confidence |
|---|---|---|
| `0x000` | magic, `u32` | observed, `interface.vpp_pc` and the 981 archives inside it |
| `0x004` | version, `u32`, `6` | observed, same |
| `0x14C` | flags, `u32`: `0` in `interface.vpp_pc`, `0x4803` in every archive inside it | values observed; meaning unknown |
| `0x158` | entry count | observed: index size = count × 48 in all 982 |
| `0x160` | archive size | observed: equals the real size in all 982 |
| `0x168` | index size in bytes | observed |
| `0x170` | names size in bytes | observed |
| `0x178` | data size, unpacked | observed: the sum of the entry sizes in the 850 nested archives that hold entries; the other 131 hold none and still state about 7.9 MB, not explained |
| `0x180` | data size, packed; all ones when nothing is compressed | observed: ends exactly at the end of the file in all 981 |

Sections: the index starts at `0x1000`. Names and data follow, and each starts at
the next multiple of `0x1000` after the section before it. *Observed in all 982.*

An index row is 48 bytes, six `u64`s:

1. name offset into the names section; names are NUL-terminated ASCII with their
   extension;
2. `0`;
3. data offset from the data start, counted in unpacked bytes;
4. size, unpacked;
5. packed size, all ones when the entry is not compressed;
6. `0`.

*Observed on every row of `interface.vpp_pc` (1,041) and of the archives inside
it (2,645).*

### Compressed entries

*Observed on all 2,645 entries of the 981 archives inside `interface.vpp_pc`.*

- Packed entries are stored one after another in index order, with no padding when the
  flags have the bit `0x2`. Without it, as in `misc.vpp_pc` and `misc_tables.vpp_pc` (flags
  `0x4801`), each one starts at the next multiple of 4,096 bytes
  in the Remastered, and of 2,048 bytes in the original, which packs with zlib.
  The offset in the row does not say where they are.
- An entry of such an archive can be stored as it is: its packed size is all ones, and it
  takes its own size in the row. *Observed* on empty files, in 87 of the 363 containers of
  the city and the expansions.
- Each one is a 16-byte header, then one LZ4 block:

  | Offset | Meaning |
  |---|---|
  | `0x0` | `u32` `0x0FEEDBEE` |
  | `0x4` | `u32` `0x00BADBEE` |
  | `0x8` | `u32` packed size, without this header |
  | `0xC` | `u32` unpacked size, equal to the size in the row |

- An entry of more than 32 MiB is several such blocks, each with its header, one right behind
  the other. All but the last unpack to 32 MiB. *Observed* on the one entry of the city that is
  so large, `sr3_city_awld.gpeg_pc`: ten blocks for 319,301,008 bytes.
- The block is the plain LZ4 block format, no frame. *Verified: the map's two
  entries unpack to exactly their stated sizes, 118 and 4,194,304 bytes.*

### The original's 32-bit layout

The same fields with `u32` in place of `u64`: flags at `0x14C`, the entry count at `0x154`, then the archive size, the
index size, the names size, the data size unpacked and packed. Sections start at multiples of `0x800`, the index at
`0x800`. A row has 24 bytes: name offset, 0, data offset in unpacked bytes, size, packed size or all ones, 0.

- With the bit `0x2` in the flags, as in every container (`0x4803`), the data is **one zlib stream** over all files. The
  packed size of a file is its part of the stream, up to a place where the stream can be cut, but it can only be unpacked
  from the start. So `original.rs` goes through a stream once for all files that are wanted of it.
- Without that bit, as in `misc.vpp_pc` and `misc_tables.vpp_pc` (`0x4801`), each file is a zlib stream of its own and starts
  at a multiple of `0x800`.
- The large archives (`sr3_city_0.vpp_pc`, `interface.vpp_pc`) have the flags 0 and pack nothing themselves.

*Observed on the owner's Steam install on 2026-12-29: 311,559 files of the city, the expansions and the two archives above,
and 311,338 of them are packed. All unpack to the size in their row.*

## The texture header, `.cvbm_pc`

GEKV version 13, `0x76` bytes for one texture.

| Offset | Meaning | Confidence |
|---|---|---|
| `0x00` | `GEKV` | observed |
| `0x04` | `u32` version, `13` | observed, all 691 |
| `0x08` | `u32` header size | observed: equals the file size in all 691 (118 for the map) |
| `0x0C` | `u32` size of the `.gvbm_pc` file | observed, all 691 |
| `0x10` | `u16` bitmap count | `1` in all 691; meaning inferred |
| `0x20`, `0x22` | `u16` width and height | verified on the picture |
| `0x24` | `u16` pixel format | see below |

Pixel formats seen in the 691 texture headers inside `interface.vpp_pc`:

| Number | Textures | Meaning | Confidence |
|---|---|---|---|
| `400` | 0 | DXT1 | verified in Saints Row 2; assumed the same here |
| `402` | 230 | DXT5 | verified: 16 bytes per 4 × 4 block in all 230, and the map decodes to the city |
| `407` | 382 | not decoded | 4 bytes per pixel in 297; the other 85 are not |
| `410`, `413` | 2, 77 | not decoded | 16 bytes per 4 × 4 block |

The map is 2048 × 2048 in format `402`, fully opaque: all 262,144 alpha blocks are
`FF FF 00 00 00 00 00 00`. *Observed.* The picture the module decodes is equal
byte for byte to the one an independent decoder makes from the same file.

## Open questions

1. Whether the Remastered loads loose or patched copies of these files before the
   archive.
