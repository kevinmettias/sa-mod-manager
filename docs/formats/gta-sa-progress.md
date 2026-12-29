# GTA San Andreas progress checklist (GTA SA true 100%)

Evidence for `packages/gta-sa/progress.toml` and for the positions its map
layers use. The save layout is described in `packages/gta-sa/save-layout.toml`.
No real save, script or map file is committed.

Measured on 2026-12-23 with:

- the owner's two saves, copies of `GTASAsf1.b` and `GTASAsf2.b` (202,752 bytes
  each). Below they are save 1 (16 points) and save 2 (2 points). Save 1 has been
  played on since: on 2026-12-26 it holds 21 points and 19 missions, and still
  adds up;
- the **finished save** (2026-12-26): a save with 187 of 187 points that came with
  a mod in the owner's library;
- the owner's installed `data/script/main.scm` (Steam; 3,079,599 bytes, SHA-256
  `601def3baae766ce6a23e2f0b9b48f6b33c9a64e2fc32eb4f22ddea8b868b0fa`) and
  `data/script/script.img`, read only.

Other sources, by the short names used below:

- **reversed**: [gta-reversed](https://github.com/gta-reversed/gta-reversed),
  `source/game_sa/`: `Stats.cpp`, `eStats.h`, `Pickups.cpp`, `TagManager.cpp`,
  `GangWars.cpp`, `Entity/Entity.cpp`, `StuntJumpManager.cpp`, `TheZones.cpp`,
  `EntryExitManager.cpp`, `Entity/Ped/PedSaveStructure.h`;
- **opcodes**: the San Andreas command definitions of
  [Sanny Builder Library](https://github.com/sannybuilder/library), used to
  disassemble the script. The disassembly covers the whole file without one
  undecodable byte.

Confidence: **measured** means checked on the saves; **script** means read from
the game's own script and not contradicted by the saves; **reversed** means read
from that source.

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

On the finished save every one of the 187 items reads as done, stat 0 is 187, all
100 tags, 150 pickups and 70 stunt jumps are done, and 52 of 53 territories are
held (stat 236 is 52). So the state of all but the first two missions, which
every save has done, was seen both not done and done.

**Check at run time.** These categories have `counts_toward_game_percent`. When
their done items do not add up to stat 0, the save was written with another
script (a mod that moves the globals, or a later version), and the engine
reports all of them as unknown with the reason instead of guessing.

## Collectibles

The game numbers them from 0, and so do the ids. Their names count from 1, like those
of the other games.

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

They count only while `gang_wars.enabled` is set (`counts_while`). The script switches the wars
on (command 0879) in Doberman, off in The Green Sabre and on again after Home Coming; the eleven
zones that Grove Street holds in a new game are nobody's doing before that.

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
| Unique stunt jumps | the 70 `ADD_STUNT_JUMP` (0814) calls: the middle of the start box, and of the landing box as the end | equal to the two boxes in all 70 records of both saves, see "Stunt jumps" |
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
| Gold medals | the school they are won at. The pilot school is where Learning to Fly starts | 33 of 33 |
| Triathlon | the first of the two markers of `TRI` | 1 of 1 |
| Girlfriends | the jump table (0871) with six cases in `GFAGNT`: where each is met for a date, in front of her home. Michelle, Helena, Barbara and Katie are met elsewhere at first, which their story window says. Its case number is the index of the statistic | 6 of 6 |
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
- **Vehicle jobs** have places where their vehicle is found, see "Vehicle jobs", and
  so has **burglary**, see "Burglary". The
  **collection awards** have no place.

**Another script.** The rewritten `main.scm` of the mod "Storyline Improvement"
(3,220,376 bytes) has other offsets and was compiled with rounded numbers. The
script codecs find the same items in it, each within 0.01 units.

A script or level without any of a category's items is an error that names the
file.

### Stunt jumps

`ADD_STUNT_JUMP` has 16 arguments: the middle of the start box (3), half its size (3), the middle of the
landing box (3), half its size (3), the place of the camera (3) and the reward. The Sanny Builder library names
them so. The game keeps the two boxes by their lowest and highest corner (reversed, `CStuntJump`), and in all 70
records of both saves these are the middle less and plus the half size, the camera and the reward are the
same (measured, largest difference 0.0002). So the start shown is the middle of its box.

The jump begins when a vehicle, not a boat or an aircraft, passes the start box at 20 units a second or more
(72 km/h). It counts when the vehicle is in the landing box before it touches anything again (reversed,
`CStuntJumpManager::Update`): the box is where it has to come down. Between the two middles lie 11 to 143 units.
One jump, the 49th, has its landing box around its start, so it has no end of its own.

### Vehicle jobs

The script `R3` starts a job when the player is in a vehicle of the right model, wherever that is (script):

| Job | Vehicles |
|---|---|
| Taxi driver | taxi 420, cabbie 438 (`IS_CHAR_IN_TAXI`) |
| Paramedic | ambulance 416 |
| Firefighter | fire truck 407; not the one with the ladder, 544 |
| Vigilante | `IS_CHAR_IN_ANY_POLICE_VEHICLE`: police cars 596 to 599, HPV1000 523, enforcer 427, S.W.A.T. 601, FBI rancher 490, FBI truck 528, rhino 432, barracks 433 (reversed, `CVehicle::IsLawEnforcementVehicle`), and the hunter 425 |
| Freight train | freight 537, brown streak 538 |
| Pimping | Broadway 575 |

`gta-sa.vehicle-job-positions` gives each job up to twelve places at which such a vehicle is found, under the id of
the same item. Those in the part of the map that is open from the start come first, then San Fierro, then Las
Venturas and the desert (the outlines of "Closed areas"). Within a part the surest come first. Places in a
military zone are left out, and vehicles within 100 units of each other are one place.

**Parked cars** are the game's car generators. There are two kinds:

- The main script makes 211 (`CREATE_CAR_GENERATOR`, 014B, and 09E2 with a number plate) and switches them
  (`SWITCH_CAR_GENERATOR`, 014C): 0 is off, more than 100 is without end. Only those count that no command ever
  switches to less, neither by their global nor by an array that holds it. That leaves out the ranger in El Quebrados, which
  Barbara lends, and the rhinos and hunters, which are rewards. The game parks these whatever else is parked
  (reversed, `bIgnorePopulationLimit`; the flag is set in both saves). In both saves the ten that the codec uses are
  on, at the places the script gives.
- The binary placement files in `models/gta3.img` hold 1,043, always on: the count is at byte 20, the offset at byte
  60 and an entry has 48 bytes (reversed, `tBinaryIplFile`, `CFileCarGenerator`): `x`, `y`, `z`, heading, model, two
  colours, flags, chance of an alarm, chance of locked doors, two delays. The game parks no more than five cars at
  a time by day and ten by night unless flag 2 is set, so these are a little less sure. The text files have a
  section `cars` with the same columns; in the installed game it is empty. Files that are not called `_stream` come
  and go with the story and are not read.

**Trains** stop at the points of `data/paths/tracks.dat` whose fourth number is not 0. There are six, and each lies in
the zone that the game names after a station: Unity, Market, Cranberry, Yellow Bell and Linden, and the Sobell Rail
Yards. Five of them are within 20 units of the stations in the game program (reversed, `CTrain::aStationCoors`).

**Taxis** are parked nowhere. They are part of the traffic, and the game loads one before any other car wherever the
traffic of a zone has them (reversed, `CStreaming::StreamOneNewCar`). `popcycle.dat` and `cargrp.dat` say how
often: at noon on a weekday one car in seven in a business district, which also has the most cars of all kinds of
zones, one in nine or fewer elsewhere, and none in gang land and the country (computed from the two files). So the job is at the districts whose zones the
script makes business districts (`SET_ZONE_POPULATION_TYPE`, 0767, type 0), in the middle of the largest zone of each.
This is a likely place and not a sure one.

What the codec finds in the installed game, against the lists of public wikis (gta.wiki, grandtheftwiki.com):

| Job | Places | Known as |
|---|---|---|
| Paramedic | 8 | the eight hospitals: two in Los Santos, one in San Fierro and Las Venturas, and Montgomery, Angel Pine, Fort Carson and El Quebrados |
| Firefighter | 3 | the fire stations of the three cities |
| Vigilante | 1 | the police station of Las Venturas, 13 cars, each locked one time in four. The game parks no police car in the other cities |
| Freight train | 6 | the stations above |
| Pimping | 1 | the gas station in Idlewood |
| Taxi driver | 10 | the business districts |

### How far a job is

The save also has how far the player came with a job that is not finished. The checklist tells it as "So far", and the
names are the game's own, `STAT157` for example (script).

| Item | Number | What it counts |
|---|---|---|
| Vigilante, Paramedic, Firefighter | `stats.int[37]`, `[38]`, `[39]`, stats 157 to 159 | the highest level finished, "Highest Paramedic Mission level". All 12 have to be done in one run, so a new run starts at 1 again |
| Pimping | `stats.int[90]`, stat 210 | the same for its 10 levels |
| Taxi driver | `script.global[180]` | fares of all runs together, of 50 |
| Trucking | `script.global[8159]` | deliveries, of 8 |
| Quarry | `script.global[8171]` | missions, of 7. It starts again from 0 once all are done |
| Shooting range | `script.global[1861]` | rounds of all four weapons, three each |
| Import/Export | `stats.int[93]`, stat 213 | vehicles delivered for all lists. The script pays for a list at 10, 20 and 30 |

`script.global[180]` was seen to count: 0 in one save of a real game and 11 in the next (measured, 2026-12-27).

### Burglary

Block 125 (`BURGJB`) is a job like the ones above, but it awards no point, so its category is outside the game's
percentage. It starts in any Boxville of model 609, the black one, with the key for vehicle missions, from 20:00
to 6:00. Nothing of the story has to be done first (script).

| Field | What it holds |
|---|---|
| `script.global[1490]` | 1 once the job is finished |
| `script.global[1790]` | what all loads were worth so far, in dollars |
| `script.global[1791]` | how many items they had |

A load of n items is worth 20·n·n dollars: one item $20, ten $2,000 and 23 already $10,580. The job is finished with the
first load that brings `[1790]` to 10,000. The reward is `player_info.infinite_run`, sprinting without getting tired,
and $3,000. The van is not unloaded while the player is wanted, and once a sleeper has noticed him he has ten seconds to
leave the house (script).

`gta-sa.burglary-positions` gives the three vans that the script parks for it, each with the garage that takes the loot
as its end:

| Van | Garage in the `.ipl` files | From the van |
|---|---|---|
| Ganton, near the gym | `burg_lk` in Playa del Seville | 537 units |
| Doherty | `brgSFSE`, beside it | 16 units |
| Las Venturas, in Pilgrim | `vgElock`, beside it | 14 units |

The van in Ganton is switched off while the mission Home Invasion runs, and on again after it. So a car generator counts
here although a command switches it off, when the same part of the script switches it on again.

`gta-sa.burglary-house-positions` gives the houses. There are two kinds:

- 71 models of buildings have a door in the model itself (a 2dfx entry of type "enter and exit"), with the flag 4096
  among its flags: open only while the job runs. Every placement of such a model, in the text and in the binary
  placement files, is a house. Most of these doors have the hours 23 to 6.
- 36 rows of `enex` in the text files of San Fierro have the same flag. 32 of them are open from 20 to 6, four from 23.

Together these are 569 houses in the installed game. That the hours in the files are the hours in the game was not tried.

## Girlfriends

They award no point, so their category is outside the game's percentage. Statistics
252 to 257 (`stats.int[132]` to `[137]`) are the progress with Denise, Michelle,
Helena, Barbara, Katie and Millie, 0 to 100. The names are the game's own
(`STAT252` to `STAT257` in `text/american.gxt`). Saves 1 and 2 hold 0 in all six; in
the finished save four stand at 100, Denise at 96 and Millie at 97 (measured). A
girlfriend who is dumped or killed can no longer reach it.

The script works with a number of its own, `script.global[359]` to `[364]`, and
writes the statistic from it (script `GFAGNT`; equal to the statistics in the
finished save). Bits 0 to 5 of `script.global[406]` say which of them CJ has met
(script: the game's own debug commands name the girl of each bit; all six are set
in the finished save and none in the others). At the first meeting the script
writes her number anew; before it, saves 1 and 2 hold 15 for Denise, 20 for Millie
and 0 for the others, beside statistics of 0 (measured). In a save early in the story,
with Denise met and dated, the script's number was 12 while her statistic still read 0
(measured). So the percentage that is shown beside a name is the script's number, and
only for one CJ has met. The number is -100 when she
has left and -999 when she is dead. Both fields are read without a sign, so only
100 itself is done. An edit of either field writes both, unless CJ has not met her
or the script's number is one of those two.

## Gold medals of the schools

They give no point, so their category is outside the game's percentage. Each school
keeps its results in globals (script: the texts and comparisons of the school's own
mission block; measured: all 33 stand at gold in the finished save and at nothing in
the others).

| School | Block | Results | Gold |
|---|---|---|---|
| Driving, 12 tests | 71 | best score of each test, `[91]`, `[92]`, `[94]`, `[96]` to `[98]`, `[100]` to `[103]`, `[105]`, `[107]` | 100 |
| Pilot, 10 tests | 83 | best score, `[1942]` to `[1951]` in test order | 100 |
| Bike, 6 tests | 120 | best score, `[2164]` to `[2169]` | 100 |
| Boat, 5 tests | 119 | three flags for each test, bronze, silver and gold, from `[1970]`; the best results themselves are in `[1963]` to `[1967]` | gold flag 1 |

A score of 70 is bronze and one of 85 is silver. The scripts give the vehicles for
all bronze, silver and gold medals when a visit to the school ends, from the scores,
and note it in flags of their own (for the driving school `[7417]` to `[7419]`).

## Triathlon

"Beat the Cock!" (block 130) can be run in Los Santos and in Las Venturas. The script
sets `[1806]` to 1 at the first win of either (script; 1 in the finished save).
`[1812]` is only the course that was run last. So the save tells that a triathlon was
won, and not which: the checklist has one item, at the start that the script `TRI`
asks for first.

## Districts

`gta-sa.areas` reads `data/info.zon` and `text/american.gxt`. The zone file has 378
boxes, all of one kind, and each names a text key; there are 169 different keys, and
the installed text file has a name for all of them. A name is found by the CRC-32 of
its key in capitals, without the last inversion, in the `TKEY` table of `MAIN`.
Cities and counties are in the list too, so a place without a district of its own
gets the name of its city or county. A neighbourhood names the city (`LA`, `SF`, `VE`)
whose box is around its middle, so that the boundary of a city follows its
neighbourhoods: the box itself reaches far out to sea. A county stays the box it is.

- The game takes the zone with the smallest width plus depth that holds the point
  (reversed, `CTheZones::FindSmallestZoneForPosition`, 0x572360); this program takes
  the one with the smallest surface. Over a grid of 90,000 points of the whole map
  and at all 556 markers the two give the same name (measured).
- The game also tests the height, which a map has not. Only one pair of zones lies on
  top of each other, and both have the same name.
- 555 of the 556 markers get a name. One oyster lies in the corner of the map where
  the file has no box; the game calls that place San Andreas.
- For the 100 tags, 150 pickups, 70 stunt jumps and 53 territories the names are those
  the checklist already had.

## What opens when, and what ends

[`story.toml`](../../packages/gta-sa/story.toml) says after what each item of the checklist opens and what
ends it. It was read from `main.scm`, the engine (gta-reversed) and, as a second opinion, guides.

| What | How the game decides it |
|---|---|
| Missions | each contact has a counter of finished missions, and its script tests the counters of the others before it offers the next one |
| Catalina's robberies | the first is offered at one place, the other three at her hut, which waits for the scene with Cesar at the trailer park |
| Breaking the Bank | asks for Millie's key card: she gives it at 35% of her own progress, and it can be taken from her place when she has left or is dead |
| End of the Line | more than 34% of the 53 districts, which is 19 |
| Schools | driving, boat and bike school with one call after Deconstruction; the pilot school with the airfield, after Verdant Meadows |
| Closed parts of the map | four stars on foot or in a vehicle, not while swimming: San Fierro, Whetstone and western Flint County until The Green Sabre; Las Venturas, Bone County and Tierra Robada until Yay Ka-Boom-Boom. What lies or starts there opens with that mission here, each collectible by its own place |
| Shooting range | shut from the second mission until Doberman; the third weapon asks for the first unlocked city, the fourth for the second |
| Races of the tournaments | one call after the driving school and Verdant Meadows |

Only two things can be lost for good: **Denise and Millie**. Their progress is `-100` when they have left and
`-999` when they are dead, and they never come back. Nothing decides when that happens, so the checklist says
"at any time" and does not put them before a mission. The other four return.

Two things pause. The Green Sabre gives all 53 districts to the enemy and stops the gang wars; Home Coming
starts them again. The robberies wait while the story is in the city.

Not proven: guides disagree whether tags count before Tagging Up Turf (nothing in the script or the engine
locks them, so they are open from the start), and some calls come an hour of game time after the mission
that is named here.

## What each item brings

The `reward` of [`story.toml`](../../packages/gta-sa/story.toml) is **script** throughout, but for the pay of the
stunt jumps and the collectibles, which is **reversed**. A later save of the game in save 1 shows four of them (**measured**): with 8-Track
the Monster and the Hotring Racer are on, and no other car generator has changed; with the jobs CJ is fireproof, never
tires, and is paid by prostitutes. The sums of money were not checked.

| What | Where it stands |
|---|---|
| Money | `ADD_SCORE` (0109) behind the text for a passed mission |
| Respect | `AWARD_PLAYER_MISSION_RESPECT` (0998). The points are those of the missions alone, which is one part of the total respect. The text on the screen names no number, and the number handed to it is wrong for five missions: Robbing Uncle Sam (10 for 5), Up, Up and Away! (0 for 25), A Home In The Hills (4 for 40), Cut Throat Business (4 for 50) and Beat Down on B Dup (10 for 40) |
| Vehicles | `SWITCH_CAR_GENERATOR` (014C) with 101. Only those count that the first script switches off (0): a few missions put parked vehicles away and bring them back |
| Money by the day | `CREATE_PROTECTION_PICKUP`: $10,000 for the airfield, $8,000 for the showroom, $5,000 for Zero's shop, $2,000 each for trucking, the quarry, the valets and the couriers. It piles up to one day's money |
| Gang districts | the script `TCASH` pays $50 a day for each percent of the 53 districts, and $100 once both other cities are open (stat 181 above 1); a district is 1.9%. The money waits in front of the Johnson House and piles up to $10,000 |
| Races | each first win of the 25 races on the streets and in the air adds one to `[2330]` and pays $10,000; the one that brings it to 25 pays $1,000,000. High Stakes, Low-Rider pays $1,000, Wu Zi Mu $5,000 and Farewell, My Love nothing, but they count |
| Schools | the driving school compares the best score of each test with 70, 85 and 100, and so does the pilot school; the other two keep a flag for each medal |
| Export lists | the price of the car and, with the 10th, 20th and 30th, $50,000, $100,000 and $200,000 more. The ten models of each list are set where the board is filled |
| Collections | four weapons each for tags, snapshots and horseshoes, made with `CREATE_PICKUP_WITH_AMMO`; the tags also change the weapons of the gang. The program pays $100 for each snapshot, horseshoe and oyster and $100,000 more for the last of a kind, and a horseshoe adds 20 of 1,000 to the luck (`Pickups.cpp`, reversed) |
| Girlfriends | the car at 50%, the gift at 100%. Barbara switches the penalties of an arrest off and Katie those of a death, for as long as they are with CJ |
| Stunt jumps | $500 each, as the script registers them; the program pays $10,000 for the last (`StuntJumpManager.cpp`) |

- `gta-sa.reward-vehicle-positions` gives the place of each vehicle with the items that bring it, for the map: the
  models that a script gives, among the generators it switches on one by one.
- Each of these vehicles stands in the block of car generators of both saves, with the model and the place of the
  script. In save 1 the Savanna of Cesar Vialpando is on, which is done there, and all others are off; in save 2
  all are off (measured).
- **100% of the game** brings $1,000,000, a Rhino and a Hydra in Ganton. No item stands for it.
- **Aircraft** on roofs, on the water and at the airport of San Fierro, 23 in all, are switched on by the pilot
  school after a test, once the flying skill is at 180 of 1,000, whatever the medals. Each test that is passed adds
  60, so three are enough. One of them is the Maverick on the Emerald Isle, which Misappropriation only puts away
  and brings back.
- The $30,000 in the scripts of the three gyms are never paid: nothing calls that part.
- Customs Fast Track pays $5,000 times the health of the car over 1,000.

## Skills

[`skills.toml`](../../packages/gta-sa/skills.toml) says how each skill is trained. The levels are stats of the
save, 0 to 1000: `stats.float[22]` to `[24]` and `[69]` to `[78]`, and `stats.int[40]`, `[103]`, `[105]`, `[109]`
and `[110]` for driving, flying, lung capacity, motorbike and cycling (stats 160, 223, 225, 229 and 230).

| Skill | One step, from `ar_stats.dat` and the program | Faster and slower |
|---|---|---|
| Driving | 20 points for 300 s | ×1.5 above 144 km/h, ×0.5 above 36 km/h, else nothing |
| Motorbike | 25 for 180 s | ×1.5 above 108 km/h, on one wheel or in the air; ×0.5 above 36 km/h |
| Cycling | 50 for 120 s | ×3 in the air, ×1.5 at full speed |
| Flying | 50 for 300 s | ×1.5 above 234 km/h or upside down, ×0.5 above 90 km/h; hovering nothing |
| Lung capacity | 50 for 60 s under water | |
| Stamina | 50 for 180 s of swimming or 300 s of cycling, 10 for 300 s of sprinting, 5 of running | |
| Muscle | 10 for 100 to 300 s of exercise, and 15 fat less; at no fat 15 muscle less instead | 6 to 9 for each lift in a gym |
| Maximum health | 20 for 600 s of any exercise | |
| Weapons | a hit: 0.8 pistol, 5 silenced, 3 Desert Eagle, 0.4 micro SMG, 1.5 SMG, 3 AK-47, 2 M4; a pellet: 0.6 shotgun, 0.45 sawn-off, 0.6 combat shotgun | |

The script adds the rest: 40 and twelve times 30 in the driving school, 50, 100 and 200 in the bike school, ten
times 60 in the pilot school, the shooting range, and at most 200 points a day in the gyms. It also asks for a
level: driving 200 for 8-Track, motorbike 200 for the Dirt Track, cycling 200 and 400 for the BMX and the
Chiliad Challenge, cycling and stamina 500 for the triathlons, muscle 350 for the gym moves, lung capacity above
50 for Amphibious Assault.

A hit counts on people who are alive and not in the player's gang, and on vehicles that are not wrecks. The
program counts hits of the weapon types 22 to 32 only. The rifle is type 33, so its skill (stat 79) cannot be
trained and is not on the checklist. `ar_stats.dat` has a gain for boats that nothing reads.

The program counts the seconds of a step outside the save, so for most skills a step that is not full is lost
when a save is loaded.

*Confidence: documented for the gains; the times in `skills.toml` are worked out from them, not measured.*

## Who gives the missions

`[[person]]` in `story.toml`. The mission script (`main.scm`) keeps the missions of each giver in one strand
with a counter and a start marker of its own; the strand and the place where it starts say whose missions they
are.

## Roads

`gta-sa.roads` reads `data/Paths/NODES0.DAT` to `NODES63.DAT`, which the game's traffic drives by. The map is
cut into 8 by 8 squares with a file for each. A file has

| Part | Size | What is read |
|---|---|---|
| header | 20 bytes | the numbers of all nodes, of those for vehicles (they come first), of those for people, of lanes and of links |
| nodes | 28 bytes each | at 8 and 10 the place in eighths of a metre, at 16 the first link, at 18 and 20 the file and the number of the node, at 24 flags |
| lanes | 14 bytes each | at 4 and 6 the node they lead to, at 10 the numbers of lanes towards it (bits 8 to 10) and away from it (11 to 13) |
| links | 4 bytes each | the file and the number of the node a link leads to |
| filler | 768 bytes | nothing |
| lanes of the links | 2 bytes each | the number of the lanes in the low 10 bits, their file in the others |

The flags of a node: the number of its links in the low 4 bits; 128, for boats, which is left out; 256, a way
without traffic; 8192, a highway. A link between two highway nodes is a highway, one with a node without
traffic a lane, and any other a street. A link whose lanes lead one way only is a one-way road. Links are
joined into roads that run from crossing to crossing.

The files say nothing about speed. `[routes] speeds` in `world-map.toml` holds what a quick driver keeps up on
such a road: an assumption, and only its proportions decide whether a detour over a highway is faster.

## Gang territory and explored squares

- **Who holds a zone.** `zone.pop[n]` has a strength for each gang: `gang_0` Ballas, `gang_1` Grove Street, `gang_2`
  Vagos. The map gives a zone to Grove Street when the checklist counts it as held, and otherwise to the strongest
  rival. While gang wars are closed nothing counts, and the strongest of the three has it. The gangs' colors are the
  game's own (`CGangWars::GetGangColor`: `C800C8`, `46C800`, `FFC800`).
- **Outlines:** `gta-sa.territory-areas` gives the box of each zone in `data/info.zon`, by its name in small letters.
- **Explored squares:** `zone.fog` holds 10 by 10 squares of 600 units, which the pause map covers until CJ has been in
  them. Square `n` is column `n / 10` from the west and row `n % 10` from the north
  (`CTheZones::GetCurrentZoneLockedOrUnlocked`). `zone.opened_map_sectors` is how many are set. *Verified on a save of
  2026-12-27: 21 are set, 21 is the number stored, all of them lie around Los Santos, and CJ stands in one of them.*

## Closed areas

`gta-sa.closed-areas` gives the outlines of what the story has not opened, and of the military zones. No
coordinate of them is in the package; they are read from the user's own game.

- **San Fierro and Las Venturas** are two outlines in the game program itself, which counts how many of them
  are open. Until "The Green Sabre" and "Yay Ka-Boom-Boom" the player has four stars there at once. Swimming, and
  flying above 950 metres, go unnoticed. The outlines are found by the corners of the map that they end in, so
  other editions of the program are read as well; a program without them gives an error and a map without this
  overlay.
- **Barriers:** `barriers1.ipl` and `barriers2.ipl` in `models/gta3.img`, which the same two missions take away.
- **Military zones** are the zones with the flag 4096 in the `cull` sections of the placement files: the base in
  the desert and the naval base in San Fierro. They stay guarded. Their five stars are what players report; the
  program was not read for that number.

## Where the player saved

`player[0].x` and `player[0].y` (block 2). Outside, that is where CJ stands: the
finished save is in the open in Market, Los Santos (measured).

**In a building** the save has the place inside the interior, and the interior is
built somewhere else on the same axes. For Johnson House it is 2 units from the front
door. The other safehouse interiors are 200 to 5,400 units away from their buildings
(measured from the `enex` rows of the installed `.ipl` files). Block 25 tells which
door it was: `enex.path` lists the doors CJ went through, the outermost first, and is
empty when he is outside. A door is numbered by its place in the game's list, which
is filled with the `enex` rows in the order in which `data/gta.dat` names the files.

- The installed files have 376 doors, and saves 1 and 2 have 376 door records with the
  numbers 0 to 375. In 310 of 310 linked pairs both doors have the same name in the
  files (measured). The finished save has a few more doors, from a mod, after these.
- Saves 1 and 2 were made in Johnson House and hold door 28, which is its front door
  (measured).
- `gta-sa.door-positions` gives the places of all doors by number.

## What marking an item changes

The save keeps more of an item than its state. This lists what the game writes with
each, from its own script (script) or program (reversed), compared with the finished
save (measured) where that shows it. `mark` in `progress.toml` does the same.

Every point also adds 1 to stat 0; the engine moves it with the items of the
categories that count.

| Items | What is written | Not written |
|---|---|---|
| Gang tags | the paint, 255 or 0. The game counts them again itself | |
| Snapshots, horseshoes, oysters | `type` 0 and `flags` 9, as the game leaves a pickup that was taken; the statistic. To put one back, `type` 20 or 3 and `flags` 0, only while the slot still has the handle's number | $100 for each, $100,000 for the last of a kind, and the luck of a horseshoe |
| Unique stunt jumps | `completed`; stat 145 | `found` and stat 144: the game sets both when the jump is next tried |
| Races | the flag, and `[2330]`, the number of street races won. When it reaches 25, the next win gives the prize for all of them. 8-Track and Dirt Track have no part in that count and switch on car generators 42, 43 and 44 | the prize money |
| Schools | the flag; the driving school switches on car generators 150 and 151 | driving and cycling skill |
| Vehicle jobs | the flag and the reward: nitro for taxis, maximum health (stat 24 at 1000, 176 in `player_info`), fireproof, maximum armor 150, money from prostitutes | the $50,000 for freight |
| Burglary | the flag, `[1790]` and the reward `player_info.infinite_run` | the $3,000 |
| Stadium events and challenges | the flag; Blood Ring switches on car generator 152 and Kickstart 232, the Dune. The script parks both with the first win only, so a flag alone would lose them | prize money |
| Gym fighting styles | the flag and the style of the player: 5 boxing, 6 kung fu, 7 kickboxing | |
| Shooting range | `[1861]` and stat 174, the rounds won, 3 for each weapon in order. Both hold the same number, also when one of them is edited | weapon skill |
| Gang territories | the enemy's strength goes to Grove Street, 40 as in the strongest districts; the color on the map, which the game computes from the strengths; stat 236. A district that is given back goes to the gang that has it in a new game, and to the Ballas where that is Grove Street | the number of districts taken over |
| Girlfriends | the statistic and the script's number, and only for one CJ has met who has not left and is not dead | |
| Gold medals | the score 100, or the boat school's three flags | the vehicles for bronze, silver and gold in every test: the script keeps apart whether it has given them, and does so after the next test |
| Triathlon | the flag | stamina, which the script fills after a win in Las Venturas |

A car generator is switched on when `cars_to_generate` is 65535 (-1) and off at 0.
The numbers above are its `index`; they are the same in all saves, and all of these
are on in the finished save and off in the others (measured).

`player[0].fighting_style` is the byte at 0x198 of the player's record: the last but
one member of the ped structure (reversed, `PedSaveStructure.h`). It is 5 in save 1,
which has the Los Santos gym move, 15 (the style CJ starts with) in save 2 and 7 in
the finished save (measured).

**What stays read-only, and why:**

- **Missions, and the races High Stakes, Wu Zi Mu and Farewell My Love.** Their
  counters are what the story's scripts wait for. A script that already runs, its
  phone calls, contact points, doors and unlocked cities are in other places of the
  save, so a counter alone gives a story that is neither before nor after a mission.
- **Assets.** With the award the script creates the pickup with the daily income
  (04A6). A flag alone would lose the income for good.
- **Properties.** Block 134 opens the door (09B4), the garage (0299) and changes the
  icon on the map when it takes the money. Without the sale pickup nothing would run
  it again.
- **Import/Export.** The item is the reward vehicle on the board, after the places of
  the ten cars that were delivered. An edit cannot say which cars those were.
- **Collection awards.** `COLLS` compares the statistics every three seconds and gives
  the award, the weapons and the point itself.

The prices the script changed stand in block 22 before the clothes that were bought:
a count, that many pairs of item key and price, then the number of flags and the
flags. Saves 1 and 2 have no such price. The finished save has some, and could not be
read before 2026-12-26 because the flags were expected directly after the count.

## Feats, gambling and the trophies of other editions

None of this gives a point. All of it is in the statistics (block 16; `stats.float[n]` is statistic n,
`stats.int[n]` is statistic 120 + n).

| Item | Statistic | What the script does |
|---|---|---|
| Dancing | 156, last dance score | `dance.scm` writes the score at the end of every dance. `bar_ambience.scm` reads the statistic when the player enters a club and opens all tracks from 7,500 points; during a visit it asks for 3,500, 6,000 and 7,500 |
| Basketball | 215, highest score | the main script writes the best score of the timed challenge; a hoop from less than 6 m is one point, from farther away two |
| Insane stunt | 143, best stunt | 1, 3, 5 or 7 for one to four of these in a jump: higher than 4 m, farther than 40 m, more than one flip, turned by more than 360° |
| Bench press, dumbbells | 46, 47 | the gym scripts write the heaviest weight; the last steps are 320 and 110 |
| Gambling | 81 | every bet adds its dollars × 0.001, won or lost; tables ask for 1, 10, 100 or 1,000 |
| Invited in by a girlfriend | 187 | the main script counts it after a date |
| Busted, wasted, drowned | 133, 121, 170 | the program counts them |
| Total respect, sex appeal, fat | 64, 25, 21 | the program works them out, up to 1,000 |
| $6,969 on clothes, hair and tattoos | 14, 30, 31 | the fashion, tattoo and hairdressing budgets, added up |
| A Grove Street tattoo | flags 476 and 496 to 498 of block 22 | one of the four is bought; see the next section |
| 30 territories taken over | 234 | the program counts them |
| A date with every girlfriend | 186, "Number of girls dated" | the main script adds one for each girl who becomes a girlfriend |
| The whole map explored | `zone.opened_map_sectors` in block 10 | 100 squares; see "Overlays" of the map |

*Confidence: documented by the scripts; verified for dancing, both weights and the stunt, which are 6,120, 320, 110
and 3 in the owner's save. Source: `main.scm` and `script.img` of the PC version, read with the command table of
Sanny Builder, 2026-12-28.*

The numbers of the basketball item and of the category "Trophies of other editions" are those of the console trophies
and of the Definitive Edition (gta.wiki, "Achievements and Trophies in GTA San Andreas"). The version these packages
are for has none.

What the save does not show, so that nobody has to look again:

- **Lowrider contest:** `lowr.scm` pays the bet and notes no win. The race in lowriders is on the list of races.
- **A perfect dance** has no mark of its own, and only the last dance is kept.
- **Pool:** the statistics 195 to 197 exist, but no script writes them.
- **Bets:** the most won and lost at once (38, 39) are kept for all games together, so a win at the
  wheel, the races or roulette cannot be told apart.
- **Other trophies:** meals and resprays are counted without the place or the stars, and clothes, hair and tattoos
  in three sums, so a visit to one shop is not told. A mission done without being seen, a day without a crime, a
  stealth kill (statistic 155 has a name, but neither the program nor a script writes it) or six stars leaves nothing.
- **Failed missions:** the attempts (146) also count the side missions, which nobody passes, so more attempts than
  passed missions (147) prove no failure.
- **The ski mask** (flag 424) is given in "Home Invasion" and in the burglary job. No shop sells it and no wardrobe
  lists it, so it is no item.

## Shops, outfits and arcade machines

None of this gives a point.

**What was bought.** `CShopping` keeps one flag for each line of the section `prices` in `data/shopping.dat`, in
its order: 170 car parts, 258 clothes, 33 haircuts, 48 tattoos, 15 meals and 20 weapons, 544 in all. Block 22 has
their number (`shopping.size`) and then the flags (`shopping.flag`). Opcode 0790 (`BUY_ITEM`) sets one, and so does
opcode 0784 for clothes that a script gives; the wardrobe offers exactly what is flagged. *Verified: a save right
after the first mission has the flags of the tank top, jeans, sneakers and haircut that the first script gives, and
one pizza. The other save has 31, and $100 for the bass boost are what its budget for cars holds beside a color and a
paint job, which have no flag.*

- An item of the checklist is what a shop in the section `shops` sells. Left out are the plain body parts, the ski
  mask, a tattoo and four weapons that no shop has, three meals nobody sells, and the right side skirt, which
  comes with the left one (`carmods.dat`, section `link`).
- The names are the game's own (`american.gxt`). A part that `carmods.dat` gives to one car has its name before it.
- A mod that adds goods to `shopping.dat` moves every flag after them, so the lists are only for a save with 544.
- **When the shops open** is what the scripts do with `SWITCH_ENTRY_EXIT` and `ACTIVATE_GARAGE`: food, barbers and
  tattoos after "Ryder", Binco, ProLaps and SubUrban after "Nines and AKs", Ammu-Nation after "Doberman", Loco Low Co.
  after "Cesar Vialpando", Zip after "Are You Going to San Fierro?", Wheel Arch Angels after "Zeroing In", Victim
  with the call after "Learning to Fly", Didier Sachs after "Saint Mark's Bistro".
- **Where the shops are** (`gta-sa.shop-positions`): the doors in the `enex` sections of the map files have the name
  of their interior, and a list of goods in `shopping.dat` has the same one: `CSCHP` is Binco, `CSSPRT` ProLaps,
  `LACS1` SubUrban, `CLOTHGP` Zip, `CSDESGN` Victim, `CSEXL` Didier Sachs, `BARBERS`, `BARBER2`, `BARBER3`, `TATTOO`,
  `TATTO2`, `TATTO3`, `FDCHICK`, `FDBURG`, `FDPIZA` and `AMMUN1` to `AMMUN5`. A door outside has interior 0. In the
  original game these are 73 doors.
- **The tuning garages** have no such door. The streamed script `CARMOD1` asks whether the player is in front of one and
  then loads a list: `CARMOD1` (TransFender) at 1042, -1020, at -1935, 247 and at 2387, 1050; `CARMOD2` (Loco Low Co.)
  at 2645, -2046; `CARMOD3` (Wheel Arch Angels) at -2724, 218. In the `grge` sections those are the garages `bodLAwN`,
  `mdsSFSe`, `vEcmod`, `modlast` and `mds1SFS`, and `main.scm` gives them the kinds 38, 38, 38, 36 and 37 (opcode 02FA).
- **Who sells what** is said by the lists: each piece of clothing is in one of them, of the haircuts only the Cesar is
  in all three, one tattoo is in two, and some wheels, the nitro, the bass boost and the hydraulics are in several.
- **Ammu-Nation** (`ammu.scm`) sells the first six goods of its list at first. Each of ten missions adds the next one.

**Special outfits** are eight globals of the script, which the wardrobe asks for: 2555 gimp suit ("Key to Her
Heart"), 2556 valet ("555 WE TIP"), 2557 croupier ("Breaking the Bank at Caligula's"), and at 100% with a
girlfriend 2558 cop (Barbara), 2559 rural (Helena), 2560 racing (Michelle), 2561 medic (Katie) and 2562 pimp (Denise).

**Arcade machines.** Four mission scripts each keep the ten best scores in globals that are saved. They fill the
table with made-up scores when the machine is played for the first time, and a score enters above one it beats.

| Game | Script | Scores | Best of the made-up ones |
|---|---|---|---|
| They Crawled From Uranus | mission 3 | 5355 to 5364 | 250,000 |
| Duality, light | mission 4 | 5436 to 5445 | 10,000 |
| Duality, dark | mission 4 | 5426 to 5435 | -10,000 |
| Go Go Space Monkey | mission 5 | 2062 to 2071 | 1,000 |
| Let's Get Ready to Bumble | mission 6 | 2142 to 2151 | 1,000 |

*Confidence: documented by the scripts; verified for Duality, whose two tables stand in a save in which it was
played once.*

## Doors

Codec `gta-sa.entrance-positions` (`positions/entrances.rs`): every way in and out that the player finds in the
open. The rows of the sections `enex` in the text map files have all of it: entrance (3), angle, size (2), 8, exit
(3), angle, interior, flags, name, sky, people, and the hours at which it opens and shuts.

- A row with interior 0 is a door outside, one with another number the door inside. Doors with the same name belong
  together, and the name is the text key of what the game writes when the player goes in: `BAR1` is "Club".
- 376 rows on the owner's install: 222 outside. On the map are 220 of them: 177 doors of buildings, 36 of houses that
  only a burglar gets through (flag 0x1000), 7 lifts and ways to a roof. *Verified: counted by the test
  `real_places.rs`.*
- Left out are a door of no size, which nobody can touch, the back door of a club that stands in its interior, and the
  way out of the generator hall, which is under the ground. The way in is the one door of its interior and has that
  interior's number, so a door that has no partner outside counts as one outside.
- A lift is a door without a door inside. It comes out at the exit of its own row, or at the other door of its name.
- **Hours** are the two last columns: 8 to 22 for one 24-7, 6 to 24 for one Cluckin' Bell, 20 or 23 to 6 for burglars.
- **Only on a date**: `INITIAL` shuts `FDREST1`, `REST2`, `DINER1`, `DINER2` and `TSDINER` with 0864
  (`SWITCH_ENTRY_EXIT`), and only `GF_DATE` opens them. **Only in a mission**: `PDOMES`, `PDOMES2`, `GANG`, `PAPER`,
  `LACRAK` and `ABATOIR` are shut by the first mission, opened by one mission each, and shut again when that is passed.
  *Verified: every call of the command in `main.scm` and `script.img`.*

## Things to do

Codec `gta-sa.activity-positions` (`positions/activities.rs`): what no checklist counts and the game's own map does not
show. The main script ties a script to a model with `ALLOCATE_STREAMED_SCRIPT_TO_OBJECT`, so wherever the map has such
an object there is something to do. The objects are in the text map files and in the binary ones of `models/gta3.img`
and `models/gta_int.img`, which has the interiors.

| What | From | On the owner's install |
|---|---|---|
| Arcade machines | `cj_coin_op*`, `swank_console`, `snesish`, `low_console`; the script starts a game by the model | 22 doors |
| Pool tables | `k_pooltablesm` | 5 doors |
| Dance floors | the doors `BAR1`, whose interior `BAR_AMBIENCE` fills | 3 |
| Strip clubs | the doors `LASTRIP`, `STRIP2`, `PDOMES`, `PDOMES2` | 6 |
| Lowrider meet | the place that `LOWRCON` asks for first. The main script starts it when global 195 is 1, which "Cesar Vialpando" sets | 1 |
| Casinos | the doors `TRICAS`, `MAFCAS`, `CASINO2`, with the tables and machines in their interiors | 3 |
| Betting shops | the doors `GENOTB` | 2 |
| Basketball | `bskball_lax`, `bskballhub_lax01`, `vgsxrefbballnet`, `vgsxrefbballnet2`; hoops within 40 units are one court | 10 |
| Weights, bikes | `gym_bench1`, `gym_mat1`, `gym_bike`, `gym_treadmill` | 5 |
| Food stands, vending machines | `chillidogcart`, `noodlecart_prop`, `icescart_prop`; `cj_ext_sprunk`, `cj_ext_candy` and those inside | 22, 54 |
| Cranes | the places and the object that `CRANES` waits at; the object of the docks is placed by `INITIAL` | 4 |
| Flights | the markers of `ADPLANE` | 3 |
| Train stations | the stops in `data/paths/tracks.dat` | 6 |

An object in an interior is shown at every door outside with the name of the nearest door inside, when that is within
75 units. One machine is in a room without a door and one in the service rooms of a casino; both are left out. *Verified: counted by the same test; the
models by the calls in `main.scm`.*

## Pickups that come back

Codec `gta-sa.pickup-positions` (`positions/pickups.rs`). 0213 (`CREATE_PICKUP`: model, type, place, handle) and 032B
(the same with the rounds before the place) create them. Type 15 lies there again some minutes after it was taken;
type 3 does so once, and 2 is used in missions alone.

- `INITIAL` and `INITIL2` create those that are there from the start. `COLLS` adds four weapons for each complete
  collection, `GFAGNT` four at Helena's farm, and `MANSIO2` four when "Vertical Bird" is passed. What other missions
  create ends with the mission.
- A positive model is a number of `data/default.ide`. A negative one counts in the list of names at the start of the
  script: -93 is `BODYARMOUR` and -94 `BRIBE`.
- On the owner's install: 184 weapons, 59 presents, 49 bribes, 47 armours, 27 cameras and tools and 8 parachutes, where
  one inside a police station counts for each of its doors.
- A place 900 units up is in an interior, and is shown at the doors that lead there.

## Services

Codec `gta-sa.service-positions` (`positions/services.rs`).

- **Garages** are the rows of the section `grge` in the map files: a corner (3), the corner next to it (2), that on the
  other side (2), the height, how the door opens, the use, the name. The uses: 2 to 4 put a bomb into the car, 5 paints
  it, 33 to 35 are the impounds, and 16 to 18, 24 to 32, 39 to 42 and 45 belong to houses. *Inferred from the names and
  places of the 45 rows; the numbers of the tuning shops and of the burglars agree with what the script does there.*
- **Hospitals and police stations** are where the script lets the player wake up: 016C (`ADD_HOSPITAL_RESTART`) and 016D
  (`ADD_POLICE_RESTART`), each with a place, a heading and how much of the map has to be open.
- On the owner's install: 11 spray shops, 3 bomb shops, 3 impounds, 17 garages, 8 hospitals and 7 police stations.

## Parked vehicles

Codec `gta-sa.parked-vehicle-positions` (`positions/parked_vehicles.rs`): the car generators of the map files, of
`models/gta3.img` and of the main script that are there from the start of the game to its end ("Vehicle jobs"). The fourth
column of `data/vehicles.ide` says what a vehicle is. All that fly, swim or have two wheels are taken, and of the cars
those whose model is in no row of `data/cargrp.dat`, which has the traffic. The same model within 60 units is one place.
On the owner's install: 13 places with aircraft, 73 with boats, 46 with bikes, 44 with cars that never drive around,
among them the Monster, the Sandking and the Dozers. *Verified by the test `real_places.rs`.*

## Not in the checklist

- **Burger Shot deliveries** are the Las Venturas courier missions, which count and
  are in the checklist.
- **Rampages (stat 168) and hidden packages (stat 321)**: the stats exist, but
  the script has no command that creates either.
- **Tags sprayed (stat 322)** reads 0 in save 1, where all 100 tags are done, so
  it is not used.

## Garages

Block 3 holds 80 records of 64 bytes from `0x27` on, four places for each of twenty garages: record `place * 20 +
group`. An empty place has the model 0, and what else stands in it is left over.

| Offset | Type | Contents |
|---|---|---|
| 0x00 | f32[3] | where the vehicle stands |
| 0x0C | u32 | the flags of its handling, as `handlingFlags` in `handling.cfg`, with those of its own parts added |
| 0x10 | bits 0 to 4 | proof against bullets, fire, explosions, collisions and blows; the editor sets one of them or all |
| 0x10 | bits 5 to 7 | come with parts: 3 in the record of a car with hydraulics and a stereo |
| 0x12 | u16 | model |
| 0x14 | u16[15] | parts, 65535 for none |
| 0x32 | u8[4] | colors, by their number in `carcols.dat` |
| 0x36 | u8 | radio station, 13 for none |
| 0x37 | u8[2] | extras of the model, 255 for none |
| 0x39, 0x3A, 0x3B | u8 | bomb, paint job (255 for none), nitro |
| 0x3C | i8[3] | the way it faces, in hundredths |

The groups go by the kind of the garage (`type` in its own record of 80 bytes at `0x1427`): 16, 17, 18, 24 to 35, 39 to
42 and 45, in this order. *Verified in four saves: the vehicles of group 0 stand in Ganton (16), those of group 10 in El
Corona (31), those of group 12 in the police garage of Los Santos (33), and the flags of ten vehicles are those of
`handling.cfg`. That the kinds between them follow in order is inferred, and the meaning of the bits at 0x10 is from the
reversed game (gta-reversed).* Bit 9 of the door flags is set while the script keeps a garage shut. *Verified: of the
houses for sale only the two that were bought have it unset.*

The editor puts a new vehicle into the part of the garage that is farthest from the others, without parts and with the
flags of its model. *How the game takes it has not been tried.*

## In the running game

Where version 1.0 US keeps what stands in a save, read off the functions of `gta_sa.exe` (5,189,632 bytes, 0x94BF at
0x82457C) that write each block, on 2026-12-29. *Inferred:* no list was compared with a running game yet, so
`packages/gta-sa/world-map.toml` does not name them.

| In the save | Function | First entry | Apart | How many | What an entry has |
|---|---|---|---|---|---|
| `script.global` | `0x5D4C40` | 0xA49960 | 4 | the size in bytes at 0xA49963 | the number itself |
| `tags` | `0x5D3D60` | 0xA9A8C4 | 8 | 0xA9AD70 | a byte |
| `pickup` | `0x5D3540` | 0x9788C0 | 0x20 | 620 | as in the save |
| `stunt_jump` | `0x5D5570` | `[[0xA9A888]]` | 0x44 | 0xA9A89C | as in the save; a place that is free, by the flags at `[[0xA9A888] + 4]`, is left out there |
| `zone.pop` | `0x5D2F40` | 0xBA1DF0 | 0x11 | u16 at 0xBA1DE8 | as in the save |
| `zone.opened_map_sectors` | `0x5D2F40` | 0xBA372C | – | – | the number itself |
| `shopping.flag` | `0x5D3E40` | 0xA972A0 | 1 | 0xA9A310 | a byte |
| `stats.float`, `stats.int` | `0x5D3B6A` | 0xB79380, 0xB79000 | 4 | 82, 223 | the number itself |

A mod that raises the limits of the game can keep a list elsewhere, and what stands here is empty then.
