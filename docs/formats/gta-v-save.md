# GTA V PC save format

Format notes for the GTA V adapter package (plan M13 and M24). No keys, saves,
textures or extracted files are stored here. Every fact carries its confidence
and source; unproven details are listed as open questions rather than guessed.

"Owner saves" are read-only copies of three saves: a legacy save at 1.6%, and
two GTA V Enhanced saves at 47.8% and 48.6%, measured 2026-12-23. "Owner
install" is GTA V Enhanced on Steam, installed 2026-12-09.

Sources:

- **Steam community — savegame folder**: save locations and file names
  reported by users:
  <https://steamcommunity.com/app/271590/discussions/0/611703709832294335>.
- **GTA V-Mods / community save listings**: observed `SGTA5xxxx` slot names
  and file sizes:
  <https://www.gta5-mods.com/> and
  <https://www.nexusmods.com/gta5/mods/1336>.
- **HTOS Rockstar save notes (DeepWiki)** — PSIN/CHKS/LRSC container and
  JOOAT checksum details:
  <https://deepwiki.com/hzhreal/HTOS/4.1-rockstar-games-(gta-v-rdr2)>.
- **SyDevTeam/gta5view** — open-source GTA V save viewer/editor:
  <https://github.com/SyDevTeam/gta5view>.
- **quatr3ll/gtav-recomp-save-converter** — PSIN decrypt/re-encrypt and
  checksum repair implementation:
  <https://github.com/quatr3ll/gtav-recomp-save-converter>.
- **root-cause/v-decompiled-scripts** (commit `7a800e34`, 2025-01-01) — the
  published decompiled scripts, with the in-game text of each text key:
  <https://github.com/root-cause/v-decompiled-scripts>. File names below refer
  to it.
- **udoprog/gta-v-scripts** (commit `82a69a01`) — an older set of the same
  scripts, which still shows how a flag index becomes a stat:
  <https://github.com/udoprog/gta-v-scripts>.
- **dexyfex/CodeWalker** — archive, resource and texture layouts
  (`GameFiles/Resources/Texture.cs`, `GameFiles/RpfFile.cs`):
  <https://github.com/dexyfex/CodeWalker>.
- **Neodymium146/gta-toolkit** — SHA-1 fingerprints of the archive keys
  (`RageLib.GTA5/Cryptography/GTA5Constants.cs`; it holds no key):
  <https://github.com/Neodymium146/gta-toolkit>.

## Files, location and naming

