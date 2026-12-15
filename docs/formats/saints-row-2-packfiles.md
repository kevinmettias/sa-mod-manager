# Saints Row 2 PC packfiles, the pause-map texture and the CD file

The facts the Saints Row 2 codecs (`src/adapter_codecs/saints_row_2/`) rely on.
Every fact carries its confidence and source. **Observed** means measured
read-only on the owner's Steam install on 2026-12-15, across all 18 `.vpp_pc`
archives in the game folder and the `full` environment. Nothing from the game is
committed (OD3); tests build synthetic files in these real layouts.

Companion page: [saints-row-2-save.md](saints-row-2-save.md) (the save file).

## Where the files are

- The 18 archives (`anims`, `audio`, `chunks1`–`chunks4`, `city_load`, `common`,
  `cutscenes`, `hmaps`, `meshes`, `music1`–`music4`, `patch`, `pegs`,
  `textures`) are in the game folder itself. There is no `packfiles\pc`
  folder. *Observed.*
- In a managed profile the game runs from the profile's environment,
  `<game>\.sa-mod-manager\deployments\<profile>\root`; that tree, not the Steam
  folder, holds the effective files. *Manager layout.*
- Effective-file precedence, highest first:
  1. a loose file under `Mods\`, which Juiced loads when `loose.txt` is
     present. *Documented (Juiced 9.3 loose-file loading); in-game effect of a
     file at the `Mods\` top level not yet confirmed.*
  2. `patch.vpp_pc`. *Documented (Gentlemen of the Row installs by replacing
     it).*
  3. the base archives. *Observed.*
- `cds_sr2_city.cts` on this install. *Observed.*
  - Steam folder (vanilla): only in `common.vpp_pc`, 12,437 bytes.
  - `full` environment: in `common.vpp_pc` (12,437 bytes), in Gentlemen of the
    Row's `patch.vpp_pc` (12,436 bytes, the moved CDs), and loose as
    `Mods\cds_sr2_city.cts` (sha256 `fd321f9e…`, GotR's `cd_locations_original`
    file). The effective file there is the loose one.

## `.vpp_pc` version 4

All values are little-endian `u32`.

| Offset | Meaning | Confidence |
|---|---|---|
| `0x000` | magic `0x51890ACE` (bytes `CE 0A 89 51`) | observed, all 18 |
| `0x004` | version, `4` | observed, all 18 |
| `0x14C` | flags; `0` and `2` seen | values observed; meaning inferred (`2` = condensed) |
| `0x154` | entry count | observed: index size = count × 28 in all 18 |
| `0x158` | archive size | observed: equals the file size in all 18 |
| `0x15C` | index size in bytes | observed |
| `0x160` | names size in bytes | observed |
| `0x164` | extensions size in bytes | observed |
| `0x168` | data size in bytes | observed |
| `0x16C` | compressed data size; `0xFFFFFFFF` when not compressed | `0xFFFFFFFF` in all 18 observed; meaning inferred |

Sections: the index starts at `0x800`. Names, extensions and data follow, and
each starts at the next multiple of `0x800` after the section before it. The
data start plus the data size, or that size rounded up to `0x800`, equals the
file size in all 18. *Observed.*

An index entry is 28 bytes, seven `u32`s:

1. name offset into the names section;
2. extension offset into the extensions section;
3. `0`;
4. data offset from the data start;
5. size;
6. compressed size (`0xFFFFFFFF`);
7. `0`.

*Observed on the `ui_map_world_city` and `pause_map` entries. Fields 3 and 7
are inferred to be runtime-only.*

Names and extensions are NUL-terminated ASCII, stored apart: an entry is
`ui_map_world_city` plus `peg_pc`. *Observed.*

No compressed archive was seen. Compressed entries are undocumented here.

## The pause-map texture

- The world pause map is `ui_map_world_city`, in two parts. *Observed.*
  - header `ui_map_world_city.peg_pc`, 94 bytes, in `pegs.vpp_pc`;
  - pixel data `ui_map_world_city.g_peg_pc`, 2,097,152 bytes, in
    `chunks4.vpp_pc`.
- The header (`.peg_pc`):

  | Offset | Value | Meaning | Confidence |
  |---|---|---|---|
  | `0x00` | `GEKV` | magic | observed |
  | `0x04` | `10` (`u32`) | version | observed |
  | `0x08` | `0x5E` | header size | observed (= 94) |
  | `0x0C` | `0x200000` | data size | observed (= the `.g_peg_pc` size) |
  | `0x10` | `1` (`u16`) | bitmap count | inferred |
  | `0x18` | `0` (`u32`) | this bitmap's offset in the data | inferred |
  | `0x1C` | `2048` (`u16`) | width | inferred |
  | `0x1E` | `2048` (`u16`) | height | inferred |
  | `0x20` | `400` (`u16`) | pixel format, DXT1 | inferred |
  | `0x48` | `ui_map_world_city.tga` | source name, NUL-terminated | observed |

  The inferred rows agree with each other: 2048 × 2048 pixels at DXT1's half a
  byte per pixel is exactly 2,097,152 bytes, and the data starts with 8-byte
  colour-endpoint blocks. Confirm the field layout against a second source
  (Gibbed's Saints Row 2 tools or SR2-Decomp) before relying on it beyond this
  texture.
- The world-to-map transform is not in `pause_map.lua`, which only sets UI
  properties. It lives in engine code. *Observed (script read).*

## The CD navpoints, `cds_sr2_city.cts`

Text with CRLF line ends. Each entry looks like this. *Observed.*

```text
$Navpoint:	"cds_sr2_city_01"
$Type:		"ground"
$Pos:			<1552.621948 27.145729 -981.173645>
$Orient:		[I]
```

- The original-locations file has 50 navpoints, `cds_sr2_city_01` …
  `cds_sr2_city_50`. *Observed.*
- `$Pos` is `<x y z>`, and `y` is height. Across the 50 CDs, `y` runs from −9.8
  to 113.2, while `x` runs from −1648 to 2219 and `z` from −2262 to 1752. The map
  plane is x/z. *Inferred from those ranges.*

## Open questions

1. The game's world-to-pause-map transform: find it in SR2-Decomp, or calibrate
   it (plan OD6).
2. The meaning of flag `2` and of index fields 3 and 7.
3. Whether any shipped or mod archive is compressed, and its layout if so.
