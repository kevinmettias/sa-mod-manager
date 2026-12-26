# GTA IV and EFLC PC save format

Research notes for the GTA IV / EFLC adapter package (plan M13). No code and
no save files are added here. Every fact carries its confidence and source;
anything not established is recorded as an open question instead of a guess.

Sources:

- **GTAMods Saves (GTA 4)** — <https://gtamods.com/wiki/Saves_(GTA_4)> (community
  format documentation).
- **Rockstar Support** — save migration note for the Rockstar Games Launcher:
  <https://support.rockstargames.com/articles/3r21cDjpOvhaZ8BYsn2w8r/end-of-support-for-automatic-save-migration-for-grand-theft-auto-iv-from>.
- **Microsoft Q&A / Steam community** — GFWL and Complete Edition path reports:
  <https://learn.microsoft.com/en-us/answers/questions/2444855/games-for-windows-live-how-to-back-up-gta-iv-saveg>
  and <https://steamcommunity.com/app/12210/discussions/0/662719183492062943>.

## Files, location and naming

- Save files are named `SGTA4XX`: `SGTA400` through `SGTA411` are the twelve
  slot saves, and `SGTA412`–`SGTA414` are the episode auto-saves for GTA IV,
  The Lost and Damned and The Ballad of Gay Tony. *Confidence: documented.*
  *Source: GTAMods Saves (GTA 4); Steam community thread.*