- Legacy PC saves live under
  `Documents\Rockstar Games\GTA V\Profiles\<8-hex-ID>\`. *Confidence:
  documented.* *Source: Steam community savegame-folder thread.*
- Save files are named `SGTA50000`, `SGTA50001`, … `SGTA50015` (the highest
  observed slot is often reported as an auto-save), with a sibling
  `SGTA5xxxx.bak`. *Confidence: documented.* *Source: Steam community
  thread; community save listings.*
- The same profile folder also contains `cfg.dat`, `pc_settings.bin` and
  `cloudsavedata.dat`; `cfg.dat` and `pc_settings.bin` are profile settings,
  not the save itself. *Confidence: documented.* *Source: Steam community
  thread.*
- GTA V Enhanced (2025 PC release) stores saves under
  `Documents\Rockstar Games\GTAV Enhanced\Profiles\<ID>\`; some reports also
  show `%LOCALAPPDATA%\Rockstar Games\GTA V\Profiles\<ID>\`. Legacy saves are
  reported not to load directly in Enhanced without conversion. *Confidence:
  inferred.* *Source: Steam community thread and Russian community reports
  (otvet.mail.ru, forum.gamer.com.tw).*
- Observed pure-legacy slot sizes are roughly 532–569 KB, varying by slot
  and version. *Confidence: inferred.* *Source: community save listings.*

## Header and encryption

- Every observed save (legacy and Enhanced) starts with 0x108 plaintext
  bytes: a big-endian u32 `0x00000001` at 0x00, a 256-byte UTF-16LE title at
  0x04 (for example `Autosave) Franklin and Lamar (1.6%) - 03/12/26
  23:37:34`), and a big-endian u32 title checksum at 0x104. The title carries
  the completion percentage in parentheses. *Confidence: verified.*
  *Source: owner's legacy and Enhanced SGTA5 saves, 2026-12-15.*
- From 0x108 to the end of the file the save is AES-256-ECB encrypted (the
  body length is a multiple of 16). Decrypting with the PC save key yields a
  plaintext starting with `PSIN`. *Confidence: verified by decrypting the owner
  saves read-only; algorithm cross-checked against community tooling.*
  *Source: HTOS Rockstar save crypto notes; local verification 2026-12-15.*
- The 32-byte PC save key is embedded in the `.data` section of the user's
  own `GTA5.exe` / `GTA5_Enhanced.exe`; per OD4 no key bytes are committed
  here. The `gta-v.save` codec locates it at run time by matching a SHA-256
  fingerprint of the key while scanning that section, verifies the title
  checksum (JOOAT over the byte-swapped version word and title, big-endian
  u32 at `0x104`), and decrypts the body to `PSIN`. *Confidence: verified
  by decrypting both legacy and Enhanced real saves read-only.* *Source:
  OD4 in `docs/plans/save-progress-map.md`; HTOS crypto notes; local
  verification 2026-12-15.*

## The decrypted body

All integers are big-endian. Offsets are from the start of the body. Every fact
in this section was checked field by field on the owner saves by a parser that
reads nothing else, and the checksum matched in all three. *Confidence:
verified.* *Source: quatr3ll/gtav-recomp-save-converter `core/pso.js` for the
chunk names; owner saves.*

The body is a sequence of chunks: a 4-byte magic, a u32 length that includes
these 8 bytes, then the content.

| Chunk | Length (1.6 / 47.8 / 48.6%) | Content |
| --- | --- | --- |
| `PSIN` | 431336 / 431976 / 432440 | the data blocks; offsets in `PMAP` count from the chunk's magic |
| `PMAP` | 672 | the block map |
| `PSCH` | 132268 / 132292 / 132292 | the schema |
| `PSIG` | 1744 | not needed to read the data |
| `CHKS` | 20 | the checksum |

`0x70` bytes pad the body to a multiple of 16.

- **`PMAP`**: root block number u32 at 8, block count u16 at 12 (41 in every
  save), 2 padding bytes, then 16 bytes a block: structure hash, offset, 0,
  length. A block holds one structure or an array of them.
- **`PSCH`**: structure count u32 at 8 (434), then 8 bytes a structure: hash,
  offset of its definition from the chunk's start. A definition starts with a
  byte that is 0 for a structure and 1 for an enumeration, a flag byte and a
  u16 member count, then u32 size and u32 zero, then 12 bytes a member: name
  hash, type byte, subtype byte, u16 offset, u32 reference.
- **Member offsets are 18 bits**: the top two bits of the subtype byte are bits
  16 and 17 of the offset. The script block below is over 300000 bytes long, and
  the completion list, proven below, starts 0x13ec8 or 0x13ed8 bytes into it.
- **Member types used here**: 0x05 32-bit integer, 0x07 float, 0x0b text stored
  in place, 0x0c structure stored in place (the reference is its hash).
- **`CHKS`**: u32 length of the body up to the end of this chunk at 8, u32 hash
  at 12. The hash is JOOAT with the start value `0x3fac7125` over the body up to
  the end of this chunk, with these two words taken as zero.

**Names are JOOAT hashes with the start value 0.** A script member's name keeps
its letter case (`fSaveVersion` is `0x2f9ee305`); a stat's name is hashed in
lower case (`TOTAL_PROGRESS_MADE` is `0x486cdcff`).

Blocks and structures move from save to save, so nothing in the body has a
fixed offset. The codec finds each value by name.

## Where progress is stored

### The script save block

One block holds everything the game's scripts save. Its structure hash is
generated; it is the block whose structure has the member
`COMP_PERCENT_SAVED_ARRAY`. All 126 of its top-level members carry a name that
`standard_global_reg.c` registers. *Confidence: verified.* *Source:
`standard_global_reg.c`; owner saves.*

**The game's own 100% list** is `COMP_PERCENT_SAVED_ARRAY`. It holds
`Game_Complete_Percentage` (float), `Has_100_Percent_Been_Reached`, and
`struct_g_CompletionPercentage`, an array of 321 entries of 96 bytes:

| Offset | Member | Meaning |
| --- | --- | --- |
| 0 | `CompPercentage_Label` | 16 bytes, the text key of the entry's name |
| 32 | `CompPercentage_Weighting` | float, the percentage points it is worth |
| 40 | `Marked_as_Completed` | 1 when done |
| 48 | `CompPercentage_Grouping` | its group, below |
| 80, 88 | `Runtime_defined_location_X`, `_Y` | floats, where a finished random event took place |

Groups that count toward 100%: 1 missions (69 entries, 55 points), 3 hobbies and
pastimes (42, 10), 7 strangers and freaks (20, 10), 9 random events (60, 5),
11 miscellaneous (12, 15), 13 friend activities (4, 5). The groups 0, 4, 6, 8, 12
and 14 do not count. Any 14 random events give the full 5 points; until then each
counts four times its weight. *Source: `standard_global_reg.c`, the loop over the
321 entries.*

Three independent checks prove the list (*Confidence: verified*):

1. Adding up the done entries by this rule gives 1.5942, 47.8297 and 48.6268,
   which is `Game_Complete_Percentage`, the stat `TOTAL_PROGRESS_MADE` and the
   percentage in the title of each save.
2. The done entries of each group equal the game's counters
   `NUM_MISSIONS_COMPLETED` (2, 34, 35), `NUM_MINIGAMES_COMPLETED` (0, 36, 36),
   `NUM_RNDPEOPLE_COMPLETED` (0, 13, 13), `NUM_RNDEVENTS_COMPLETED` (0, 13, 13)
   and `NUM_MISC_COMPLETED` (0, 1, 1), and the group sizes equal the matching
   `_AVAILABLE` counters (69, 42, 20, 14 and 16).
3. The scripts also set the packed flag `891 + entry number` for each done
   entry. All 321 flags match in all three saves.

The label and group of all 320 named entries equal the published list. The names
in `progress.toml` are the in-game texts that `standard_global_reg.c` gives beside
each label. `FHPB` and `DHP1` have no text there; they are the preparation
missions of the scripts `finale_heist_prepb.c` and `docks_prep1.c`, so they are
named after their heist.

**Other flag words** in the block (*Source: `flyunderbridges.c`,
`photographywildlife.c`, `photographymonkey.c`*):

- `BRIDGES_FLOWN_UNDER_FLAGS`, `_2` and `_3`: 96 bits for flights under bridges
  and knife flights together. Bits 33–36 and 50–60 are the 15 knife flights;
  every other bit is a flight under a bridge. The script can set 53 of them.
  *Confidence: verified — 10 and 1 set bits equal `SP_UNDER_THE_BRIDGE_COUNT` and
  `SP_KNIFE_FLIGHTS_COUNT`.*
- `WILDLIFE_PHOTOGRAPHY_FLAGS`: bits 4–11, 14, 16, 18, 19, 21–26, 29 and 31 are
  the 20 animals. *Confidence: documented; no owner save has one.*
- `PHOTOGRAPHY_MONKEY_FLAGS_1` and `_2`: the 50 monkey mosaics, 32 to a word.
  *Confidence: documented; no owner save has one.*

### The stats

Two blocks hold the stats this package reads. Each is an array of records with no
fixed order, found by structure hash. The stat names are plain text in the user's
own `GTA5_Enhanced.exe`. *Confidence: verified.* *Source: the executable's text;
owner saves.*

- `0x83125968`: 8 bytes a stat, name hash and signed 32-bit value (2599 and 2642
  records).
- `0xb8db3f29`: 12 bytes a stat, name hash, high and low half of a 64-bit value
  (106 records).

| Stat | Meaning | 1.6 / 47.8 / 48.6% |
| --- | --- | --- |
| `NUM_HIDDEN_PACKAGES_0` | letter scraps | 0 / 1 / 1 |
| `NUM_HIDDEN_PACKAGES_1` | spaceship parts | 0 |
| `NUM_HIDDEN_PACKAGES_2` | epsilon tracts | 0 |
| `NUM_HIDDEN_PACKAGES_3` | nuclear waste | 0 |
| `NUM_HIDDEN_PACKAGES_4` | submarine pieces | 0 |
| `USJS_FOUND`, `USJS_COMPLETED` | stunt jumps found and completed | 0 and 0 / 3 and 1 / 3 and 1 |
| `USJS_FOUND_MASK`, `USJS_COMPLETED_MASK` | one bit a stunt jump | bits as many as the counters |

**Packed flags.** A script flag number `n` from 705 up is bit `(n - 705) % 64` of
the 64-bit stat `SP_PSTAT_BOOL<(n - 705) / 64>`. *Confidence: verified by the 321
completion flags and letter scrap 45.* *Source: `letterscraps.c` in
udoprog/gta-v-scripts.* The collectibles:

| Flags | Items | Source |
| --- | --- | --- |
| 705–754 | 50 letter scraps | `letterscraps.c` |
| 755–804 | 50 spaceship parts | `spaceshipparts.c` |
| 805–814 | 10 epsilon tracts | `epsilontract.c` |
| 815–844 | 30 nuclear waste barrels | `ambient_sonar.c` |
| 845–874 | 30 submarine pieces | `ambient_diving.c` |
| 891–1211 | the 321 completion entries | `completionpercentage_controller.c` |

The owner saves hold one letter scrap (number 45) and none of the other four
kinds, so those four rest on the scripts, the shared rule and matching zeros.

The game's 100% needs 25 stunt jumps, 25 flights under bridges and 8 knife
flights, not all of them. The checklist counts all 50, 50 and 15. *Source:
`completionpercentage_controller.c`, `flyunderbridges.c`.*

## The progress table

Fixed offsets cannot describe the body, so `sa-mod-manager-gta-v-codec` appends a
table after the decrypted save, and `packages/gta-v/save-layout.toml` describes
that. It starts with the text `GTA-V-PROGRESS-1`; offsets count from the end of
this marker, and every number is big-endian. A different layout needs a different
marker.

| Offset | Content |
| --- | --- |
| 0x00 | 1 when the body was read, else 0 |
| 0x04 | table size, marker included |
| 0x08, 0x0c | stored and recomputed `CHKS` hash |
| 0x10 | `Game_Complete_Percentage` (float) |
| 0x14 | `Has_100_Percent_Been_Reached` |
| 0x18, 0x1c | where the completion list starts (from the marker's end, negative) and its entry count |
| 0x20, 0x24 | random events done, flights under bridges done |
| 0x30 | 19 counters, in the order of `COUNTERS` in `progress/items.rs` |
| 0x90 | 19 item counts, one a section |
| 0x100 | the sections |

Sections 0–7 are completion entries of 24 bytes (label 16, done u32, offset of the
flag in the decrypted save u32): missions 0x100, hobbies 0x778, strangers 0xb68,
random events 0xd48, miscellaneous 0x12e8, friends 0x1408, uncounted strangers
0x1468, uncounted activities 0x1780. Sections 8–18 are one byte an item: letter
scraps 0x18b8, spaceship parts 0x18ea, epsilon tracts 0x191c, nuclear waste 0x1926,
submarine pieces 0x1944, stunt jumps found 0x1962 and completed 0x1994, bridges
0x19c6, knife flights 0x19fb, wildlife 0x1a0a, monkey mosaics 0x1a1e; the table ends
at 0x1a50.

**Unrecorded is never "not done".** A section the save does not hold has the item
count 0, and a number it does not hold is -1 (or not a number).

The table is read-only. Writing a value would need the body changed, `CHKS`
recomputed and the save encrypted again; no code does that, and the layout declares
no checksum, so the editor refuses.

## The map

### Reading the tiles needs no key

- All 179 archives in the owner install are RPF7 with an index in the "NG"
  encryption (tag `0x0fefffff`). *Confidence: verified.* *Source: the 16-byte
  header of each archive.*
- **The index keys are not in the executable.** Of the published SHA-1
  fingerprints, the executable's sections hold the AES key (1 of 1, `.data`) and
  the hash table (1 of 1, `.rdata`), but 0 of 101 NG keys and 0 of 272 NG tables
  (`.data` and `.rdata` at every 4 bytes, `.text` at every 8). A key cannot be
  derived at run time, so file names and folders cannot be read. *Confidence:
  verified.* *Source: gta-toolkit fingerprints; owner install.*
- **Only the index is encrypted; resources are not.** A resource starts on a
  512-byte block: 16 bytes, then a plain raw-deflate stream. The first bytes of a
  dynamic deflate block describe a complete code, which is a strong test, and a
  texture dictionary carries the name of its texture. The tiles can therefore be
  found by reading the archive from the start. Compiled scripts are the exception
  and stay encrypted. *Confidence: verified for textures by inflating 29,000
  streams of five archives; documented for scripts (CodeWalker `RpfFile.cs`).*

Found in `x64b.rpf` from 0xddf600 to about 0xf41000, 1 texture a dictionary:

| Textures | Size and format | Content |
| --- | --- | --- |
| `minimap_<row>_<column>` | 512x512, BC1 | the whole map, opaque |
| `minimap_sea_<row>_<column>` | 1024x1024, BC3 | the same map at twice the resolution, transparent over the open sea |
| `minimap_lod_128` | 128x128, BC1 | the whole map, small |

Rows run 0–2 from north to south, columns 0–1 from west to east. `update/update.rpf`
holds a second set 2.5 GB in; its twelve textures have the same pixels, so
`x64b.rpf` is enough. *Confidence: verified by composing the tiles and by comparing
the pixels.*

**Texture dictionary**, GTA V Enhanced layout, little-endian. A pointer is 64 bits;
its top four bits name the segment, 5 for system and 6 for graphics, and the rest is
the offset. The inflated resource is the system segment (0x2000 bytes for a tile)
followed by the graphics segment. *Confidence: verified on all twelve tiles.*
*Source: CodeWalker `Texture.cs`; owner install.*

| Offset | Dictionary |
| --- | --- |
| 0x08 | pointer to the page counts |
| 0x30, 0x38 | pointer to the list of texture pointers, u16 count |

| Offset | Texture record |
| --- | --- |
| 0x08, 0x0c | u32 pixel blocks, u32 bytes a block |
| 0x18, 0x1a | u16 width, u16 height |
| 0x1f | DXGI format: 0x47 BC1, 0x4d BC3 |
| 0x22 | mip levels |
| 0x28, 0x38 | pointer to the name, pointer to the pixels |

`read_map_image` in `sa-mod-manager-gta-v-codec` reads 30 MB of the archive, draws
the `minimap_sea` tiles over the enlarged `minimap` tiles and returns an opaque
2048x3072 picture. Run inside the sandbox by the real program, it gives the owner's
map. The legacy game stores its textures in another record layout, which no install
here could prove; the reader refuses it.

### World bounds

The west edge is x = -4140, the east edge 4860, the north edge y = 8400, the south
edge -5100. The executable declares the map settings with their names and defaults:

| Setting (JOOAT, letter case kept) | Default |
| --- | --- |
| `iBitmapTilesX` `0x86e06900` | 2 |
| `iBitmapTilesY` `0x2bdbb2f0` | 3 |
| `vBitmapTileSize` `0xf6b1f8e6` | 4500, 4500 |
| `vBitmapStart` `0xbf10f09c` | -4140, 8400 |

*Confidence: verified.* *Source: `.data` of the owner's `GTA5_Enhanced.exe`; the
same numbers in community tools (appshalamov/gta-map-assets, the fivemad Map Tile
Builder).* As a check that is not a fit, all 59 underwater pickup coordinates in
`ambient_sonar.c` and `ambient_diving.c` fall on water under these bounds; moving
the map by 300 units in any direction leaves 43 to 52.

### Marker positions

- Pickup and mission coordinates are only in the compiled scripts. The readable
  streams of `common.rpf`, `x64a.rpf`, `x64b.rpf`, `update.rpf` and `update2.rpf`
  hold none of four known pickup coordinates. So positions cannot be read from the
  install, and by OD3 they are not committed from another source. *Confidence:
  verified for those archives.*
- The save records where each finished random event took place (13 events, each with
  a position inside the bounds, in the 47.8 and 48.6% saves; every unfinished entry
  has 0, 0). It records no position for anything still missing. *Confidence:
  verified.*

### Package data for the map

`packages/gta-v/world-map.toml` names the codec `gta-v.map-tiles` and these bounds.
It has no marker layer, and its `no_markers` line tells the user why.

## Open questions

- Which three of the 53 flags for flights under bridges are not separate items. The
  checklist therefore counts flights and does not name the missing ones.
- The in-game names of the 60 random events; the published text list has none.
- Whether the owner wants marker positions committed from the published scripts
  (OD3), since the install cannot give them.
- The legacy game's tiles and texture layout.
