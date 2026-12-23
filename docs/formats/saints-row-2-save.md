# Saints Row 2 PC save format (`.bbsave`)

What is known about the Steam PC save, with the evidence for each fact. The
save-layout package data for Saints Row 2 ([plan](../plans/save-progress-map.md),
step M8) is written from this page; a fact marked *inferred* may be read but not
edited until its open question is closed.

Sources:

- **SR2-Decomp** — `github.com/16austin16/SR2-Decomp`, a function-by-function
  Rust rewrite of the Steam executable: `docs/analysis/13_savegame.md` (layout
  and the 28-section table), `docs/analysis/55_saveload_progression_stores.md`
  (per-section fields), `docs/functions.csv` (subsystem `save`). Read for facts
  only; no code is copied.
- **Own measurement** — the owner's saves and the Juiced-patched Steam
  `SR2_pc.exe` (the patch removes the Steam DRM wrapper, so `.text` reads
  directly), disassembled with `objdump` on 2026-12-14.

## Files

| File | Where | Contents |
|---|---|---|
| `_<metadata><date>.bbsave` | `%LOCALAPPDATA%\THQ\Saints Row 2\` | one save game |
| `profile.dat` | same folder | the player profile: three blocks, each a `u32 size` then that many bytes (≤ 1000); the third is the options. Deleting it erases tracked stats (GOTR's crash notes). |

## The `.bbsave` file

A save is the first **0x3AB58 bytes (240,472)** of a fixed **0x3AC00-byte
(240,640)** struct, `bb_save_game`, written by `gamesave_write_file`
(`0x6951B0`) and `save_game_write` (`0x695245`, `file_write` of 0x3AB58
bytes). Little-endian, uncompressed (≈ 0.6 bits/byte entropy), no
per-section headers: every field sits at a fixed offset.

| Offset | Type | Field | Confidence | Evidence |
|---|---|---|---|---|
| 0x0 | u32 | **CRC32** of struct bytes `[0x4, 0x3AC00)` | verified | matched all of the owner's saves |
| 0x4 | u32 | version, 0x6C (108) | verified | every save; SR2-Decomp 13 |
| 0x8 | u32 | 0xFA0 | observed | every save; meaning unknown |
| 0xC | char[] | zone name, `sr2_city` | observed | every save |
| 0x4E..0x6E | utf16le | date and time as wide digits (`10:14:4012.10.2…`) | verified | every save; SR2-Decomp 13 |
| 0x74 | i32 | current mission / location id | documented | SR2-Decomp 13 |
| 0x78 | i32 | **completion % (integer copy)**, also file-name field 3 | inferred | owner's saves: 36 → 38 → 39 → 40 as play went on |
| 0xB4 | i32 | **cash in cents**, clamped to ±2,000,000,000 | documented | SR2-Decomp 55; owner's saves decode to $42,622.75 … $85,600.50 |
| 0xA8 | i32 | flag (file-name field 9) | documented | SR2-Decomp 13 |
| 0x2E2 | u8 | co-op flag | documented | SR2-Decomp 13 |
| 0x314 | 0xE454 bytes | wardrobe / customisation block | documented | SR2-Decomp 55 |

### The checksum

CRC32 with the reflected polynomial `0xEDB88320`, **initial value 0, no final
xor**, over bytes `0x4` up to `0x3AC00`. The file stops at `0x3AB58`, so the
last 168 bytes are taken as zeros (the game computes over its zeroed buffer).
A plain CRC32 of the file (`zlib.crc32`) does **not** match. Recompute it after
every edit.

### The file name

`gamesave_build_name` (`0x695450`) writes
`_%03i%02i%03i%02i%03i%02i%01i%05i%01i%s`: version, mission index, `+0x78`,
`0x6A7A60(-1,-1)`, count of zero entries at `+0x1730C`, crib index, flags (bit 0
co-op, bit 1 autosave), play time in minutes, `+0xA8`, 12-character date/time.
The save menu lists saves from the names alone, so an edit to a field the name
repeats must also rename the file.

### Sections

`0xDD3050` holds 28 save/load section entries (SR2-Decomp 13 lists their
buffer ranges): 2 game and player core `+0x6C..+0x19C`; 3 player
`+0x10BC..+0x18AC`; 6 phone contacts and homies; 7 garage `+0x175D8`; 8
mission state; 9 activity levels; 11 cribs `+0x382A4..+0x38500`; 12 tutorials;
15 cutscene-seen bits `+0x39B68`; 16 persistent world objects `+0x39B88`
(collectibles); 17 rewards and unlocks; 18 activity instances; 19 player state;
20 cheats; 21 diversions `+0x38830..+0x388C8`; 22 mission start triggers; 26
music store; 27 store discounts. Exact field layouts inside most sections are
open.

## Completion percentage

- It is game **stat 1, "percent complete"** (stat-name table `0xE94F90`: 0
  time played, 1 percent complete, 2 total respect, 3 total money, …; records
  at `0x1452BE0 + id*0x44`).
- It is **accumulated, not recomputed**: the award for stat 1 (record
  `0x1452C24`, type handler through `0x27DA820`, then `stat_award_check` for each
  linked award) runs only in `mission_end` (`0x6A2F80`),
  `tagging_diversion_handle_tag_event` (`0x622D71`) and
  `item_collected_message` (`0x92FB97`), each adding an amount its caller passes.
- Stat values are flushed to the profile store (`stats_flush_pending`,
  `0x6B56A0`), so the authoritative value may live in `profile.dat`;
  `+0x78` is the save's integer copy.
- Radio tracks unlock on it (`radio_groups.xtbl`:
  `Locked_Before_Percent_Complete`, `Locked_After_Percent_Complete`).
- **Open:** whether loading restores stat 1 from `+0x78` or from `profile.dat`.
  Until that is tested in game on a copy, `+0x78` is read-only.

## Collectible positions

CD positions are `$Navpoint` entries `cds_sr2_city_01` … `_50` in
`cds_sr2_city.cts` (text, `$Pos: <x y z>`). Gentlemen of the Row moves all 50;
its optional `cd_locations_original` restores them. The effective file is
whichever the install loads (patch archive or a Juiced loose file).

## Open questions

1. What restores stat 1 on load (`+0x78` or `profile.dat`).
2. The field layout inside sections 8, 9, 16, 17 and 21 (mission, activity,
   collectible, unlock and diversion state) — needed for the completion
   checklist; map by diffing saves made around one known in-game change.
3. `profile.dat`'s first two blocks.

## Save pairs needed for mapping (M22)

Before recording any mapping from the sections above, the owner makes these
pairs on copies in game; each pair is a save before the change and a save after
one in-game change:

- CDs: save, collect one CD (one known CD id), save.
- CDs (confirmation): save, collect a different CD, save.
- Activity level: save, increase one activity or diversion by one level, save.
- Mission/stronghold: save, advance one story mission or stronghold, save.
- Crib: save, acquire one crib, save.
- Territory: save, change one territory's control state, save.

The two save diffs and the in-game change go into this page before the progress
data is written.