- GFWL-era saves live under
  `%LOCALAPPDATA%\Rockstar Games\GTA IV\savegames\user_XXXXXXXXXXXXXXXX\`
  (or a `Documents\Rockstar Games\GTA IV\savegames` folder from older
  installs). *Confidence: documented.* *Source: Microsoft Q&A; Rockstar
  Support.*
- Complete Edition / Rockstar Games Launcher saves live under
  `%USERPROFILE%\Documents\Rockstar Games\GTA IV\Profiles\<rgsc-id>\`.
  *Confidence: documented.* *Source: Rockstar Support.*
- Legacy saves can be moved manually into the Launcher profile folder; the
  automatic migration support ended in 2025. *Confidence: documented.*
  *Source: Rockstar Support.*

## Framing, layout and checksum

- Saves are little-endian and are typically just under 2 MB (the exact size
  varies with the script/global blocks). *Confidence: documented.* *Source:
  GTAMods Saves (GTA 4).*
- The file begins with fixed metadata: `0x00` dword savegame version (matching
  `common/data/version.txt` `[SAVEGAME_VERSION_NUMBER]`), `0x04` dword
  savegame size, `0x08` dword global variables size, `0x0C` char[4] `"SAVE"`,
  and `0x10` wchar_t[128] last mission name (`TLAD -` / `TBoGT -` prefixes on
  EFLC). *Confidence: documented.* *Source: GTAMods Saves (GTA 4).*
- The body is a sequence of data blocks introduced by `BLOCK` (5 bytes) and a
  dword block size, numbered 0–31 (for example block 0 SimpleVars, block 1
  PlayerInfo, block 3 Scripts, block 7 Pickups, block 20–30 pools/tags/etc.).
  *Confidence: documented.* *Source: GTAMods Saves (GTA 4).*
- The `BLOCK` size dword is the distance from the `BLOCK` marker to the next
  marker (so the payload length is the size minus 9), and the 32 blocks run
  consecutively through block 31 at the trailer. *Confidence: verified.*
  *Source: SGTA400–414 saves in the owner's profile, 2026-12-15.*
- The trailer after block 31 is `BLOCK`, size 9, then a little-endian u32
  checksum and `"END\0"`. The checksum is the 32-bit byte sum of the file
  from offset 0 up to the checksum field itself. *Confidence: verified on
  every SGTA4 save in the owner's profile.* *Source: checksum recomputation
  2026-12-15.*
- No encryption or compression is documented for GTA IV saves; profile
  binding is by the GFWL/RGSC account folder, not by file encryption.
  *Confidence: documented.* *Source: GTAMods Saves (GTA 4); Steam community
  thread.*

## Collectibles and progress state

- The block table includes Pickups (block 7, documented as 650 × 0x54),
  Tags (block 27), Shopping (block 28), GangWars (block 29), EntryExits
  (block 30) and 3dMarkers (block 31) as the likely homes of completion
  state. *Confidence: inferred.* *Source: GTAMods Saves (GTA 4).*
- Unique stunt jumps in block 15 are verified against real saves: at the
  block-size anchor + 0x04 is the enabled byte, + 0x05 the completed count,
  + 0x09 the jump total (50), + 0x0d the 64-slot capacity, and + 0x11 the
  64 × 0x64 records whose `completed` byte is at record + 0x58 and `found` at
  + 0x59. *Confidence: verified.* *Source: SGTA400–414 saves 2026-12-15.*
- Block 13 (Stats) uses a per-version stats header: old saves
  (`SGTA400`-`402`, payload length 0x1724) start the stat array at anchor
  + 0x54; newer saves (`SGTA403`/`412`/`414`, payload length 0x173C) start
  at anchor + 0x6C. A stat's byte offset is `base + stat_id * 4`.
  *Confidence: verified against GTAMods and the owner's saves.*
- Verified stat IDs: 253 missions passed, 269/270 stunt jumps
  found/completed, 281 bridges flown under, 356/357/358 activities with
  Brucie/Dwayne/Packie, 360 most wanted completed, 361 pigeons
  exterminated, and 494 last mission name. *Confidence: verified on
  SGTA400 (94 missions, 50 stunts, 30 most wanted, 200 pigeons) and
  SGTA403/414 (TBoGT: 26 missions, 3 stunts, 0 pigeons).*
- Each most wanted criminal has a record of 232 bytes in the police
  database, which is one of the base game's script globals. Record 0 starts
  at the block 3 anchor + 29172 (the globals start at anchor + 20076, and the
  database is global 2274). Records 1 to 30 are the most wanted. A record
  holds the text keys of the surname (+ 0), the first name (+ 16) and the
  address (+ 32), the address position as three `f32` (+ 48), and a `u32` at
  + 180 that `main.sco` sets to 1 when it adds the kill to stat 360. The
  flags equal the stat: 30 of 30 in SGTA400, the first 10 in SGTA404 and
  SGTA412. The `u32` at + 212 is set by the same kill but is 0 again for 20 of
  the 30 in SGTA400, so it is not the state. The episodes keep other data at
  this place. *Confidence: verified.* *Source: `main.sco`; SGTA400, 404 and 412
  saves 2026-12-23.*
- A pigeon is a pickup in block 7: object id 2268 (`cj_pigeon_1`, `i16` at
  record + 0x44), pool index (`i32` at record + 0) 177 to 376 in the order the
  script creates them. The save lists live pickups only, moved together, and a
  free record has pool index -1. So pigeon *i* (from 0) is dead when no record
  has pool index 177 + *i* with that object. This gives 200 dead in SGTA400, 0 in
  SGTA404 and 1 (number 9) in SGTA412, and stat 361 is 200, 0 and 1. The object
  must be compared too: SGTA400 reuses one of the indexes for another pickup.
  *Confidence: verified for the two playthroughs; that every new game starts the
  pigeons at index 177 is inferred from one of them.* *Source: `initial.sco`;
  SGTA400, 404 and 412 saves 2026-12-23.*

## Completion statistics (block 13, base game)

- Statistic 0 is the game's own completion percentage, a float from 0 to 100:
  100 in SGTA400, 11.7 in SGTA404 and 21.7 in SGTA412. *Confidence: verified.*
  *Source: GTAMods List of statistics (GTA4); owner saves 2026-12-25.*
- Statistics 3, 4, 7 to 10, 13, 16 to 19 and 22 to 29 are mission progress per
  contact, floats from 0 to 100. All 19 are 100 in SGTA400; the two early saves
  hold plausible parts (Little Jacob 50, then 100). *Confidence: verified.*
- Counters: 284 drug packages delivered (10 at 100%), 285 cars sold to Stevie
  (30), 359 vigilante levels (20), 316, 319 and 325 pool, darts and bowling
  games won, 351 QUB3D high score, and the odd ids 333 to 349 wins in Brucie's
  nine races. The totals 10, 30, 20 and 9 are the documented requirements.
  *Confidence: verified against SGTA400.* *Source: GTAMods; Grand Theft Wiki,
  "Completion in GTA IV".*
- The value at `0x8`, the size of the saved script data, tells the games apart:
  65055 for Grand Theft Auto IV, 39279 for The Lost and Damned and 43847 for
  The Ballad of Gay Tony. The episodes give these statistic ids other meanings,
  so each checklist category names the size it is for. *Confidence: verified on
  seven saves.*
- The Lost and Damned (whole numbers stored as floats): 133 completion, 121,
  122 and 125 to 128 progress per contact, 142 bike races won (12 at 100%), 143
  seagulls (50), 144 bikes delivered (10), 145 dirty laundry missions (5), 177
  gang wars (25 needed, 51 done in the save). *Confidence: verified on SGTA401,
  a 100% save.* *Source: GTAMods List of statistics (GTA4).*
- The Ballad of Gay Tony: 187 completion, 188, 191, 192, 200 and 201 progress
  per contact, 207 base jumps (15), 211 seagulls (50), 243 drug wars (25), 244
  club management (8). *Confidence: verified on SGTA402, SGTA403 and SGTA414,
  all 100% saves.* *Source: GTAMods List of statistics (GTA4).*

## How the game counts 100% (script globals)

The base game's scripts keep their own table of what counts. The script globals
start at the block 3 anchor + 20076, so global *g* is at anchor + 20076 + 4*g*. An
array is a count followed by its elements. *Confidence for this section: verified.*
*Source: `main.sco`, `initial.sco` and the activity scripts; SGTA400, 404 and 412
saves 2026-12-26.*

- Global 32871 holds eight categories of three words: entries in total, entries
  done, and the weight as a float. The sum of weight x done / total is statistic 0:
  100 in SGTA400, 11.7151 in SGTA404 and 21.6512 in SGTA412.
- Each other category has a table of three words per entry, of which the first is 1
  once the entry is done:

| Category | Weight | Table | Entries, in order |
|---|---|---|---|
| Story missions | 60 | none | 86, counted only |
| Services | 10 | 64792 | drug deliveries, Exotic Exports, assassinations, Brucie's races, car thefts |
| Minigames | 5 | 64808 | pool, bowling, darts, QUB3D |
| Friends | 5 | 64821 | Little Jacob, Brucie, Packie: every activity done |
| Special abilities | 5 | 64838 | Little Jacob, Brucie, Packie |
| Random characters | 5 | 64848 | Real Badman, Brian, Eddie, Gracie, Hossan, Ilyena, Marnie, Mel, Pathos, Sara |
| Odd jobs | 5 | 64879 | Vigilante, most wanted |
| Collectibles | 5 | 64886 | stunt jumps, pigeons |

- The second word of a service, friend or character is its number in the game's
  contact list. The scripts for Exotic Exports pass 22 and those for the
  assassinations 19, which is how the two were told apart.
- A single win does not always finish a minigame: SGTA404 has one bowling win and
  its bowling entry is 0. What the game asks for there is not known.
- The third word is a handle to a protected variable. Protected values are in a
  table after the globals, at anchor + 280304 + handle. Handles 132 to 152 are the
  activity masks of the three friends, required and done in turn. The bits are 4
  boating, 5 bowling, 6 darts, 7 drinking, 8 eating, 9 helicopter rides, 11 pool, 12
  shows and 13 strip club. The required mask is 0 until the friendship starts, then
  14784 for Little Jacob, 13232 for Brucie and 14560 for Packie.
- **Exotic Exports:** global 64548 is an array of ten words, one per car, in the
  order Banshee, Cavalcade, Feltzer, Intruder, Patriot, PMP 600, Sabre GT, NRG 900,
  PCJ 600, Sanchez. 2 means delivered. All are 2 in SGTA400, where statistic 469
  ("Number of Exotic Exports done") is 10, and 0 in the two early saves, where it is
  0. *Source: `roman10m.sco` for the order.*
- **Assassinations:** global 15946 is an array of 57 contacts of 111 words. Contact 19
  is the Fixer. Words 46 to 54 are 1 for each job done, in the order of play, and
  words 63 to 71 say which target has that place. The order is drawn for every game;
  before the series starts all are 0. So target *k* is done when a place that holds
  *k* is done. *Verified on SGTA400 (nine done) and as zeros in 404 and 412.*

### Missions

Each of the three games has a table of all its missions, passed or not: a count, then
records of 28 words. *Confidence: verified. Source: SGTA400 to 404, 412 and 414 saves
2026-12-26; the titles are the games' own text.*

| | Global of the count | Records | First record, from the block 3 anchor |
|---|---|---|---|
| Base game | 26758 | 210 | 127112 |
| The Lost and Damned | 20913 | 200 | 103732 |
| The Ballad of Gay Tony | 22960 | 200 | 111920 |

- Word 2 is the number of the mission, words 5 to 8 the text key of its title, and
  words 9 to 16 its script. Word 25 is the number of attempts.
- Word 26 is 1 when the mission counts toward 100%. It is the same in every save of
  a game, so it is not a count of times passed.
- Bit 3 of word 27 is set once the mission is passed.
- Counting and passed together give 86, 15 and 21 missions in SGTA400, 404 and 412,
  22 in SGTA401 and 25 in SGTA402 and 403: the game's own number each time.
- 87 missions of the base game are marked as counting, but "If the Price is Right" (91)
  and "A Dish Served Cold" (92) are the two ways to go on, so 86 can be done. The
  last mission has one record, 50094, whichever of the two endings it was.
- A mission in two parts counts once: the first parts 40, 48 and 69 of the base game
  and 124 of The Ballad of Gay Tony do not count.

### The episodes

The two episodes keep the same tables at other places. *Confidence: verified for the
totals, the weights and the sum, on SGTA401, 402, 403 and 414, all at 100%. As every
entry is done in them, the order inside a table is **inferred** from the scripts, and
that a 0 means missing from the base game.*

| Category | The Lost and Damned | The Ballad of Gay Tony |
|---|---|---|
| Table of the eight categories, from the anchor | 126928 | 135200 |
| Story missions | 22 of weight 60 | 25 of weight 60 |
| Services | 10: Angus' bike thefts, Stubbs' dirty laundry | 10: club management |
| Minigames | 5: pool, darts, air hockey, arm wrestling | 10: pool, darts, air hockey, golf, champagne drinking, dancing, cage fighting |
| Friends | 5: Terry and Clay | 5: Armando and Henrique |
| Special abilities | 5: one entry | none |
| Random characters | 5: Dave Grossman, Malc | 5: Arnaud, Daisie, Margot |
| Collectibles | 10: seagulls, gang wars, bike races | 10: seagulls, drug wars, triathlons, base jumps |

- Bowling and QUB3D stand in the minigame table of both episodes and do not count.
- The friends of an episode are one entry, done after seven activities. The checklist
  lists the seven. Each is one bit, and the friend scripts name every number:

  | Activity | The Lost and Damned | The Ballad of Gay Tony |
  |---|---|---|
  | Air hockey | 6 | 6 |
  | Darts | 10 | 11 |
  | Drinking | 11 | 12 |
  | Eating | 12 | 13 |
  | Golf | | 15 |
  | Pool | 18 | 20 |
  | Shows | 20 | |
  | Strip club | 21 | 23 |

  The Lost and Damned holds the required and the done mask in protected variables, at
  anchor + 177200 + handle, with handles 116 and 120. The Ballad of Gay Tony holds them
  in the plain globals 43063 and 43064.
- The 50 unique stunt jumps of block 15 exist in the episodes too, with their own
  flags: all 50 are done in SGTA401 and SGTA402 and none in SGTA403 and SGTA414. The
  episodes do not count them.
- The Ballad of Gay Tony keeps the best score of each mission as a float statistic,
  from 0 to 100, and -1 before there is one: 189, 190, 193, 194, 202, 213 to 227, 230
  to 234 and 237. "Blog This!" has two, one for each part, which makes 26.
  SGTA402 holds 26 times 100; SGTA403 and 414 hold 17 lower scores and nine times -1.

### Random characters

Statistic 286 counts the random characters met: 13 in SGTA400, 1 in the two early
saves. The game has fourteen and counts ten. The other four are Cherise, Clarence,
Ivan and Jeff; no state for one of them has been found, only the count.

## Save selection at startup and in-game recency

- GTA IV Complete Edition loads the save file with the newest modification
  time at startup, among the base-game SGTA4xx saves. *Confidence: community
  reports (Steam forums) and observed on the owner's profile 2026-12-18: a
  launcher cloud-save sync gave `SGTA404` and `SGTA412` the same modification
  time (`09:39:02`) and the game loaded the older manual `SGTA404` state.*
- Block 0 simple vars carry in-game date and play time relative to the block
  size field (`anchor`): month `anchor + 0x2c`, day `+0x30`, hour `+0x34`,
  minute `+0x38`, `day_of_week` `+0x3c`, `game_timer` `+0x44` (little-endian
  u32). Verified on the owner's SGTA400–414 saves: `SGTA412` 2026-12-18
  morning has month 1, day 8, 12:37, `game_timer` 15,330,281 against `SGTA404`
  month 1, day 8, 06:05, `game_timer` 14,549,870. *Confidence: verified.*
- The manager never uses these in-game fields across different playthroughs
  as a player-facing "newest save" rule; they break a tie between save files
  that already share the newest modification time, or order a legacy
  manifest that recorded none.

## Map image, world bounds and marker positions (M24)

`crates/sa-mod-manager-rage-codecs` implements this section. **Observed** means
measured read-only on 2026-12-23 on the owner's Complete Edition install, on its
`steam-original` environment and on the 16 map files of the mod *Another One Map
and Radar 1.1.1*. Nothing from the game is committed (OD3); tests build
synthetic files in these real layouts.

### Where the files are

- `pc/models/cdimages/radar.img` holds the close-zoom map tiles `fradarNN.wtd`
  and the HUD tiles `radarNN.wtd`, 63 of each. *Observed.*
- `pc/textures/frontend_360.wtd` holds the whole map in four quarters. *Observed.*
- `common/data/cdimages/script.img` holds the compiled scripts. TLAD and TBoGT
  have their own `script.img` and no map textures of their own. *Observed.*
- With FusionFix, a file under `update/` replaces the same path in the game
  folder. *Documented (FusionFix); `update/` is present on this install and holds
  no map file.*
- Pause-map zooms 1 to 3 draw the quarters, 4 and 5 the `fradarNN` tiles.
  *Documented (GTAIV-Issues-List #218).*

### IMG version 3

All values are little-endian. An archive is either plain, or its header and its
table are encrypted, each on its own. `radar.img`, `script.img` and the mod's
archives are encrypted; `pc/data/cdimages/paths.img` is plain. *Observed.*

| Offset | Meaning |
|---|---|
| `0x00` | `u32` magic `0xA94E2A52` |
| `0x04` | `u32` version, `3` |
| `0x08` | `u32` entry count |
| `0x0C` | `u32` table size: 16 bytes an entry, then the NUL-terminated names in entry order |
| `0x10` | `u16` entry size, `16` |
| `0x12` | `u16`, `0x00E9` here; meaning unknown |
| `0x14` | the table |

An entry is a `u32` byte size (for a resource: its resource flags), a `u32`
resource type (`8` for a texture dictionary), the `u32` number of its first
sector, a `u16` sector count and `u16` flags. A sector is 2048 bytes. Flag
`0x2000` marks a resource, and the low 11 bits then count the unused bytes in its
last sector. *Observed on the 126 entries of `radar.img` and the 366 of
`script.img`.*

**Cipher.** AES-256 in ECB mode, applied 16 times over to every whole 16-byte
block; a shorter tail is stored as it is. The 32-byte key lies in the `.data`
section of the owner's `GTAIV.exe` on a 4-byte boundary. The codec finds it there
by its SHA-256 (`41c72ce6` ... `087a27ec`); the key itself is never stored in this
repository. *Observed: the decrypted headers, tables and scripts are well
formed.* *Source of the scheme and of the key's SHA-1: SparkIV.*

### Texture dictionaries (`.wtd`)

A `.wtd` is an RSC5 resource: `u32` magic `0x05435352`, `u32` type `8`, `u32`
flags, then one zlib stream (with its two-byte zlib header). The stream holds the
virtual segment and then the physical one. A segment's size is its page count
(11 bits) times 256 shifted left by its page shift (4 bits). In the flags, the
virtual segment has bits 0 to 10 and 11 to 14, the physical one bits 15 to 25 and
26 to 29. *Observed: the inflated size is the sum of both in every dictionary
read.*

A pointer's top four bits name its segment, `5` virtual and `6` physical, and the
rest is the offset. The dictionary has the pointer to its list of texture pointers
at `0x18` and the texture count (`u16`) at `0x1C`. A texture record has:

| Offset | Meaning |
|---|---|
| `0x14` | pointer to the name, `pack:/<name>.dds` |
| `0x1C`, `0x1E` | `u16` width and height |
| `0x20` | Direct3D 9 format: `DXT1`, `DXT3`, `DXT5`, or 21 for A8R8G8B8 |
| `0x24` | `u16` bytes in one pixel row, for a block format a quarter of a block row |
| `0x27` | `u8` number of mip levels |
| `0x48` | pointer to the pixels, largest level first |

*Observed on the 126 tiles, the 37 textures of `frontend_360.wtd` and the mod's
files.*

| Textures | Pixels a side | Format |
|---|---|---|
| `fradarNN` as shipped | 512, one level | DXT1 (58), DXT3 (5) |
| `radarNN` as shipped | 512, one level | DXT1 |
| `map1` to `map4` as shipped | 512, one level | DXT3 (`map1`), DXT5 |
| the mod's `map1` to `map4` | 1024, 2048 or 3072 | DXT1 or A8R8G8B8 |
| the mod's `fradarNN` | 512 | DXT1, A8R8G8B8 |

*Observed.* The report of 256-pixel vanilla `radarNN` tiles is wrong for this
install. The largest dictionary inflates to 256 MB, so it must be read as a
stream.

### How the pieces fit

- `NN` numbers a grid 12 tiles wide and 12 high from the north-west corner, row by
  row. Tiles of open sea are missing. The tiles meet without a seam, so the whole
  close-zoom map is 6144x6144. *Observed.*
- `map1` to `map4` are the north-west, north-east, south-west and south-east
  quarters. Each picture is cut too far out: a strip is missing at the outer
  edges, and the two edges at the middle of the map are black for 2 of 512 pixels
  (4 of 1024 and 15 of 3072 in the mod). The codec moves each quarter inwards by
  2.5 of 512 pixels, rounded down. *Observed: a fit against the tiles puts each
  shipped quarter 1.8 to 2.8 pixels too far out. #218 gives 2.5.*
- Transparent texture pixels are open sea and are drawn black. *Observed: alpha
  is 0 to 1 of 255 there in the shipped quarters.*

### World bounds

The tile map covers world x and y from -3000 to 3000, with north (greater y) at
the top; one tile is 500 world units. *Observed: the 28,360 car nodes of the
game's own `paths.img` lie on the drawn roads. Fitting the bounds to the
brightest pixels under the nodes gives a middle of (-1, -1) and half spans of 3000
and 2999. Half spans 20 units larger or smaller already lose a fifth of the
score.* No published source for the bounds was found.

A `nodesNN.nod` file has a 16-byte header (`u32` counts of nodes, car nodes, other
nodes and links) and then 32-byte nodes, car nodes first, with x and y as `i16`
eighths of a unit at `0x14`. *Observed.*

### Marker positions from the scripts

A compiled script (`.sco`) starts with six `u32`: magic (`0x0E726373` encrypted,
`0x0D524353` plain), code size, local count, global count, flags and a signature.
The code follows, encrypted by the cipher above, then the initial values of the
locals and the globals. *Observed: the sizes add up in all 366 scripts, which are
all encrypted.* *Instruction set and plain magic: GTAMods, SCO.* The positions are
constants in the code.

| Markers | Script | Position | Proof |
|---|---|---|---|
| 50 unique stunt jumps | `stunt.sco` | the middle of the take-off zone, whose two corners are the first two of the five points the script registers for each jump | equal to the block 15 records of SGTA400 bit for bit and in the same order; the other six saves hold the same records |
| 200 pigeons | `initial.sco` | the pickups created with model hash `0x98952AEB` (`cj_pigeon_1`), in creation order | equal to the 200 pigeon pickups of SGTA404 bit for bit and in the same order |
| 30 most wanted | `main.sco` | the address given with police records 1 to 30, the record's number being the first argument | equal to the database in SGTA400 bit for bit; `mostwanted.sco` places 29 of the 30 targets there and the other one 3 units away; the address texts in `american.gxt` name the matching districts |

*Observed.* On the map image, 273 of the 280 markers lie on drawn land, although
three quarters of it is open sea. The episode scripts were not read. The saves of
both episodes carry the same 50 stunt jump records.

Sources: [galaxygas/Eyefinder PR #13](https://github.com/galaxygas/Eyefinder/pull/13),
[GTAmodding/GTAIV-Issues-List #218](https://github.com/GTAmodding/GTAIV-Issues-List/issues/218),
[GTAMods Saves (GTA 4)](https://gtamods.com/wiki/Saves_(GTA_4)) and
[GTAMods List of statistics (GTA4)](https://gtamods.com/wiki/List_of_statistics_(GTA4)).
