# GTA San Andreas progress checklist (GTA SA true 100%)

Evidence for `packages/gta-sa/progress.toml` and for the positions its map
layers use. The save layout is described in `packages/gta-sa/save-layout.toml`.
No real save, script or map file is committed.

Measured on 2026-12-23 with:

- the owner's two saves, copies of `GTASAsf1.b` and `GTASAsf2.b` (202,752 bytes
  each). Below they are save 1 (16 points) and save 2 (2 points). Save 1 has been
  played on since: on 2026-12-26 it holds 21 points and 19 missions, and still
  adds up;
- the owner's installed `data/script/main.scm` (Steam; 3,079,599 bytes, SHA-256
  `601def3baae766ce6a23e2f0b9b48f6b33c9a64e2fc32eb4f22ddea8b868b0fa`) and
  `data/script/script.img`, read only.

Other sources, by the short names used below:

- **reversed**: [gta-reversed](https://github.com/gta-reversed/gta-reversed),
  `source/game_sa/`: `Stats.cpp`, `eStats.h`, `Pickups.cpp`, `TagManager.cpp`,
  `GangWars.cpp`, `Entity/Entity.cpp`;
- **opcodes**: the San Andreas command definitions of
  [Sanny Builder Library](https://github.com/sannybuilder/library), used to
  disassemble the script. The disassembly covers the whole file without one
  undecodable byte.

Confidence: **measured** means checked on both saves; **script** means read from
the game's own script and not contradicted by the saves, which are too early in
the game to show it done; **reversed** means read from that source.

## The game's own percentage

`CStats::GetPercentageProgress` (reversed, `Stats.cpp`, address 0x5591E0) is
`min(stat 0 / 187 * 100, 100)`. Stat 0, "progress made", is `stats.float[0]` and
counts points. Stat 1 is their total: the script sets it with
`SET_PROGRESS_TOTAL 187` (030D) and both saves hold 187 in `stats.float[1]`. So `game_percent` has `field = "stats.float[0]"`
and `total_field = "stats.float[1]"`: save 1 is 8.56% and save 2 is 1.07%.

Integer stats start at stat 120, so `stats.int[n]` is stat `n + 120`
(GTAMods wiki, Saves (GTA SA), block 16; reversed, `eStats.h`).

## The 187 points

The script command `PLAYER_MADE_PROGRESS` (030C) adds points. It occurs 186
times in `main.scm` and once in the streamed script `valet.scm`, always with the
value 1: 187 awards for 187 points. The checklist has one item per award.

Every award sets a global of its own, or increases its strand's counter, a few
commands from the award itself. The save stores all globals;
`script.global[n]` is the variable at byte offset `4 * n`. "Block" is the
number of the mission script in `main.scm`.

| Category | Items | State read from the save | Award in the script |
|---|---|---|---|
| Missions: Los Santos | 26 | strand counters `[448]`, `[452]`, `[453]`, `[454]`, `[455]`, `[456]`, `[458]` | blocks 11 to 34, 37 and 38; each passed mission adds 1 to its strand's counter |
| Missions: The Badlands | 7 | `[493]`, `[491]`; Catalina's robberies `[714]` to `[717]` | blocks 39 to 47; the robberies can be played in any order and have a flag each |
| Missions: San Fierro | 25 | `[541]` to `[546]` | blocks 49 to 74, without 71 |
| Missions: The Desert | 9 | `[593]` | blocks 75 to 83; Learning to Fly is the pilot school |
| Missions: Las Venturas | 18 | `[597]` to `[600]` | blocks 84 to 101 |
| Missions: Return to Los Santos | 9 | `[626]`, `[627]`, `[629]` | blocks 102 to 112 |
| Races | 27 | flags `[2300]` to `[2326]` in race order | block 35, first win of each race |
| Schools | 3 | `[86]` driving, `[1969]` boat, `[2201]` bike | blocks 71, 119, 120 |
| Vehicle jobs | 6 | `[1491]` taxi, `[1487]` paramedic, `[1489]` firefighter, `[1488]` vigilante, `[8239]` freight, `[1991]` pimping | blocks 121 to 124, 126, 127 |
| Assets | 6 | `[1492]` trucking, `[1493]` quarry, `[1900]` valet, `[1992]` to `[1994]` couriers | blocks 117, 118, `valet.scm`, 131 |
| Stadium events and challenges | 5 | `[1941]` Blood Ring, `[90]` Kickstart, `[1801]` Chiliad, `[2795]` BMX, `[2796]` NRG-500 | blocks 128, 129, 132, 133 |
| Gym fighting styles | 3 | `[8153]`, `[8154]`, `[8158]` | blocks 114 to 116 |
| Shooting range | 4 | `[1861]` counts rounds won; a point after every third | block 113 |
| Import/Export | 3 | `[1093]`, `[1105]`, `[1117]` | main script, see below |
| Properties | 32 | sale pickups, handles in `[1685]` to `[1716]` | block 134, one award per purchase |
| Collection awards | 4 | `[1519]` tags, `[1518]` snapshots, `[1517]` horseshoes, `[1516]` oysters | main script `COLLS`, when a set is complete |

Details that are easy to get wrong:

- Some counters move by more than one per award. House Party is played in two
  parts and brings its counter to 5; Jizzy's mission brings its counter from 1
  to 3; End of the Line is played in three parts and awards its point at 5. The
  items test the value after the award.
- A flag may later change from 1 to 2 (freight, for example, sets 2 once its
  reward script has started), so an item is done when its flag is not 0.
- The import/export board is the array `[1076]` to `[1117]`. Its first six
  entries are display vehicles. Each exported vehicle goes into the first free
  entry, and after every fifth the script appends a reward vehicle. The rewards
  after 10, 20 and 30 vehicles are models 555, 451 and 541, at entries 17, 29
  and 41, and only these award a point.
- Mission names are the game's own, checked against `text/american.gxt`.

**Proof on the saves (measured).** Evaluated on save 1, exactly 16 of the 187
items are done: 14 missions, the Los Santos gym move and all tags. Stat 0 is 16,
and stat 147, missions passed, is 14. On save 2 exactly 2 are done, stat 0 is 2
and stat 147 is 2.

**Check at run time.** These categories have `counts_toward_game_percent`. When
their done items do not add up to stat 0, the save was written with another
script (a mod that moves the globals, or a later version), and the engine
reports all of them as unknown with the reason instead of guessing.

## Collectibles

| Category | Items | State | Count checked against | Confidence |
|---|---|---|---|---|
| Gang tags | 100 | `tags[i]` at least 229 | the award "all tags" | measured |
| Snapshots | 50 | pickup of handle `script.global[2932 + i]` is gone | `stats.int[111]` (stat 231) | measured, none taken yet |
| Horseshoes | 50 | pickup of handle `script.global[2882 + i]` is gone | `stats.int[121]` (stat 241) | measured, none taken yet |
| Oysters | 50 | pickup of handle `script.global[2982 + i]` is gone | `stats.int[123]` (stat 243) | measured, 11 of 50 |
| Unique stunt jumps | 70 | `stunt_jump[i].completed` | stat 145, jumps done | measured, 2 of 70 |

**Tags.** The game counts a tag as sprayed when its paint is above 228 of 255
(reversed, `TagManager`, `ALPHA_TAGGED`, `UpdateNumTagged`). Save 1 has 95 tags
at 255 and five at 240 or 248. All 100 count as sprayed, which the save confirms:
its award for all tags is set. The earlier rule "255 means sprayed" was wrong.

**Snapshots, horseshoes and oysters.** The script creates each kind with its own
command (0958, 0959, 095A), 50 calls each, and stores the handle of each pickup
in consecutive globals. A handle is the pickup's slot in its low 16 bits and the
slot's reference number in its high 16 bits; the game treats a handle as dead
when the slot's reference number (`pickup[].index`) no longer matches
(reversed, `CPickups::GetActualPickupIndex`, 0x4552A0). Collecting a pickup sets
its `type` to 0. So an item is collected when its slot has another reference
number or type 0.

- Save 1: 39 oyster handles are live and 11 are gone; stat 243 is 11. All 50
  horseshoes and 50 snapshots are live and their stats are 0.
- Save 2: all 150 are live and all three stats are 0.
- For every live handle in both saves, the slot's model (953, 954, 1253) is the
  right one and its position (`x` and `y`, signed, in eighths of a unit) equals
  the position the script gives for that call. There is no mismatch.

This replaces the position matching once planned here: the handle names the item
directly, with no tolerance and no need of the map files. If the number of
collected items ever differs from the stat, the category reports its items as
unknown.

**Names.** Each item is named after the smallest zone of the game's `info.zon`
that contains it, as `text/american.gxt` calls it, with its number.

## Gang territories

Not part of the 187 points, and not permanent: gangs can take a zone back.

`CGangWars::UpdateTerritoryUnderControlPercentage` (reversed, `GangWars.cpp`,
0x443DE0) counts a zone as held when its Grove Street strength is above the
Ballas and Vagos strengths together, and as another gang's when one of those two
is stronger than the other. The strengths are `zone.pop[n].gang_1`, `gang_0` and
`gang_2`.

53 zones have a strength for one of the three gangs, the same 53 in both saves
and in the script's own setup (command 076C). Four more, `ELCO1`, `ELCO2`,
`LMEX1A` and `LMEX1B`, belong to the Vagos for a time: a phone call after the
third of Catalina's robberies gives them away, and block 109 (Los Desperados)
gives them back to the Aztecas (script). They are not in the checklist. In both
saves 11 are held, stat 236 (territories held) is 11, and
`gang_wars.current_territories` is 0.2075, which is 11 / 53 (measured). The
stat is not used as a run-time check, because the game refreshes it only at
certain moments and it can lag behind the zones.

## Positions

Each checklist category with a place in the world has a codec
(`crates/sa-mod-manager-gta-sa-codec`, `positions`). The codecs read the
installed files each time and hold no coordinates.

### Collectibles

In the order the save numbers the items, so the map gives them to the checklist
items only when the counts are equal. Checked against the installed files:

| Category | Source | Check |
|---|---|---|
| Snapshots, horseshoes, oysters | the 0958, 0959 and 095A calls in `main.scm`, in script order | 50 each; equal to the saved pickup positions of the same handles |
| Unique stunt jumps | the 70 `ADD_STUNT_JUMP` (0814) calls; the first two arguments are the centre of the start box | equal to the centre of the start box in all 70 records of both saves |
| Gang tags | objects whose model has flag 0x100000 in the `.ide` files, in the order of the `IPL` lines of `data/gta.dat` and of the instances in each file | exactly 100. The game numbers tags as it creates the objects (reversed, `CEntity::SetModelIndexNoCreate` calls `CTagManager::AddTag`). The saves hold no tag position, so the order is **reversed** and not measured |

### Everything else

These codecs name the checklist item of each position. All of it is **script**:
read from the disassembly of the installed `main.scm`, and the codecs give the
same places. An item whose place is not found is left out, and the map names it.

How the main script starts a mission: a named script (`SCRIPT_NAME`, 03A4) waits
until the player is at a start marker (`LOCATE_CHAR_ON_FOOT_3D`, 00FF, or
`LOCATE_CHAR_ANY_MEANS_3D`, 00FE), shows the title (`PRINT_BIG`, 00BA, with a text
key) and launches the mission (0417). The marker is a point, or three globals that
the script sets once (0005). The place of a mission is the last marker before its
title. The text keys were matched to the mission names in `text/american.gxt`.

| Category | Source | Items |
|---|---|---|
| Missions | the marker before the title, in the script of each strand; Catalina's robberies in the script of her first mission (`CATALIN`), which offers the four places | 94 of 94 |
| Races | High Stakes, Wu Zi Mu, Farewell, 8-Track and Dirt Track: as for missions. The other 22: the tournament marker (script `TRACE`) that offers them. The race script (`CPRACE`) has the first and last race of each tournament | 27 of 27 |
| Schools | driving: the marker before the title `FAR_1`; boat and bike: the only marker of `BSCHOO` and `BIKES` | 3 of 3 |
| Assets | trucking and quarry: the marker before the title. Couriers: in `ODDVEH`, the marker asked for after the vehicle (models 481, 463, 462). Valet: the only marker on foot of the script `VALET` in `data/script/script.img` | 6 of 6 |
| Stadium events and challenges | the marker before the title | 5 of 5 |
| Import/Export | the export board, an object (029B) that `IMPEXPM` creates | 3 of 3, one place |
| Properties | the sale pickups (0517 and 0518), by the global that keeps the handle, `[1685]` to `[1716]` as in the checklist | 32 of 32 |
| Girlfriends | the jump table (0871) with six cases in `GFAGNT`: where each is met, in front of her home. Its case number is the index of the statistic | 6 of 6 |
| Gym fighting styles | the only door outside of the interiors `GYM1`, `GYM2` and `GYM3` (`enex` sections of the `.ipl` files). The script starts the gym missions in the same interiors | 3 of 3 |
| Shooting range | a door of an Ammu-Nation with a range, see below | 4 of 4, one place |
| Gang territories | the centre of the zone in `data/info.zon`; an item's id is the zone's name in small letters | 53 of 53 |

Details:

- **House Party and Jizzy** have two starts, for their first and second part. They
  are placed at the first: the Burger Shot, and the garage in Doherty.
- **The shooting range** is in every Ammu-Nation whose interior is `AMMUN1`,
  `AMMUN2` or `AMMUN5`: seven shops. The script keeps one count for all, so any will
  do. An item has one place, so the four are at the first door of the first range,
  the shop in Market, Los Santos. The script lists the ranges by a point inside
  (`SHOOT`), and the nearest `enex` door in an interior names the shop.
- **Starts inside a building**, such as the casino offices, have the coordinates of
  the interior. Those the codecs use stand over their own building, within 90 units
  of its door. Interiors that stand elsewhere (gyms, Ammu-Nations) are placed by
  their door.
- **Vehicle jobs have no place.** The script (`R3`) starts them when the player is in
  a vehicle of the right model, wherever that is. The **collection awards** have none
  either.

**Another script.** The rewritten `main.scm` of the mod "Storyline Improvement"
(3,220,376 bytes) has other offsets and was compiled with rounded numbers. The
script codecs find the same items in it, each within 0.01 units.

A script or level without any of a category's items is an error that names the
file.

## Girlfriends

They award no point, so their category is outside the game's percentage. Statistics
252 to 257 (`stats.int[132]` to `[137]`) are the progress with Denise, Michelle,
Helena, Barbara, Katie and Millie, 0 to 100. The names are the game's own
(`STAT252` to `STAT257` in `text/american.gxt`). Both saves hold 0 in all six, so
that 100 is the end is *documented* and not measured. A girlfriend who is dumped or
killed can no longer reach it.

## Not in the checklist

- **The triathlons, arcade records and gold medals of the four schools** award no
  point of their own and have no proven state here.
- **Burger Shot deliveries** were listed here by mistake: to our knowledge they are
  the Las Venturas courier missions, which count and are in the checklist. The
  script has not been read to confirm it.
- **Rampages (stat 168) and hidden packages (stat 321)**: the stats exist, but
  the script has no command that creates either.
- **Tags sprayed (stat 322)** reads 0 in save 1, where all 100 tags are done, so
  it is not used.
