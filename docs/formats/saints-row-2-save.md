# Saints Row 2 PC save format (`.bbsave`)

What is known about the Steam PC save, with the evidence for each fact. The
save-layout package data for Saints Row 2
([design](../plans/save-progress-map.md)) is written from this page; a fact
marked *inferred* may be read but not edited until its open question is closed.

Sources:

- **SR2-Decomp** — `github.com/16austin16/SR2-Decomp`, a function-by-function
  Rust rewrite of the Steam executable: `docs/analysis/13_savegame.md` (layout
  and the 28-section table), `docs/analysis/55_saveload_progression_stores.md`
  (per-section fields), `docs/functions.csv` (subsystem `save`). Read for facts
  only; no code is copied.
- **Own measurement** — the owner's saves and the Juiced-patched Steam
  `SR2_pc.exe` (the patch removes the Steam DRM wrapper, so `.text` reads
  directly), disassembled on 2026-12-14 and 2026-12-23. The progress facts were
  checked on 24 distinct saves of one playthrough, taken in time order while
  completion went from 36 to 50 percent. That game runs Gentlemen of the Row.
- **Game tables** — the `.xtbl` and `.cts` files in the owner's `.vpp_pc`
  archives, for the names behind the hashes.

## Files

| File | Where | Contents |
|---|---|---|
| `_<metadata><date>.bbsave` | `%LOCALAPPDATA%\THQ\Saints Row 2\` | one save game |
| `profile.dat` | same folder | the player profile, see [The player profile](#the-player-profile). Deleting it erases tracked stats (GOTR's crash notes). |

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
| 0x4E..0x60 | utf16le | time the save was written (`10:14:40`) | verified | every save; SR2-Decomp 13 |
| 0x60..0x72 | utf16le | date the save was written, month.day.year (`12.10.26`) | verified | every save; SR2-Decomp 13 |
| 0x74 | u32 | name hash of a story mission, the current or last one | verified | the load function looks it up by hash (`0x6947E0`); in all 24 saves it is the mission whose table position is file-name field 2 |
| 0x78 | i32 | **completion %**, also file-name field 3 | verified | recomputed from the progress records, see [Completion percentage](#completion-percentage) |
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
music store; 27 store discounts. The next section gives the layouts that hold
progress; the rest are open.

## Progress

Two kinds of evidence back every row: the save function in the executable, which
names the structure and its order, and the 24 saves. Four checks ran on all of
them, and all passed:

1. The records below, put through the game's own formula, give exactly the
   stored completion percentage in 24 of 24 saves.
2. Nothing that is done in one save is undone in a later one.
3. A stored counter matches the number of done records wherever the save keeps
   both: hoods owned by the Saints against file-name field 5, activity levels
   against the bits of the level mask, stunt jumps and secret areas against
   their counters.
4. Every record hash belongs to a name in the matching game table.

Records carry a **name hash**, and loading finds each record by that hash
(`mission_record_find_by_name_hash`, `0x69E1C0`, and its counterparts). Their
position is only the order of the running game's tables, so read them by hash.
The hash (`string_hash_lower`, `0xBDCB30`) is a CRC-32 of the lower-case name:
polynomial `0xEDB88320`, initial value 0, no final xor.

| Offset | Count | Record | Contents | Names from | Save function |
|---|---|---|---|---|---|
| 0x1CC, 0x1D0, 0x1D4, 0x1D8 | – | u32 | found: barnstorming, secret areas, stunt jumps, CDs | – | `0x692110` |
| 0x1DC | u32 at 0x1D8 | 4 bytes | hash of each collected CD, in the order collected | `cds_sr2_city.cts` | `0x692110` |
| 0x17308 | u32 at 0x17304 | 12 bytes | hash; u32 owning team; u8 four flags, meaning open | `neighborhoods.xtbl` | `0x692590` |
| 0x37278 | u32 at 0x37274 | 8 bytes | hash; u8: bit 0 unlocked, bits 1–2 not zero when completed | `sr2_city_missions.xtbl` | `0x692A00` |
| 0x376BC | u32 at 0x379BC | 12 bytes | hash; u32 levels done; u8 one bit per level, level 1 first | `_activities.xtbl` | `0x53C960` |
| 0x37AD4 | u32 at 0x37AD0 | 8 bytes | hash; u8: bit 0 inactive, bit 1 found | `exploration.cts`, `stunt_jumps.cts`, `barnstorming.cts` | `0x692B80` |
| 0x382A8 | u16 at 0x382A6 | 0x28 bytes | hash; u8 bit 0 locked; the rest is the crib's style | `cribs.xtbl` | `0x692D60` |
| 0x388C8 | u32 at 0x388C4 | 16 bytes | hash; u32 medal; f32 best time in seconds; u8 | `racing_sr2_city.xtbl` | `0x680A50` |
| 0x39898 | u32 at 0x39894 | 8 bytes | hash; u8 bit 0 tagged | `tagging_spots.cts` | `0x692760` |
| 0x39C7C | u32 at 0x39C78 | 8 bytes | u8 bit 0 unlocked; u8 one bit per killed target | `hitman_sr2_city.xtbl`, by position | `0x63FBE0` |
| 0x39CA8 | u32 at 0x39CA4 | 2 bytes | u8 bit 0 unlocked; u8 one bit per vehicle **still wanted** | `sr2_city_chop_diversion.xtbl`, by position | `0x601260` |

Details:

- **Missions**, strongholds and activities share one array, 85 records here:
  42 missions and 14 strongholds that count toward the percentage, 26
  activities, and three entries flagged "No Percentage Count".
- **Added by Gentlemen of the Row**, so absent from a stock save: the missions
  `dlc04` and `dlc05`, the race `atv_mall`, and the cribs `SB_Aisha`,
  `Ultor_Yacht` and `Ultor_Phillips`. They follow the stock entries, whose order
  is unchanged.
- **Teams:** 0 Saints, 1 Brotherhood, 2 Ronin, 3 Samedi, 6 Ultor, 7 civilian.
  Read off the hoods still in their table owner's hands. 45 hoods are listed
  under a mission's or stronghold's `Hood`; the Saints own such a hood exactly
  when that mission is completed (1,080 of 1,080 cases).
- **Activities:** 26 records. 23 have six levels and count. Zombie Uprising
  (`zombie`), the special derby (`demoderby_sp`) and the racing placeholder
  (`racing`) do not (`0x53D020` skips them). The first two have one level each
  (`zombie.xtbl`, `demoderby_sp.xtbl`) and are in the checklist outside the
  game's percentage. All three records are 0 in every save here, so that a win
  shows in them is inferred from the other 23.
- **Script triggers:** 257 records are written, 2,056 bytes into a 2,000-byte
  area, and the crib section then overwrites the end. Only the first 250
  survive. The seven lost ones are secret areas: `exploration_chunk175`, `209`,
  `214`, `528`, `537`, `542` and `542_V`. No save says which of these seven are
  found; the counter at 0x1D0 still includes them.
- **Race medals:** 1 gold, 2 silver, 3 bronze. The statistics "gold medals",
  "silver medals" and "bronze medals" (ids 164–166) count records holding 1, 2
  and 3 (`0x681F00`, jump table `0x6B10F8`). The saves hold two golds, one with
  a time of 64.78 s against a silver limit of 100 s.
- **Chop shops:** the wanted bit clears on delivery; a shop with no wanted
  vehicle counts as complete (`0x5FEA50`). When the bit of the third vehicle of
  list 3 cleared, statistic 181 "chop shop - cash earned" rose by $1,500, that
  vehicle's reward in the table.
- **Hitman:** the rewards of the 13 targets marked killed add up to $22,500,
  exactly statistic 182, "hitman - cash earned".
- **Cribs:** five are unlocked by the end, 0, 1, 4, 7 and 11. File-name field 6,
  the crib the save was made in, takes exactly these five values, and 1 (the
  Downtown Loft) first appears in the save where its locked bit clears.
- The **unlocked** and **inactive** bits come from the code alone; nothing in the
  saves checks them.
- **Seen only in part:** no save has a barnstorming stunt done, a silver or
  bronze medal, or a race won between two saves. Those rest on the code, on the
  record names, and on the stunt jumps and secret areas, which share the
  barnstorming record.

### Names

Display names come from `static_US.le_strings`
([layout](saints-row-2-packfiles.md#the-string-tables-le_strings)), looked up by
the table's `DisplayName` (missions: `MSN_<name>_DISPLAY_NAME`).
Tags, stunt jumps, barnstorming stunts, CDs and races have no name in the game;
the checklist numbers them as the game's files do.

## Completion percentage

**The game recomputes it; nothing restores it.** `0x696B50` returns the
truncated sum of

| Part | Weight | Measured as | Function |
|---|---|---|---|
| Missions | 40 | completed / 42 | `0x6A7A60` |
| Strongholds | 15 | completed / 14 | `0x6A7A60` |
| Activities | 35 | levels done / 138 | `0x53D020` |
| CDs | 5 | found / 50 | `0x933F30` |
| Tags | 5 | tagged / 50 | `0x626BF0` |

Races, stunt jumps, secret areas, barnstorming, hitman, chop shops, cribs and
territories add nothing to it.

- Saving stores the result at `+0x78` (`0x692B40`). None of the 40 save-load
  functions reads that offset itself.
- Game **stat 1, "percent complete"**, is computed too: its getter (`0x6B2610`)
  calls `0x696B50` each time, and it has no save function, so `profile.dat` does
  not hold it either.
- Radio tracks unlock on the same function (`0x4908AE`; `radio_groups.xtbl`:
  `Locked_Before_Percent_Complete`, `Locked_After_Percent_Complete`).

So editing `+0x78` would change no progress, and it stays read-only. *Verified: 24 of 24 saves recompute exactly, for example 15/42
missions, 8/14 strongholds, 48/138 levels, 5 CDs and 11 tags give 36.63, stored
as 36.*

## The player profile

`profile.dat` is 1,966 bytes: three blocks, each a u32 size and that many bytes
(998, 740 and 216 here). The third is the options. The first two are one list of
**statistics**, written by `stats_flush_pending` (`0x6B56A0`): a u8 length, then
the value, in the order of the name table at `0xE94F90` (398 names, the ones in
`stats.xtbl`). There is one file for all slots, and loading a save does not put its
statistics back: after a reload they still hold what was done before it. So they are
not the state of any one save, but what the file held when it was last written.
Whether a new game sets them back to 0 has not been tried.

- A statistic is written only if its type has a save function (type table
  `0x27DA820`, filled by `0x6B3BB0`). That is all 329 plain ones and 16 of the 69
  marked `complex`: six notoriety times and streaks (ids 8–10, 129–131), "unique
  vehicles owned" (95), "most hated gang" (105), "mp - badges earned" (397), and
  the diversion levels 157, 160, 175, 178, 192, 195 and 197. The rest are
  computed when shown.
- Values are 4 bytes: a u32 count, or an f32 for money, time and distance. A hit
  percentage is kept as its u32 count of hits. Three differ: 95 is empty, 105
  has 24 bytes, and the boolean 189 has one.

*Verified:* 329 + 16 is the 345 entries found, the three odd lengths fall on
exactly those three ids, and ids 181 and 182 hold the chop shop and hitman sums
above.

**The levelled diversions keep their level here and nowhere in the save.** The
save function of section 21 writes the chop shops, hitman lists, races, tags,
safes, demolition derby options and seen FUZZ crimes, but no level of these.

| Id | File offset | Statistic | Levels |
|---|---|---|---|
| 157 | 0x268 | ambulance - levels completed | 10 |
| 160 | 0x277 | firetruck - levels completed | 10 |
| 162 | 0x281 | driveby - levels completed | 10 |
| 175 | 0x295 | taxi - levels completed | 10 |
| 178 | 0x2A4 | tow truck - levels completed | 10 |
| 192 | 0x2E7 | flashing - levels completed | 8 |
| 195 | 0x2F6 | streaking - levels completed | 8 |
| 197 | 0x300 | hoing - levels completed | 10 |

The totals are the `Level` entries of the diversion's own table (`ambulance.xtbl`
and so on). The owner's profile holds 10 for ambulance and 5 for taxi.

## Collectible positions

CD positions are `$Navpoint` entries `cds_sr2_city_01` … `_50` in
`cds_sr2_city.cts` (text, `$Pos: <x y z>`). Gentlemen of the Row moves all 50;
its optional `cd_locations_original` restores them. The effective file is
whichever the install loads (patch archive or a Juiced loose file).

## Open questions

1. The hood flags at `+8`, and whether the Saints ever get the seven land hoods
   no mission lists: Harrowgate, Mission Beach, Athos Bay, Stilwater Nuclear,
   The Pyramid, Stilwater Penitentiary and Hangman's Wharf.
2. The safes at 0x38834 (u32 count at 0x38830, 12-byte records starting with a
   name hash, table `0x27A3040` of the safecracking diversion). The count is 0
   in all 24 saves, so the record is not mapped.
3. The inner layout of sections 16, 17 and 18 (world objects, rewards and
   unlocks, activity instances).

## What the owner must do in game to close them

- Safes: save, crack one safe, save again to a new slot.
- Hoods: finish the last story mission, then save.
