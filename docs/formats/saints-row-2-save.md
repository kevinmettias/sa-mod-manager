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
  directly), disassembled on 2026-12-14, 2026-12-23 and 2026-12-26. The facts below were
  checked on 24 distinct saves of one playthrough, taken in time order while
  completion went from 36 to 50 percent. That game runs Gentlemen of the Row.
- **Game tables** — the `.xtbl` and `.cts` files in the owner's `.vpp_pc`
  archives, for the names behind the hashes.
- **Public pages**, for who gives a mission and what an item brings, read on
  2026-12-27: `saintsrow.wiki` (missions, strongholds, activities and the list of
  unlockables), the text walkthrough on `cyberly.org`, the English Wikipedia article,
  and the randomizer `SaintsRow2Archipelago` on GitHub, which carries a copy of
  the game's mission table and pairs rewards with the hash of their unlock.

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
| 0x7C..0x94 | | clock and play time, see [Clock and play time](#clock-and-play-time) | verified | `0x691ED0`, `0x6937C0` |
| 0x9C..0x314 | | money, respect, weapons, abilities, see [The player](#the-player) | verified | `0x692300`, `0x693FE0` |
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
The save menu lists saves from the names alone. Loading takes every value from
inside the file, so after an edit of something the name repeats the menu shows
the old number until the game writes its next save. The digits have fixed places
and widths (counted from 0, the `_` being 0): version 1–3, mission 4–5, percent
6–8, missions completed 9–10, hoods of the Saints 11–13, crib 14–15, flags 16,
minutes played 17–21, `+0xA8` 22, date and time 23–34.

### Sections

`0xDD3050` holds 28 save/load section entries (SR2-Decomp 13): 2 clock
and play time `+0x7C..+0x98`; 3 player `+0x9C..+0x314`, then the wardrobe
(SR2-Decomp's `+0x10BC..+0x18AC` are places in the player object, not in the
save); 4 hoods; 6 homies `+0x17270` and phone numbers `+0x379CC`; 7 garage
`+0x175D8`; 8 mission state; 9 activity levels; 10 script triggers; 11 cribs
`+0x382A4..+0x38504`; 12 tutorials; 15 cutscene-seen bits `+0x39B68`; 16
persistent world objects `+0x39B88` (collectibles); 17 rewards and unlocks; 18
activity instances; 19 player state; 20 cheats; 21 diversions
`+0x38830..+0x39CB8`; 22 mission start triggers; 26 music store; 27 store
discounts. The next sections give the layouts that are
known; the rest are open.

## Clock and play time

| Offset | Type | Contents |
|---|---|---|
| 0x7C, 0x7E, 0x7F | u16, u8, u8 | year (2004), month (5), day |
| 0x80, 0x81, 0x82 | u8 | **hour 0–23, minute 0–59, second 0–59** of the time of day |
| 0x83 | u8 | weekday 0–6; always the day modulo 7 in the saves |
| 0x84 | u32 | a count that goes up with the day and starts again after 30; meaning open |
| 0x8C | f32 | play time in seconds, written and never read back |
| 0x90 | u32 | **play time in seconds**, read back; the file name holds it in minutes |
| 0x94 | i32 | index of the nearest crib, also file-name field 6; **where loading puts the player**, see below |

*Verified:* written by `0x691ED0`, read by `0x6937C0`; `luafn_get_game_time`
(`0xA30600`) returns the same three bytes as hours, minutes and seconds, and
play time matches the file name in 24 of 24 saves. The game keeps the hour below
24 and the other two below 60.

### Where the player is

**The save has no position of the player.** Saving measures the way from the player
to every crib and keeps only the index of the nearest one at 0x94 (`0x691F6A` to
`0x692027`). Loading puts the player at the `CribIcon` navpoint of that crib
(`gamesave_start_position_get`, `0x691600`; the player is moved at `0x693900`). That
is the crib's own marker on the map, and the index counts the rows of `cribs.xtbl`,
which are also the crib records at 0x382A8. Two exceptions: an index past the last
crib means the navpoint `sr2_city_$player_start`, and while the first mission,
`tss01`, is not done the player starts where that mission starts.

*Verified* from both functions, and by a search: no three f32 in a row anywhere in
the 24 saves are a place inside the city, except constants of the garage records.

So 0x94 may be edited: it chooses the crib the next game starts at. A crib that is
not owned is locked, and its marker can be behind the locked door.

## The player

| Offset | Type | Contents | Read by |
|---|---|---|---|
| 0x9C | i32 | **respect earned in all**; from 792,000 (99 × 8,000) on missions are free (`0x5624A0`) | `0x693FE0` |
| 0xA0 | i32 | **respect to spend on missions** (`get_player_respect`, `0xA41850`); the game stops adding at 792,000 (`0x9DBAA9`) | `0x693FE0` |
| 0xA4 | i32 | respect one mission costs: 8,000, or 0 from 792,000 on | not read back |
| 0xAC | i32 | **style points** | `0x9E1BE0` |
| 0xB0 | i32 | rank of the homies, 0–3, set again from the share of hoods owned (`0x4B1910`) | – |
| 0xB4 | i32 | **cash in cents**, clamped to ±2,000,000,000 | `0x968540` |
| 0xB8 | u32 | walking style | `0x968BB0` |
| 0xBC, 0xBD | u8 | taunt and compliment | `0x693FE0` |
| 0xC0 | u32 | voice (persona) index | `0x95CDB0` |
| 0xC4 | u32 | **melee style in use**: 0 default, 1 Ronin, 2 Samedi, 3 Brotherhood | `0x965600` |
| 0x1CC..0x2A4 | | collectible counters and CD list, see [Progress](#progress) | `0x693DC0` |
| 0x2CC | u32 + 4 × u32 | food and drugs carried: count, then item hashes | `0x989D70` |
| 0x2E4 | f32 | body size | `0x693FE0` |
| 0x310 | f32 | **discount on vehicle repairs**, clamped to 0–1 | `0x693FE0` |

- **Respect.** The cost of a mission is `RespectMissionUnlock` in
  `gameplay_constants.xtbl`. Starting one takes it from 0xA0 only (`0x6A4A60`);
  a save made during a mission adds it back. In the saves the difference between
  0x9C and 0xA0 grows by exactly 8,000 for each mission or stronghold done: five
  of them between saves 11 and 13 make 40,000. So 0xA0 is never above 0x9C in
  play; raise both to keep it so. No code was found that compares the two.
- **Style.** Loading works the style level out again from the points and
  `style_levels.xtbl`, whose last step is 50,000.
- **Cash.** Between two saves the number of stores owned went from 47 to 49 while
  cash fell by $62,950.
- **Health and notoriety are not saved.** No section function reads or writes the
  player's health or the notoriety table (`0x279AA60`), so there is nothing to edit.

### Weapons carried

A u32 count at 0xCC, then records of 0x1C bytes from 0xD0, with room for nine.
Written by `0x692300`, put back by `human_inventory_restore` (`0x91DD40`).

| At | Type | Contents |
|---|---|---|
| +0x0 | u32 | name hash of the item (`items_inventory.xtbl`) |
| +0x4 | u32 | how many of the item |
| +0x8 | u32 | rounds loaded; not checked against the magazine |
| +0xC | u32 | **reserve ammunition**; loading cuts it to `Max_in_Reserve` of the ammunition in `ammo.xtbl` (at most 5,000). 0x7FFFFFFF means unlimited |
| +0x10, +0x14 | u32 | rounds loaded and in reserve for the second way of firing |
| +0x18 | u8 | 1 on the pistols and submachine guns held as a pair (*inferred* from the doubled magazines) |
| +0x19 | u8 | **1 for unlimited ammunition** (`weapon_has_unlimited_ammo`, `0xB72CE0`) |

Two weapons that share one ammunition share its reserve, and the later record
wins. The hash is that of the name as it is written, with its capitals: two hashes
of the saves, `0x23B1421E` and `0x32C08D00`, are `SKR-9` and `AR50_launcher`. No save
has the unlimited byte set; its meaning rests on the two functions named.

### Abilities won as rewards

`unlockable_reward_apply` (`0x6BBEB0`) writes these values and the save keeps the
values themselves, so they work without the unlock that gave them. Written by
`0x692FD0`, read by `0x694BF0`. "Reward" is what `unlockables.xtbl` gives.

| Offset | Type | Contents | Normal | Reward | Used at |
|---|---|---|---|---|---|
| 0x2E8, 0x2EC, 0x2F0, 0x2F4 | f32 | **share of damage taken** from bullets, explosions, vehicles, fire | 1 | 0.95, 0.85 | `0x97851D`, `0x97DDCC`, `0x9724D1`, `0x97DBD9` |
| 0x2F8 | i32 | **milliseconds sooner** that health starts to return | 0 | 1,000, 2,000 | `0x98515A` |
| 0x2FC | f32 | **extra sprint**, as a share of the normal one | 0 | 2 | `0x9F1A89` |
| 0x300 | u8 | **sprint without limit** | 0 | 1 | `0x9F1850` |
| 0x304 | f32 | **melee damage dealt**, factor | 1 | 1.15, 1.3 | `0x9806D0` |
| 0x308 | f32 | **share of fall damage taken** | 1 | 0 | `0x9990AC` |
| 0x30C | f32 | **firearm spread**, factor on `Player_Spread_Min` and `_Max` | 1 | 0.05, 0.15 | `0x9BC9EE` |
| 0x39CF8 | f32[4] | **how fast notoriety falls**: Brotherhood, Ronin, Samedi, police | 1 | 1.05, 1.15 | `0x55E569` |

*Verified:* each place, both directions and the use are read off the code. In the
saves only the notoriety values differ from normal: 1.15 for the Ronin and the
police, whose unlocks (`Drug_2_half`, `FUZZ_2_whole`) are the only ones of their
kind that are set.

## Homies and phone

A u16 count at 0x17270, a u16 flag, then 12-byte records from 0x17274
(`0x692040`, `0x693BF0`):

| At | Type | Contents |
|---|---|---|
| +0x0 | u32 | hash of the `homies.xtbl` name, **in its own upper and lower case** (the same CRC-32 as elsewhere, without lowering the letters) |
| +0x4 | u32 | rank counter |
| +0x8 | u32 | **state**: 0 not unlocked, 1 can be called, 2 and up called, following or away |

| Name | Hash | Name | Hash |
|---|---|---|---|
| `driveup_homie` | `0x36EE0544` | `Legal Lee` | `0x8D36BBBB` |
| `Aisha` (GOTR) | `0xE29BAF18` | `Pierce` | `0xB0290B77` |
| `Carlos` (GOTR) | `0x860C2B82` | `Shaundi` | `0x799FE13B` |
| `Jane_V` | `0x205F4B56` | `Troy` | `0xD8A69A3B` |
| `Johnny_Gat` | `0xD9CCD24C` | `Tobias` | `0xEFBE1F3A` |
| `Luz` (GOTR) | `0x9B186135` | `Zombie` | `0xBD8FBEA4` |

*Verified:* a homie reward turns 0 into 1 (`0x787380`). Between saves 13 and 16
Johnny_Gat and Legal Lee went from 0 to 1, together with the unlocks `RNArc6` and
`SS03_Heli` that give them. The phone numbers known are a u32 count at 0x379CC and
hashes from 0x379D0; loading only adds them.

## Garage

A u32 count at 0x175D8, then records of 0x434 bytes from 0x175DC with room for
121, and at 0x37270 the next number to give out (`0x692630`, `0x694470`):

| At | Type | Contents |
|---|---|---|
| +0x0 | u32 | 0; a record with another value is skipped |
| +0x4 | u32 | the vehicle's own number |
| +0x8, +0xC | u32 | name hash of the vehicle, number of its variant |
| +0x10 | u8 | flags, open |
| +0x11 | u8[0x40] | parts fitted; the count is at +0x54 |
| +0x5C, +0x414 | | colours and customisation, open |

*Verified* for the count, name and variant: the vehicles that appear between two
saves are those of the unlocks that appear (`RNArc1`, `RNArc2`). A vehicle cannot
be added by changing single values, and its parts must fit the vehicle, so the
records are read only.

## Stores, weapons and unlocks

| Offset | Size | Contents | Order of the bits |
|---|---|---|---|
| 0x39DA8 | 13 bytes | **stores owned** | `shops_sr2_city.xtbl`: 98; GOTR adds five after them |
| 0x3A14F | 4 bits | **melee styles learned** | 0 default, 1 Ronin, 2 Samedi, 3 Brotherhood (`0xE881CC`) |
| 0x3A150 | 19 bytes | **unlocks** | `unlockables.xtbl`: 121; GOTR adds 28 after them |
| 0x3A163 | 8 bytes | **weapons in the crib** | `weapons.xtbl`: 64 |
| 0x39D08 | f32[40] | **discount per kind of store**, 0–1 | `store_discounts.xtbl`: 31 |
| 0x38500 | i32 | **cash waiting in the crib**, in cents | – |

- **Stores.** Loading clears the owned flag of every store, sets it from the bits
  and counts the chains again (`0x694CFA`, `0x9F60C0`); "stores owned"
  (statistic 32) is counted too. *Verified:* 8 to 49 bits over the saves, each new
  one in a hood already taken.
- **Which can be bought.** A store is for sale once its hood is the Saints', by the
  border around the sign at its door (`Ownership_Trigger`). Eight of the 98 are in
  Harrowgate, Mission Beach and Stilwater Nuclear, which no mission hands over, so
  they never are. *Verified* for the three saves of the owner: all 26 owned bits are
  of stores in a hood the Saints hold. *Documented:* the wiki counts 90 stores and
  says the same of the Saints Row district. The checklist lists those 90.
- **The five of Gentlemen of the Row** (bits 98 to 102) are not on the checklist. In a
  save of the stock game the bits are 0 as well, so it could not say whether a store is
  not bought or not there.
- **Weapons in the crib.** The bit is set when a weapon is bought, picked up or won
  (`0x7B2410`, `0x932D72`, `0x6BC049`), and the crib's list is every weapon that has
  it (`0x7B1C49`). GOTR puts other weapons at positions 16, 34, 56, 57, 59, 61 and 63.
  *Verified:* `dual_swords` appears in the save where GOTR's `unlock_dualswords` does.
- **Melee styles.** *Verified* for the first two: the bit of the Ronin style appears
  with `RNArc4`, that of the Samedi style with `SSArc4`.
- **Discounts.** `0x694CC5` reads them in table order. *Verified:* 0.15 stands exactly
  on the eight clothing kinds of the unlock `Crowd_2_whole`. The game
  clamps to 0–1 when it gives one (`0x7B0560`).
- **Crib cash.** Loading cuts it to `Max_Stash` for the number of cribs owned
  (`gameplay_constants.xtbl`: at most $1,000,000, with GOTR $2,500,000; `0x548F00`).
  In the saves it grows and falls back to 0.
- **Unlocks.** Loading (`0x6BD2D0`) marks each unlock as given and carries out again
  only those types whose result is kept nowhere else: weapons and drugs for sale,
  crib customisation discount, gang and gang vehicle customisation, unlimited crib
  ammunition and gang taunts. The number of homies that can follow
  (`HomieSlot1`–`3`, `0x6BCFF0`) and the free drive-up homie (`Escort_1_whole`,
  `0x789431`) are read from the marks themselves. For every other type, a vehicle,
  outfit, homie, crib weapon, discount or ability, the mark alone gives nothing:
  the result has its own place in the save, and the mark stops the game from giving
  it later. Only these marks may be edited; name and type are the same in the stock
  table and in GOTR's:

| Bit | Unlock | What it gives |
|---|---|---|
| 20, 43, 64, 114 | `Drug_1_whole`, `FUZZ_1_whole`, `Snatch_2_whole`, `Diversion_Hitman_ALL` | unlimited ammunition in the crib for shotguns, pistols, submachine guns, rifles |
| 24 | `Escort_1_whole` | the drive-up homie costs nothing |
| 52 | `Mayhem_2_half` | crib customisation 5% cheaper (GOTR 15%) |
| 77, 78, 79 | `HomieSlot1`–`3` | one more homie can follow, each |
| 98, 99, 100 | `Territory1`–`3` | a set of gang vehicles, each |
| 101, 102, 103 | `SSArc3`, `RNArc3`, `BHArc3` | taunts of the Samedi, Ronin, Brotherhood for the gang |
| 118, 119 | `Gang_Bodyguards`, `Gang_Ninja` | gang dressed as bodyguards, as ninja |

**Cheats** are a u32 count at 0x39DC4 and u32 numbers from 0x39DC8 (`0x693450`,
`0x688260`). The count is 0 in every save, and loading drops all of them when one
is unknown, so nothing here is read yet.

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
| 0x17308 | u32 at 0x17304 | 12 bytes | hash; u32 owning team; u8 four flags, see [Open questions](#open-questions) | `neighborhoods.xtbl` | `0x692590` |
| 0x37278 | u32 at 0x37274 | 8 bytes | hash; u8: bit 0 unlocked, bits 1–2 not zero when completed, see below | `sr2_city_missions.xtbl` | `0x692A00` |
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
- **The mission byte** is copied whole in both directions (`0x692A00`,
  `0x6946D0`). Bit 0 unlocked; bit 1 completed; bit 2 completed out of turn in
  somebody else's co-op game; bit 3 finished in co-op; bit 4 set on every
  activity that was started; bit 5 the success script ran; bit 6 its unlocks were
  given. Completing sets bits 1 and 5 and clears bit 2 (`0x69E440`). *Bits 0
  and 1 are verified, bits 2 to 6 read off the code that sets them.*
  The saves hold only 0, 1 and 99 for missions and 0, 1, 17 and 51 for activities.
- **What completing a mission or stronghold gives** happens the first time only,
  which is when bits 1 and 2 are both clear (`0x69E310`, `0x6A4D10`): cash, respect,
  the hood and its unlocks. The unlocks wait until every mission before it is
  completed as well, and are given once, by bit 6 (`0x6A3440`). At the end of each
  mission the game also counts the completed ones and rebuilds the hideout from 11
  and from 22 on (`0x6A7B60`).
- **Unlocked** equals "every `Prereq` of the table is completed" in 1,344 of 1,368
  cases; the 24 others are `em01`, one per save. After a mission ends, `0x6A17B0`
  unlocks each mission whose prerequisites have bit 1. It never locks one again.
  The game does this in play too, not only at the end of a mission: while none
  runs, `sim_frame` lets it look at one record each frame (`0x6A5C23`). A mission
  whose prerequisites an edit completes is therefore unlocked soon after loading.
- **Activity levels:** the level mask is exactly the lowest *levels done* bits in
  every record of every save. The mission record of the same name has 51 when all
  six levels are done.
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
- The **unlocked** bit of chop shops and hitman lists is set on every list with a
  delivery or a kill, in all saves. The **inactive** bit of a script trigger comes
  from the code alone.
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

## In the running game

The functions that write a save say where the running game keeps each of these lists. The addresses are those of the
Steam version, which has 0x0A2DDA9A at 0xE66944 (`[[live]]` of `packages/saints-row-2/world-map.toml`); `[x]` is the
pointer that stands at x. The player is `[0x21703D4]`.

| In the save | Function | First entry | From one to the next | How many | What an entry has |
|---|---|---|---|---|---|
| CDs | `0x692110` | player + 0x13C0 | 4 | player + 0x14B0 | the hash itself |
| totals | `0x692110` | – | – | – | stunt jumps player + 0x14C0, secret areas + 0x14B8, barnstorming + 0x14C8 |
| tags | `0x692760` | `[0x27A3FB4]` | pointer at 0x10, in a ring | – | hash at `[0x4]`; bit 1 of the byte at 0 when tagged |
| script triggers | `0x692B80`, `0xA6EA00` | `[0x2F8E88C]` | pointer at 0x188, in a ring | – | hash 0xC0; bit 4 of the byte at 0x110 when found |
| missions | `0x692A00` | 0x27AC860 | 0xE8 | 0x1450384 | hash 0x4; at 0x8 the byte of the save |
| activities | `0x53C960` | 0x2796E9C | 0xC | 0x279719C | as in the save |
| hoods | `0x692590` | `[0x2526C94]` | 0xA8 | 0x2526C90 | hash 0x40; team 0x4C; bit 6 of the byte at 0x58 when explored |
| races | `0x680A50` | 0x27A5EF8 | 0x24 | 0x2527B2C | hash 0x4; medal 0x10; best time 0x14 |
| hitman lists | `0x63FBE0` | 0xEA1214 | 0xC | 0xEA1210 | `[0]` is the list: its length at 0x173C, and for each target, 0x3CC apart, a byte at 0x74 that is 1 when he is dead |
| chop shops | `0x601260` | `[0x140B178]` + 0x1288 | 0x24 | `[0x140B178]` + 0x133C | from 0x5 on a byte for each vehicle that is still wanted |
| cribs | `0x692D60` | `[0x25274C0]` | 0x19C | u16 at 0x25274B8 | hash 0; bit 1 of the byte at 0x198 while it is locked |
| homies | `0x692040` | 0x29DC238 | 0x3AC | u16 at 0x2528400 | hash 0x24; rank 0xE4; state 0xD8 |
| rewards | `0x6BD280` | 0x27DD0DC | 0xD0 | 0x145A29C | a byte, 1 when given |
| melee styles | `0x6933A3` | – | – | – | bit 0 of the bytes 0x215FF48, 0x215FF78 and 0x215FFA8 |
| stores owned | `0x693207` | `[0x21F2AA8]` | 0xA0 | 0x21F2AA4 | bit 0 of the byte at 0x26; one bit for each in the save |
| weapons in the crib | `0xB74020` | `[0x22D7BCC]` | 0x498 | 0x22D7BD0 | bit 27 of the number at 0xC; one bit for each in the save |

- *Verified* on 2026-12-29 by reading them in a game that was being played, beside its save of seven minutes before: 40
  CDs, 85 missions, 26 activities, 50 tags, 250 triggers, 53 hoods, 28 races, 5 hitman lists, 5 chop shops and 14 cribs
  were the same but for one tag, and the save that was written five minutes later has that tag.
- *Verified* in the same way: 12 homies, 149 rewards and the melee styles. *Inferred* from the functions alone: the stores
  and the weapons in the crib, which the package does not name for that reason.
- Seen only at rest: no mission, race, crib or territory changed while it was looked at. That these change at once in the
  game is inferred from the functions, which write what stands there.
- Two players at once have a second set of mission bytes at 0xC and 0x10 of an entry, which `0x692A00` takes instead while
  they play together. It is not read.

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

## What an edit of each progress record needs

The game takes the records as they are and works out the percentage, the
statistics "stores owned" and "medals", the map and the menus from them again.
What it does not do is give the reward of something it finds done, so an edit
never adds cash, respect, vehicles or unlocks. Take the edit back and finish the item
in the game, and it gives its reward: the game gives each unlock that is not marked as
given yet (`0x6BCD90`).

"With" in the second column means that the record changes only together with the
fields in the third one. `progress.toml` names them in the `mark` of the item, and the
fields themselves take no edit on their own.

| Record | On its own? | What else has to change |
|---|---|---|
| Tag done | yes | nothing; loading counts the tags again (`0x626B80`). Moves the percentage by 0.1 |
| Race medal, best time | yes | nothing; medals are counted from the records (`0x681F00`). After the next race the game also gives the rewards for a complete set of medals (`0x67C8CE`) |
| Hitman list unlocked, target killed | yes | nothing; the save has it only here (`0x63FCE0`) |
| Chop shop unlocked, vehicle wanted | yes | nothing; counted from the bits (`0x5FEA50`) |
| Crib locked | yes | nothing; loading buys or takes back the crib without charging for it (`0x548590`) and counts the cribs again |
| Stunt jump, secret area, barnstorming found | yes | the counter of its kind (0x1D4, 0x1D0, 0x1CC) by one; the game reads it back and does not count again. The editor moves it with the edit |
| CD collected | with | the count at 0x1D8 and one more hash at the end of the list, see below |
| Activity levels done | with | the level mask, always (1 << levels) − 1, see below |
| Stronghold completed | with | the owner of its hood, see below |
| Mission completed | 18 with | the owner of its hood; the other 26 not at all, see below |
| Mission unlocked | no | the game keeps it equal to "prerequisites completed", so it follows `completed` |
| Hood owner | 29 with | `completed` of the mission or stronghold that lists the hood; the other 16 not at all |
| Crib to start at (0x94) | yes | nothing |

The percentage at 0x78, and the counts in the file name, keep their old values
until the game saves again. The game does not read either.

Why these records take more than one value, and which are left alone:

- **CDs.** Loading (`0x693DC0`) looks up the pickup of each hash in the list, counts
  it and takes it out of the world. A hash that belongs to no CD makes the game read
  through a null pointer, so only the hashes of the 50 CDs may be written. The
  list has room for exactly 50, up to 0x2A4, and is zero after the last entry in all
  saves. To add a CD, write its hash after the last one and raise the count; to take
  one out, move the later ones up, clear the last slot and lower the count.
- **Activity levels.** The percentage adds up the levels done (`0x53D020`), while the
  map, the menus and the end of an activity ask the mask (`0x53D650`). Both must say
  the same, and the mask has no gaps: level *n* cannot be done without the ones below
  it. The game's own console command `activity_unlock_levels` (`0x538C40`) marks levels
  the same way: it writes the mask and the number (`0x53D480`) and nothing else. The
  mission record of the same name need not follow. When it says that a fully done
  activity is not complete, the game only treats the next level won there as the first
  completion (`0x6A2CF6`, `0x69E310`). In the saves it is 17 from the first level on
  and 51 at the last. A level gives its unlocks when it is won and not done before
  (`0x539BB0`).
- **Strongholds.** All 14 have one hood each, no unlock, and a success script that
  keeps nothing. Completed (bit 1) and the owner of the hood therefore belong
  together, and nothing else does. With only one of them changed, the hood of a
  finished stronghold could never be won, or a won one would be offered again. Undone,
  the hood goes back to the `Owner` in `neighborhoods.xtbl`. *Verified* on two saves
  before and after `sh_rn_rec_center`: its byte went from 1 to 99 and the owner of its
  hood from 2 to 0, while the hood's flags stayed. An edit writes bit 1 alone; once
  it is clear again, the next win counts as the first and hands over the hood. The
  game asks bit 5 only when a save is loaded into a co-op session: it then runs the
  success script of a completed mission without it once more (`0x6A77D0`).
- **Missions.** 25 of the 44 give unlocks in the stock table (16) or in that of
  Gentlemen of the Row (24): vehicles, outfits, homies, gang customisation. The game
  hands those out only when the mission ends, a vehicle needs a whole garage record,
  and `tss02` to `tss04` also open activities, crib buying, the hideout and the
  recruiting of homies. These are played, not marked. `tss01` is the start of the
  game and done in every save. The other 18 give cash and respect only and
  are like a stronghold: `completed`, and the hood of the 15 that have one. Their
  success scripts keep nothing. The missions that need them are unlocked by the
  game itself, see "Unlocked" above.
- **Territories.** A hood goes to the Saints with the one mission or stronghold that
  lists it, so marking either marks both. 29 hoods belong to the 14 strongholds and
  15 of those 18 missions; the other 16 stay as they are.
- **Races.** A record without a medal has the time 0 in all saves, so taking a medal away
  takes the time with it. A medal without a time occurs in the saves of a real
  game. An edit gives bronze, the least that counts as won.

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

**Editing it** would need no checksum: `profile_load` (`0x6910A0`) reads the three
sizes and blocks and checks nothing. But the game writes the file whenever it saves,
so it must be closed, and a change shows in every playthrough. The levels below
are only a record: at the end of a level the game adds the difference when the new
level is higher (`0x5F5119`), and nothing found starts a diversion from it.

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

**The best rating of each trick** is an i32 from 0 to 9: one to three stars of bronze,
then of silver, then of gold. *Verified* for the offsets, which follow from the list
above, and for 9 as three gold stars, which is what `achievements.xtbl` asks for in
"Surf's Up". *Inferred:* that 1 to 3 are bronze and 4 to 6 silver.

| Id | File offset | Trick | Id | File offset | Trick |
|---|---|---|---|---|---|
| 161 | 0x27C | driveby | 219 | 0x36E | big air |
| 172 | 0x286 | barnstorming | 227 | 0x396 | burnout |
| 180 | 0x2AE | base jumping | 230 | 0x3A5 | two wheels |
| 187 | 0x2D1 | taunting | 233 | 0x3B4 | stoppie |
| 200 | 0x30F | gang kill | 236 | 0x3C3 | wheelie |
| 202 | 0x319 | multi kill | 239 | 0x3D2 | wrong way |
| 204 | 0x323 | one-hit kill | 242 | 0x3E1 | near miss |
| 206 | 0x32D | melee kill | 245 | 0x3F4 | drifting |
| 208 | 0x337 | throwing | 248 | 0x403 | driver bailout |
| 211 | 0x346 | head shot | 251 | 0x412 | hydraulics |
| 213 | 0x350 | nut shot | 254 | 0x421 | windshield cannon |
| 215 | 0x35A | slice 'n dice | 257 | 0x430 | vehicle surfing |
| 217 | 0x364 | gang car | 261 | 0x444 | roadkill |

**What the console trophies count.** The PC game has no trophies, but the statistics are
kept, and `achievements.xtbl` in `common.vpp_pc` names the statistic and the number of
each. These are the ones that no other part of the checklist covers:

| Id | File offset | Type | Statistic | Trophy | Takes |
|---|---|---|---|---|---|
| 0 | 0x5 | f32, s | time played | Still Addicted to tha Row | 180,000 |
| 185 | 0x2C7 | i32 | mugging - people mugged | Stilwater Welcoming Committee | 50 |
| 209 | 0x33C | f32, m | throwing - longest distance | Going the Distance | 30 |
| 280 | 0x485 | f32 | gambling - total money gambled | I'm Not Addicted | 500,000 |
| 281 | 0x48A | i32 | nut shot - total nut shots | Aww Nuts! | 100 |
| 282 | 0x48F | i32 | taunting - total gang members taunted | Trash Talker | 50 |
| 283 | 0x494 | i32 | human shield - total shields taken | Love Thy Neighbor | 50 |

"Soprano" (sing along to the radio) and "Romero's Hero" (the zombie game) have no
statistic in that table, so no file shows whether they are done. "Partners in Crime",
"Duelist", "Pot Luck", "Separated at Birth" and "Confidence Men" are for two players and
stand in the save itself, as the next section says.

## Rewards, clothes and more

Read 2026-12-28 from the tables of the stock game and of Gentlemen of the Row and from the
program; compared with three saves of the mod.

| Offset | Type | What | How it was checked |
|---|---|---|---|
| `0x271C` | u32 | records of the wardrobe that follow, 2,048 at most | 184 |
| `0x2720` | 24 bytes each | u32 `ID` of `customization_items.xtbl`, two u16, then the colors. One garment can have several records | 126 different ones, 124 of which a store of the mod sells; the other two come with a reward |
| `0x37278 + 8n + 4`, bit 3 | bit | the mission was finished by two players | counted by `0x6A7AE0`; 0 in all three saves |
| `0x376BC + 12n + 9` | u8 | one bit for each level of the activity that two players finished | `0x53C770`, `0x53C960`; 0 in all three |
| `0x379CC`, `0x379D0` | u32, u32[34] | the CRC-32 of each number of `cell_phone.xtbl` that was dialled, in the place of its row | three: 911, Freckle Bitch's, TNA Taxis |
| `0x382A8 + 40n + 6` | u8 | the best style of the crib that was bought, from 0 | the purchase at `0x7AA990`; the styles of three cribs cost $18,700 less 15%, which is statistic 12 |
| `0x382A8 + 40n + 0x17 + k` | u8 | the best step of furniture set `k`. Behind the sets that a crib has stand leftovers | the same |
| `0x39CCC` | u8[44] | how often a crime of FUZZ came up, by its `Crime_Type_ID` | 26 of the 32 that are in use, and none of the 12 with level 99 |
| `0x3A150` | 121 bits | which rows of `unlockables.xtbl` were given | 38 |
| `0x3AA16`, `0x3AA1A` | u8, 2 bits each | the number of tracks in `music_store.xtbl`, and for each 0 locked, 1 for sale, 2 owned | the 13 free tracks of the mod are owned, and no other |

- **Row 9** of the unlockables is a reminder and gives nothing. The mod gives something else for 27 of the first
  121 rows and adds 28 behind them. It keeps the order, so one list serves both:
  `progress.toml` has the names of the mod under `[[wording]]`, and `story.toml` what it gives under the same
  title and its conditions under `only_for`.
- **Two rewards** are for something that no other list has: 20 stores held up (row 38) and 10 hostages (row 39).
- **The mod has 279 tracks,** and the byte with their number reads 23. The first 23 and the last 23 share their
  bits, so the checklist has neither.
- **Crib weapons:** `pimp_slap` and `dual_swords` have a bit, but no table of the stock game gives them.
- **Voices, walks and taunts** are kept only as the current choice, and the garage and the cheats have no full number.

*Confidence: verified, but for the two marks for two players, which the program documents and no save here has.*

## What opens when

[`story.toml`](../../packages/saints-row-2/story.toml) says after what each item of the checklist opens.
Nothing in this game can be missed, so no item there ends.

| What | Where it is written |
|---|---|
| Missions and strongholds | `Prerequisites` in `sr2_city_missions.xtbl`, the same in the stock game and with Gentlemen of the Row. The "unlocked" bits of 24 saves agree in all but one mission, Revelation, which code opens instead of the table: the three tapes, then the Julius file, then the call |
| Activities, first level | the success scripts of the third and fifth mission, `tss02.lua` and `tss04.lua`; each further level opens with the one before it |
| Races, chop shops, hitman lists, tags, stunt jumps, secret areas, diversions | one switch in the program, turned on with `tss02` |
| Demolition derby, the special one | the program opens it with level 6 of the derby |
| Cribs | `cribs.xtbl`; buying opens with `tss02` |
| Territories | `Hood` under the rewards in the mission table: each comes with the mission that hands it over |

Why nothing ends: no script and no code locks a mission, a stronghold or an activity again; a hood is not
lost when a pushback is; and the city goes on after the last mission. Two places change for good, the
laboratory of "Burning Down the House" and the top of the Ultor tower, and no collectible is inside either.

Not proven: that CDs and barnstorming are open after the first mission (no switch was found, so they may
open one mission later), and that CD 41, outside the burned laboratory, can still be taken afterwards.

## Who gives which mission

The game does not tie a mission to a person: `sr2_city_missions.xtbl` names a gang
for each and nobody else. The `[[person]]` tables in `story.toml` therefore follow
the story: the person who calls the Boss about the job, or talks it over with them
in the scene before it.

- In "Three Kings" the Boss hands the Ronin to Pierce, the Sons of Samedi to Shaundi
  and the Brotherhood to Carlos (wiki, Wikipedia). Where several people are in the
  scene, the one with that gang is taken.
- Carlos does not hold for the whole Brotherhood arc: he dies in "Red Asphalt". The
  missions after it go to whoever brings them.
- A stronghold is explained by phone, by one voice.

| Person | Missions and strongholds |
|---|---|
| Carlos | `tss01`, `bh01`, `bh03` |
| Johnny Gat | `tss03`, `tss04`, `rn03`, `rn04`, `rn07`, `rn09`, `ep04`; the caverns |
| Pierce | `rn01`, `rn02`, `rn05`, `rn06`, `rn10`, `ss07`, `bh06`; the four of the Ronin, the pagodas |
| Shaundi | `ss01` to `ss03`, `ss05`, `ss06`, `ss08` to `ss11`, `bh05`, `bh09`, `ep02`; the four of the Samedi, the Sommerset apartments, the airport hangars |
| One mission each | Dane Vogel `rn08`, Jessica `bh04`, Maero `bh11`, Dex `em01` |
| Eric Gryphon | `dlc04`, `dlc05` |
| Nobody | `tss02`, `bh02`, `bh08`, `bh10`, `rn11`, `ss04`, `ep01`, `ep03`: the Boss sets out alone, is attacked, or hears of it from the news or a stranger |

*Left out*, because only the wiki names a person: `bh07` and the docks (Pierce) and
Rounds Square (Johnny Gat). *Inferred:* `rn02`, `rn06`, `rn10`, `ss08`, `ss09`, the
trailer park and the student union go to the lieutenant who has that gang. Two sources
give them the gang; that they ask for this very job is in one source or not said.

## What the rewards are

The `reward` texts in `story.toml` are those of the stock game, with what Gentlemen of the Row changes behind them.

| What | Where it comes from |
|---|---|
| Missions | `Unlockables` in the mission table, with the wiki for what each unlock is |
| Activities, levels 3 and 6 | the wiki's list. The level and the reward agree with the unlock names: the randomizer pairs rewards with a CRC-32, and those are the hashes of `Crowd_1_half`, `Crowd_1_whole` and so on |
| Strongholds, territories | the territory from the mission table; bodyguards, ninjas, the three sets of gang cars and more homies at 10, 35, 15, 45, 65, 25 and 50% of the 45 territories, from `Hood_Awards` in `gameplay_constants.xtbl` |
| CDs | a reward for every ten of the 50, from the thresholds in `items_3d.xtbl`; the texts of the game say 50 for the last |
| Races, chop shops, hitman lists, stunt jumps, diversions | the wiki, and a public guide to the rewards of Gentlemen of the Row, which leaves these as they are |

`_half` is the reward of level 3 and `_whole` that of level 6. The number in the name
is the place:

| Unlock | 1 | 2 |
|---|---|---|
| `Crowd` | Hotels and Marina | Suburbs |
| `Drug` | Airport | Hotels and Marina |
| `Escort` | Red Light | University |
| `Fightclub` | Arena | Prison |
| `Fraud` | Factories | Museum |
| `FUZZ` | Projects | Suburbs Expansion |
| `Heli` | Barrio | Trailer Park |
| `Mayhem` | Nuclear Power Plant | Shantytown |
| `Septic` | Suburbs Expansion | Red Light |
| `Snatch` | Chinatown | Downtown |
| `Torch` | Downtown | Apartments |

The place is the wiki's word, not the hash's. The randomizer has no entry for
`Escort_1` and `Fightclub_2`. The free drive-up homie of `Escort_1_whole` stands under
[Stores, weapons and unlocks](#stores-weapons-and-unlocks); other public guides have the
same two homies at the prison, though one puts Legal Lee at level 4.

The territory counts agree with three saves: with 19 territories `HomieSlot2` is set
and `HomieSlot3` is not.

**Gentlemen of the Row** changes many of them. What a card says of the mod is from its own tables, `unlockables.xtbl`,
`sr2_city_missions.xtbl` and those of the activities in its `patch.vpp_pc`, compared with the stock ones on 2026-12-28:

- 13 activities have an outfit, a weapon or a vehicle at level 3, or the 15% that the stock game gives at level 6.
  With those the level 6 has something new too: Luz, the Sonic Boom outfit and the Chainsaw Launcher.
- `Escort_1` has the pimp cane as a third reward, and the mission `ep02` has none.
- 14 missions unlock an outfit or a vehicle more, and `ep02`, `ep04` and `em01` pay more cash.
- `RNArc1`, the motorcycle, comes with `rn09` and not `rn11`.
- `SS03_Heli` and `RO07_Heli` are other things: the homies Mr. Wong, with `rn11`, and Carlos, with `dlc05`. The record
  of Mr. Wong has the name `Legal Lee` still, which is why that one turns on when `rn11` is done. Legal Lee himself is
  no homie in the mod, and the level 3 of the Fight Club at the prison gives a gold Desert Eagle.
- CDs give outfits and barnstorming gives ammunition, at 5, 10, 20, 30 and all 35.
- `stat_unlockables.xtbl` gives Jane Valderama at 30 people mugged and a silenced pistol at 60, where the stock game
  has a paintball mask at 30 and Jane at 50. All races give a platinum UFO.

`diversion_unlockables.xtbl` has the rewards for tricks, the same in both, each with a flag for every trick it asks for:
`Vehicle_Surfing`, `Combat_Tricks` (gang kill), `Driving_Stunts` (big air, wrong way, near miss) and `Combat_TricksGun`
(nine tricks of combat). A flag `max_…` asks for all nine stars and `min_…` for one. *Verified: the texts of the game say
"3 Gold Stars" for the first two, and a save has the rifle of `Combat_TricksGun`, which asks for `max_gang_kill` and eight
`min_…`, with 9 stars in gang kill, 2 in nut shot and in slice 'n dice, and no more than 6 in all but one of the others.*

Everywhere else that the guide reports a change, the card only says that the reward
can differ.

## What raises respect and style

`skills.toml` says how the player raises the two levels at 0x9C and 0xAC. The numbers are
those of the stock tables and shop scripts in `common.vpp_pc` and `patch.vpp_pc`. Of the
numbers below, Gentlemen of the Row changes only the prices of vehicles and cribs.

**Respect.** One function gives it (`0x9DBA90`): it adds the bonus of the style level
(`0x9D55E0`), rounds, and stops at 792,000 earned. Races, tags, hits, chop shops, the
diversions and the end of a mission or an activity call it.

| What | Respect | From |
|---|---|---|
| Activity, levels 1 to 6 | 5,000, 6,000, 7,500, 9,000, 11,000, 14,000 | `Props_Award` in the table of each of the 23 activities, all alike |
| Race, gold, silver, bronze | 2,500, 1,500, 1,000 | `racing_sr2_city.xtbl` |
| Ride with hostages | 300 to 4,000, by car and number of people | `hostage.xtbl` |
| Hit | 200 to 1,000 | `hitman_sr2_city.xtbl` |
| Vehicle for a chop shop, and a full list | 150 to 800, and 1,000 | `sr2_city_chop_diversion.xtbl` |
| Tag | up to 600 | `Props_Reward` in `tagging_options.xtbl` |
| Mission | 100 or nothing | `sr2_city_missions.xtbl` |

The 23 activities bring 1,207,500 together, so a save below 792,000 has levels left to play.
Two saves of the owner at style level 5 (25%) agree with this: between them 5,474 was earned
for five hits, a chop shop vehicle, two tags and two stunt jumps. The hits and the vehicle
make 2,950 in the tables and 3,688 with the bonus, the tags 1,500 at most, and the rest is
left for the jumps, whose respect was not looked up. Whether a finished level brings anything
when it is played again was not tried.

**Style.** Buying gives it (`0x9E1C40`): the price times the `StyleScale` of its kind in
`style_categories.xtbl`, rounded. The shops' own scripts call it.

| What | Points for each dollar | From |
|---|---|---|
| Vehicle, work on a vehicle, song | 0.1 | table and script. After a discount it is less, says the wiki |
| Furniture of a crib | 0.05 | table and script |
| Clothes, jewelry, tattoos | 0.1, *inferred* | the Saints Row wiki alone, so `skills.toml` does not repeat it. The script passes a number of the item itself, which the table of clothes does not have |
| Weapons | none | the call is switched off in the script |
| Food, drugs, liquor | none | the table has 0 |

`style_levels.xtbl` has the ten levels, which begin at 100, 250, 500, 1,000, 1,500, 3,000,
6,000, 12,500, 25,000 and 50,000 points and give 5% more respect each, 50% at the tenth. The
dearest cars of the stock game cost $60,000 at Foreign Power (`car_dealerships.xtbl`), so
eight of them and one for $20,000 make 50,000 points. The wiki has the same figures: 5% a
level, and $500,000 for all ten with just these nine cars. It refuses automated reading, so
what it says is taken from a web search that quotes it.

**Times** are estimates. Crowd Control has levels of 3 to 4 minutes, FUZZ and Mayhem of 3 to 6,
Insurance Fraud of 3½ to 6¾ and Snatch of 4 to 10, by the limits in their tables: just under
five on average. `skills.toml` counts six for a level, with the way there, and one minute for
buying a car. The other activities have no such limit for a whole level, and the time to earn
the money for the cars is not counted.

Not among the levels: the steps of the activities and the diversions, which the checklist has
one by one, and the rank of the homies, which follows from the hoods that are owned.

The checklist has both as `levels`. Marking the respect writes 0x9C only. That is enough,
because a mission costs nothing from there on, and what there is to spend stays true.

## Hoods explored

Bit 0 of the hood byte at `+8` is set once the player has been in the hood, and adds one
to the statistic "neighborhoods explored" (`0x4B1750`). The save has 53 hoods. The sea,
`sr2_cv_ocean01`, has the flag `Unexplorable` in `neighborhoods.xtbl`; of the other 52 only
the penitentiary, where the game begins, has `Explored At Start`. *Verified:* 49 are set in
three saves of the owner, and the four that are not are the sea, the nuclear plant, the
shopping center and the Pyramid, of which the last two lie under the streets.

The checklist counts them as `explored_hoods`. Marking one is not offered: whether the
statistic follows the flag when a save is loaded was not tried. The ways into the Pyramid
are from the Saints Row wiki and a player's answer on supercheats.com.

## Collectible positions

CD positions are `$Navpoint` entries `cds_sr2_city_01` … `_50` in
`cds_sr2_city.cts` (text, `$Pos: <x y z>`). Gentlemen of the Row moves all 50;
its optional `cd_locations_original` restores them. The effective file is
whichever the install loads (patch archive or a Juiced loose file).

## Open questions

1. The hood byte at `+8`. Bit 0 is *explored* ([Hoods explored](#hoods-explored)).
   Bits 1, 2 and 3 are copied from
   three flags of the running game (`0x692590`) whose meaning is not known. Whether
   the Saints ever get the seven land hoods no mission lists is open too:
   Harrowgate, Mission Beach, Athos Bay, Stilwater Nuclear, The Pyramid, Stilwater
   Penitentiary and Hangman's Wharf.
2. The safes at 0x38834 (u32 count at 0x38830, 12-byte records: name hash, a u32,
   and a byte whose bit 0 goes to the safe itself; table `0x27A3040` of the
   safecracking diversion). The count is 0 in all 24 saves.
3. Sections 16 and 18 (world objects, activity instances). Section 17 holds a u32 at
   0x39CB8, 912,844 in every save, and four f32 at 0x3A0C8, always 0: the way
   toward the diversion rewards, by their use.
4. The two weapon hashes without a name, and the numbers of the cheats.

## What the owner must do in game to close them

- Safes: save, crack one safe, save again to a new slot.
- Hoods: finish the last story mission, then save.
- Cheats: enter one cheat code, then save to a new slot.
- Unlimited ammo: get a weapon with unlimited ammo, then save.
