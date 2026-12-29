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

- **How the game loads the pickups.** It reads the total at anchor + 4, then all 650
  records, and copies each of the first *total* records into the place its pool index
  names. It does not check the index, so a record inside the total must keep a valid
  one: -1 there would be written outside the table. A place is free when the type byte
  (record + 0x48) is 0; the game writes only the others when it saves. The `u32` at
  record + 8 is the address of an object that stood there when the game was saved, and
  0 for most. *Confidence: verified.* *Source: the pickup code in `GTAIV.exe`; the
  type is 3 for all 399 pigeons in SGTA404 and SGTA412, and 2 of them have an address.*
- **Seagulls** are told apart the same way. A pickup's index is the order the scripts
  create it in, in all three games: this holds for all 417 pickups that the scripts
  create in SGTA404 and for the 217 and 216 others in the episodes. The fifty gulls of
  The Lost and Damned come at index 217 to 266 and are object 431, those of The Ballad of
  Gay Tony at 216 to 265 and are object 1396. *Confidence: inferred.* The order is
  verified, but every save at hand has all gulls shot, so no living one was seen. The
  object numbers follow from the order of the games' object lists, which gives the known
  numbers of the weapons and the parachute. The count of shot gulls (statistics 143 and
  211) rejects a wrong reading. *Source: `initial.sco` of the episodes; `*.ide`;
  SGTA401, 402, 403 and 414 saves.*
- A shot bird raises statistic 361 in the base game, 143 in The Lost and Damned and 211 in
  The Ballad of Gay Tony. A stunt jump that lands sets the record's `completed` byte and
  raises both statistic 270 and the count at anchor + 5; the first try sets `found` and
  raises statistic 269. *Confidence: verified.* *Source: `GTAIV.exe`.* In the episodes the
  statistics do not follow: SGTA401 and 402 have 50 jumps in block 15 and 0 in
  statistic 270.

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
- A bowling win counts only after a full game. `tenpinbowl.sco` raises the statistic
  for a half game too, so SGTA404 has one win and its bowling entry is 0.
- The third word is a handle to a protected variable. Protected values are in a
  table after the globals, at anchor + 280304 + handle. A handle can differ between
  playthroughs, so it has to be read from its global: the counter of the vigilante
  missions has handle 248 in SGTA400 and 236 in SGTA404 and 412. Globals 64832 to
  64837 hold the handles of the activity masks of the three friends, required and done
  in turn (132 to 152 in all three saves). The bits are 4
  boating, 5 bowling, 6 darts, 7 drinking, 8 eating, 9 helicopter rides, 11 pool, 12
  shows and 13 strip club. The required mask is 0 until the friendship starts, then
  14784 for Little Jacob, 13232 for Brucie and 14560 for Packie.
- **When an entry is counted.** The script that finishes something sets its flag and
  adds the entry's weight to "done" of its category, and only if the flag was 0. Then it
  works out statistic 0 from the categories again, and `main.sco` does that once more
  when a save is loaded (*inferred* from the call it waits for). What is counted where:

  | Entry | When it is counted | Kept besides |
  |---|---|---|
  | Minigame | with the first win | |
  | Friend | with the last activity; the friend scripts do nothing for one whose bit is set | |
  | Random character | with the last meeting | the record below |
  | Vigilante | when the counter becomes exactly 20 | protected counter, handle in global 8195, equal to statistic 359 |
  | Most wanted | at a kill, once the counter is 30 | protected counter, handle in global 8211, equal to statistic 360 |
  | Stunt jumps | by `main.sco` within five seconds, once statistic 270 is 50 | global 9191, 1 once counted |
  | Pigeons | by `main.sco` within five seconds, once statistic 361 is 200, with the reward | global 64894, 1 once counted |

  *Source: the scripts named; the values in SGTA400, 404 and 412 agree.*
- **Roman's taxi jobs** count for nothing but statistic 258, "Number of Taxi Fares completed". There are ten, from
  "Jamaican Heat" to "Russian Revolution", and Roman offers none after the tenth. *Verified:* 10 in SGTA412, 8 in
  SGTA404, and 0 in SGTA400, the save with 100%. The first job draws an order for the ten passengers and
  another for the ten destinations. Three arrays of ten words keep them, from the block 3 anchor: at 84048
  whether the fare at each place is driven (1) or was tried in vain (2), at 84116 its passenger and at 84180
  its destination, both 0 to 9 and -1 before the first job. The next fare is the first place without a 1, so
  one that failed comes again. *Source: `roman8p.sco`, `roman8m.sco`; both orders are permutations in the three
  saves, with 0, 8 and 10 places driven.*
- **Series in a drawn order.** Four series are drawn anew for each playthrough. Each
  keeps two arrays by place in that order: whether the place is done, and which job
  has that place. So job *k* is done when the place that holds *k* is done. In each
  100% save the second array is a permutation and all places are done; before a series
  starts all its places hold the same number. *Verified on SGTA400, 404, 412 and 401.*

  | Series | Game | Done, from the block 3 anchor | Job, from the block 3 anchor | Places |
  |---|---|---|---|---|
  | Assassinations | base game | 92484 | 92552 | 9 |
  | Little Jacob's drug deliveries | base game | 85380 | 85512 | 10 |
  | Stubbs' dirty laundry | The Lost and Damned | 84780 | 84912 | 5 |
  | Bike thefts for Angus | The Lost and Damned | 87804 | 87936 | 10 |

- **Exotic Exports:** global 64548 is an array of ten words, one per place in the order
  in which this playthrough wants the cars. 2 means delivered. All are 2 in SGTA400,
  where statistic 469 ("Number of Exotic Exports done") is 10, and 0 in the two early
  saves, where it is 0. `roman10m.sco` draws the order each time it runs and does not
  save it, so a save tells how many cars are delivered and not which. Until 2026-12-26
  this page read the array as one word per car; that was wrong. The order does stand in the save while `roman10p` runs;
  see "Clothes, phones and mission targets".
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
entry is done in them, that a 0 means missing is **inferred** from the base game. The
order inside a table is the one the scripts name.*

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
- What the episodes keep about their own series. *Confidence: verified.* *Source: the
  scripts named; SGTA401, 402, 403 and 414.* The numbers are globals of the episode:

  | Series | Script | Kept | Counted |
  |---|---|---|---|
  | Gang wars | `gangwar1.sco`, `gangwar2.sco` | number won 39219 | when it is exactly 25 |
  | Bike races | `roadrash.sco` | one bit for each race 10457, races won 39118 | when all twelve bits are set |
  | Club management | `tonym1.sco` to `tonym8.sco` | shifts done 43674, 1 after the first 43675 | from the eighth on |
  | Drug wars | `drugwars*.sco` | number won 42919 | from the 25th on |
  | Triathlons | `racesp.sco` | one word for each: BOABO 42997, Alderney City 42998, Charge Island 42999; counted 43636 | when all three are 1 |
  | Base jumps | `basejumping.sco` | one word for each of fifteen, from 42976; target jumps 43629, vehicle jumps 43630, helicopter jumps 43631; counted 42974 | when each kind has five |

  The bit of a bike race and the word of a base jump are the race's and the jump's number
  in the list the launcher script holds, which also gives the place on the map. Statistic
  207 counts repeated base jumps too.
- The score of a mission of The Ballad of Gay Tony is kept a second time, in 26 words from
  global 43464, 0 before there is one. `main.sco` fills the statistics from them after a
  mission. *Verified:* the 26 pairs agree in SGTA402, 403 and 414.
- The 50 unique stunt jumps of block 15 exist in the episodes too, with their own
  flags: all 50 are done in SGTA401 and SGTA402 and none in SGTA403 and SGTA414. The
  episodes do not count them.
- The Ballad of Gay Tony keeps the best score of each mission as a float statistic,
  from 0 to 100, and -1 before there is one: 189, 190, 193, 194, 202, 213 to 227, 230
  to 234 and 237. "Blog This!" has two, one for each part, which makes 26.
  SGTA402 holds 26 times 100; SGTA403 and 414 hold 17 lower scores and nine times -1.

### Feats, tours and bridges

None of this counts toward 100%. The scripts keep it in plain globals, which only `startup.sco`
sets back, when a new game begins, or in the statistics. Each story has globals of its own:

| What | Script | GTA IV | The Lost and Damned | The Ballad of Gay Tony |
|---|---|---|---|---|
| Five helicopter tours, one word each | `manhat_heli_tours.sco` | 8697 | 9250 | 9299 |
| Fourteen bridges flown under, one word each | `stat_bridge.sco` | 64627 | 38686 | 42877 |
| Perfect group dance: Maisonette 9, Hercules | `busstop.sco` | | | 30174, 30175 |
| Championships of the L.C. Cage Fighters | `fightclubring.sco` | | | 10482 |
| Booty calls, how often for each of twelve women | `bootycall.sco` | | | 43755 |

The scripts give the achievement for each right where they write it, under these conditions:

| Achievement | Condition in the script |
|---|---|
| Sightseer | all five tour words are 1 |
| Under The Radar | all fourteen bridge words are 1 |
| TBoGT: Catch the Bus | both dance words are 1 |
| TBoGT: Bear Fight | the counter of championships goes up |
| TBoGT: Four Play | statistic 212, flags hit with a golf ball, is above 3 |
| TLAD: Get Good Wood | statistic 138, racers knocked off, is 69 or more |
| One Hundred And Eighty | statistic 321, darts 180s, goes up |
| Warm Coffee | statistic 315, scored with a girl, goes up; in The Ballad of Gay Tony after a booty call |
| Liberty City Minute | globals 9068 and 9069 are 1, which the credits set, and the hours in 9072 are 30 or less |

*Confidence: verified for the bridges, the tours of the base game, the dances, the championship,
the booty calls and statistics 138, 212, 315 and 321; the rest is documented by the scripts, and
no save has it.* *Source: the scripts named; the seven saves, 2026-12-28:*

- The bridge words that are 1 are as many as statistic 281 in every save: 14 in SGTA400, 1 in SGTA402,
  403 and 414, none in the others.
- SGTA400 has one tour and statistic 267 is 1. That one counts repeats too.
- SGTA402, 403 and 414 have the perfect dance at Hercules and not at Maisonette 9, one championship
  each and 7 flags hit. SGTA401 has 22 racers knocked off.
- The last woman called, global 43725, is the one whose word is 1: number 8, Tami, in SGTA402 and
  number 5, Cindy, in the other two.

An older save has the same words. They are 0 in it as long as the feat was not done.

The twelve women are Jojo, Taylor, Vikky, Ana, Dana, Cindy, Tania, Lily, Tami, Domino, Heidi and Simone,
in the order of the script. The last two were cut and nobody meets them (gta.fandom.com, "Booty Call"),
so the checklist has ten. The words of the five girlfriends for the same thing, from global 33843, are
taken back when one likes Niko less than 60, so the checklist asks for the statistic.

Hi-lo cards (statistic 179) can only be played in the clubhouse, which is gone after Get Lost
(gta.wiki, "Hi-Lo"). Bowling and QUB3D can be played in both episodes and count for nothing there.

Liberty City Minute goes by the clock of `storytimer.sco` and not by the playing time: global 9072 has the
hours, and the script leaves it alone once the credits were seen or it is above 31. SGTA400 has both words at 1
and 20.99 hours, though it was played for 37.7; SGTA404 and SGTA412 have 0 and 4.24 and 6.69 hours, their
playing time. *Confidence: verified.*

Seven feats are not in the save. The program counts most of them in memory, beside a statistic that only adds up:

| Achievement | What it takes | Where | What the save has |
|---|---|---|---|
| Turkey | three strikes in a row | the bowling script, in a variable of its own | strikes (330) |
| Rolled Over | five rolls of a vehicle within 60 seconds | `0x5CF3B0` | rolls (264) |
| Chain Reaction | ten vehicles blown up within 10 seconds | `0x5CF0F4` | chain reactions (263) |
| Finish Him | ten counters within 4 minutes | `0x5CF450` | counters (292) |
| One Man Army | five minutes at six stars in one go | `0x5CF94C` | time at six stars (46) |
| Walk Free | an escape from four stars or more | `0x5CF7D7` | stars evaded (279) |
| It'll Cost Ya | a taxi ride from one island to another that was not skipped | `taxi.sco`, in variables of its own | miles in taxis |

*Confidence: verified in `GTAIV.exe` (Complete Edition) and the scripts.*

Statistic 84 is the longest wheelie in metres: `GTAIV.exe` (Complete Edition, at `0x5CF034`) gives "Wheelie
Rider", which asks for 500 feet, once it is at least 152.0.

"Adrenaline Junkie" of The Ballad of Gay Tony asks for more than 760 metres of free fall in one jump: the script
`parachute_player` takes the height at which the parachute opens from the one at which the fall began, and gives
the achievement (62) when the difference is above 760.0. It writes that difference nowhere. Statistic 89, called
the longest free fall, is not it: it is 27.27 in a save with all fifteen base jumps done and 334.31 in another.
Statistic 208 is the lowest height at which the parachute was opened. *Confidence: verified in the script; the save
cannot tell how far a player is.*

### Random characters

Statistic 286 counts the random characters met: 13 in SGTA400, 1 in the two early
saves. The game has fourteen and counts ten. The other four are Cherise, Clarence,
Ivan and Jeff.

`main.sco` keeps a record of 36 bytes for each at the block 3 anchor + 156272, in the
order Badman, Brian, Cherise, Eddie, Gracie, Hossan, Ilyena, Ivan, Jeff, Marnie,
Clarence, Mel, Pathos, Sara. The word at 0x0 is 0 while the character cannot be met,
the word at 0x1c is the next meeting (99 when none is left), and the word at 0x20 is 0
once the character was met. The met ones equal statistic 286 in all three saves.
*Confidence: verified.* *Source: `main.sco`; SGTA400, 404 and 412 saves 2026-12-26.*

Meetings count from 1, so the word at 0x1c less one is how many are done, and it is 0
before the story brings the character up. After a meeting the script sets how much later
the next one can be, in hours of the game, and pays:

| Character | Meetings | Until the next | Dollars |
|---|---|---|---|
| Brian | 3 | 48, then 168 | 100, 200, 500 |
| Jeff | 3 | none, he rings; then 96 | 1000, 5000, 0 |
| Marnie | 2 | 48 | Niko gives 500 each time, or all he has |
| Sara | 2 | 24 | 0, 1000 |
| Eddie, Pathos | 2 | 24 | 0 |
| Ivan | 1 | | 1000 |
| Badman, Hossan, Mel | 1 | | 500 |
| Cherise, Clarence, Gracie, Ilyena | 1 | | 0 |
| Malc (The Lost and Damned) | 2 | 48 | 500, 0 |
| Dave (The Lost and Damned) | 1 | | 500 |
| Arnaud (The Ballad of Gay Tony) | 2 | 48 | 0, 500 |
| Margot (The Ballad of Gay Tony) | 2 | 24 | 0 |
| Daisie (The Ballad of Gay Tony) | 1 | | 500 |

*Verified:* Brian's record holds 3 in SGTA404 and SGTA412, so two of his three meetings
are done; the third waits for day 11, 14:03, in the first and is due in the second.
*Source: the scripts of the meetings, which all carry this table with the names.*

The other words are the next meeting: 1 while it waits (0x4), its day, month, hour and
minute (0x8 to 0x14, -1 without one), and 1 once it is due (0x18). The script of a last
meeting writes 0, four times -1, 0 and 99 there, and the thirteen finished characters of
SGTA400 hold just that. Global 34180 counts the met ones again, for the achievement.
The episodes keep a record of 80 bytes for each of three characters, with the same first
nine words: from global 27893 in The Lost and Damned (Brian, Dave, Malc) and from global
30258 in The Ballad of Gay Tony (Arnaud, Daisie, Margot). The word at 0x24 is 1 while
the character is on the map; `main.sco` takes the blip away once none is due. *Confidence:
verified.* *Source: `dave.sco`, `arnaud2.sco`, `main.sco`; SGTA401, 402, 403 and 414.*

### Friends' respect and liking

Every contact has a record in the scripts: 84 words from global 10982 in the base game,
228 from global 12307 in The Lost and Damned and 229 from global 12383 in The Ballad of Gay
Tony. Word 2 is 1 while the contact is a friend who can be called. Words 11 and 12 (12
and 13 in The Ballad of Gay Tony) are respect and liking, whole numbers from 0 to 100, and
the four words after hold what was shown last. When they differ, `main.sco` copies the
value into the friend's statistic, which is what the game shows. The friends are contacts
0 Roman, 3 Little Jacob, 7 Dwayne, 8 Brucie and 13 Packie; 6 Terry and 7 Clay (1 is Jim);
3 Armando and 7 Henrique. *Confidence: verified:* record and statistic agree for every friend
in SGTA400, 404, 412, 401, 403 and 414. In SGTA402 the statistics say 100 and the records 45
to 68. *Source: `main.sco`.* Whether a changed
number also brings the friend's special ability or a new activity was not tried.

### Girlfriends

Five words from global 34043 (plus 156248 in block 3) say where the protected table holds how much each girlfriend
likes Niko: Michelle, Kate, Alex, Kiki and Carmen, in this order. A word is 0 until she has been dated, and then the
number read at that place is the empty first one of the table, which is 0. The number is a float from 0 to 100, and
statistics 36, 38, 32, 34 and 30 hold a copy. *Confidence: verified:* SGTA412 has Michelle at 100 and nobody else,
SGTA404 has her at 88, and SGTA400 has all five, with Kate at 59. *Source: `main.sco` and the five `dating_*.sco`.* The
episodes have no girlfriends.

An edit writes both. The scripts change the number, keep it between 0 and 100 and write the copy after it
(`dating_michelle.sco` 3889 to 4128, and the same in `date_activity.sco`, `date_food.sco` and `go_on_date.sco`); no
script reads the copy. In SGTA400 every one of the statistics is 100 while Kate's number is 59, so the game also takes
a save where they differ. The limits below are compared with the number each time. *Confidence: verified* in the
scripts; an edited save was not tried in the game.

| Who | From | Until | Rings from |
|---|---|---|---|
| Michelle | First Date (96) | The Snow Storm (34), for good | 6 to 23 |
| Kate | Waste Not Want Knots (59) | Blood Brothers (52) | 8 to 0 |
| Kate | a day after Undertaker (53) | That Special Someone (14) | 8 to 0 |
| Kate | the end of the story, after the deal alone | | 8 to 0 |
| Alex, Kiki | the second half of Out of the Closet (41), and Blow Your Cover (33) | | 6 to 2 |
| Carmen | the second half of Out of the Closet (41) | | 13 to 6 |

*Confidence: read from the scripts, not tried in the game.* `main.sco` switches the scripts of the dates on and off with
three of its flags for the course of the story, 38 for Michelle, 37 for Kate and 56 for the three others, and
`internet_dating.sco` asks for two open islands (statistic 363) with Alex and Kiki. The flags in the three saves agree. The
hours are two numbers in each `dating_*.sco`, and en.wikigta.org has the same. The wikis agree on what opens each of them
and on Michelle's end. None mentions Kate's rest after Blood Brothers, and they let her go only with the last choice or with
Mr. and Mrs. Bellic, where the script has That Special Someone.

- **They begin** at 65 (Michelle), 60 (Kate) and 50 (the others). Below 40 all but Michelle end it by text message.
  en.wikigta.org has 60 for that. One from the internet can be written to again after some days.
- **Special help** is offered above 60, after a night with her; Carmen also rings above 90 without one. The scripts have
  the numbers; what the help is comes from guides: Alex halves the prices of clothes for 24 hours, Carmen fills the
  health, and Kiki takes away wanted stars, up to three in most guides and one or two in gta4.net. Michelle and Kate
  have none.
- **What moves the number**, from the scripts: coming in time 1 to 3, late -1; a car she likes 2, one she does not -2;
  clothes 2 and -2, and 1 or 2 for single pieces; a game won 2, lost 1, broken off -1; a show 2, a strip club 3; leaving
  early -2 or -5; not coming, cancelling or ringing while she sleeps -1. A place she goes to brings a quarter of her opinion
  of it less 5, and gta4.net says that this opinion falls with every visit. A first date that bores or frightens her costs
  15 and one that is missed 25, and breaking up by phone 100.
- **What each likes best** comes from guides, and `skills.toml` names only what two of them agree on.

*Sources: [Grand Theft Wiki](https://www.grandtheftwiki.com/Girlfriends_in_GTA_IV),
[WikiGTA](https://en.wikigta.org/wiki/Dates_(GTA_IV)), [gta4.net](https://www.gta4.net/friends-and-girlfriends/),
[gta4.tv](https://www.gta4.tv/gta4/guides/girlfriends).*

### What opens when, and what ends

[`story.toml`](../../packages/gta-iv/story.toml) holds what each item of the three checklists waits for. It
was read from `main.sco` of the game and of both episodes, which keeps one list for each contact: missions,
waits for other contacts, calls, friends and islands.

| What | How the game decides it |
|---|---|
| Out of the Closet | has two halves; most of the later story waits for the first alone. The checklist has the mission only once, so the story reads the first half from the mission table |
| Islands | Algonquin with mission 33, Alderney with 60, six stars before that. Pigeons, jumps and wanted people count to the island they are on |
| Police computer | after mission 22; its script lists the wanted people of the open islands |
| Friends' activities and special help | with the friend. They pause while the story sends the friend away: Little Jacob twice, Packie once, all of them before the last missions |
| Car thefts | after No. 1, Smackdown and the Alderney safehouse |
| Assassinations | after mission 82 |
| Clubs in The Ballad of Gay Tony | closed between missions 131 and 132 |

**Ivan, Cherise and Clarence** can be lost: each is met again only when the player let them live in the
mission in which they first appear. None of the three counts toward 100%.

The friends' last pause begins when missions 14 and 72 are both done, in either order. A window closes with the
first of the things that end it, so each item has two windows, one until 14 and one until 72, and is open while
one of them is. Packie is away until 72 is done, so his last window only ends with 14.

### Who gives what, and the details

`[[person]]` in `story.toml` names whoever asks for a job: the one whose mark is on the map, or who rings. The
game's own list of contacts gives most of them, and the names of the missions in the checklist begin with
it. Seven missions stand there under somebody else than the one who asks, so for these the person comes from the
wikis, which agree with each other:

| Mission | Contact list | Who asks |
|---|---|---|
| Crime and Punishment | Faustin | Roman |
| The Master and the Molotov, Russian Revolution | Faustin | Dimitri |
| Undertaker | Francis | Packie, by phone |
| Weekend at Florian's | Roman | Ray, by phone |
| That Special Someone | Roman | the contact at the United Liberty Paper |
| Buyer's Market (The Lost and Damned) | Billy | Elizabeta |

The two missions after the choice stand under "Finale": Roman's wedding is his, the last one is Little Jacob's.
The choice itself, police computers, minigames, birds, stunt jumps, gang wars, bike races, triathlons and base
jumps have nobody.

Hours, clothes, rewards and calls are not in the save. They come from gta.wiki and Grand Theft Wiki, and one was
written down only where two sources agree, or one of them with the scripts or a save:

| What | What to know about it |
|---|---|
| Special help needs a friend's liking at 75% | guides give 60 for Roman, Little Jacob and Dwayne, 70 or 75 for Brucie and 75 for Packie. The friend's record in the save holds 75 for all five, see below |
| Packie goes out from 15:00 | gta.wiki has 16:00, Grand Theft Wiki and gamepressure 15:00 |
| Eddie Low between 20:00 and 4:00 | from his script; the wikis have 22:00 |
| Sara's second meeting costs 500 dollars | from her script. Guides have one of the two only at night, but do not agree on which, and neither script looks at the hour |
| Prizes after 10 to 50 gang wars and drug wars | the 100% needs 25 of them. `gangwarc.sco` and `drugwarscontrol.sco` compare the count with 10, 20, 30, 40 and 50, and all but the first of The Lost and Damned also wait for a flag of the story; gta.wiki names the missions, but none for the 30 gang wars |
| A bird on the airfield, six on Happiness Island, two jumps on the water, one jump at the Civilization Committee | read from the places on the map |

*Confidence: community sources, checked against each other.* The prizes and hours were not tried in the game. All
nine races, all exports, all of the Fixer's jobs and all stunt jumps have no prize of their own.

### What a mission pays

The money of a story mission stands in one table that the compiler put into every mission script of the three games: a
function for each strand of the story, with a case for each mission of it, hands the amount to a helper that calls
`ADD_SCORE` (0x537379A8). The strand and the place in it are the first two numbers of the mission's row in `main.sco`,
which also names its number and its script. An amount of 0 is none, and 10 is what the table gives for a place that it
does not know. *Confidence: script; not checked in the game. The one amount of the table that was known before agrees:
250,000 for Three Leaf Clover.*

| Mission | What the table does not say |
|---|---|
| The Holland Play (`playboy4.sco`) | the table has 0; the script pays 25,000 of its own for Dwayne's death |
| Blood Brothers (`francis5.sco`) | the table has 0; the script pays 10,000, or 20,000 after the call from the roof |
| If the Price is Right (`finale1a.sco`), A Dish Served Cold (`finale1b.sco`) | 250,000 and 0 |
| Blog This! (`tony4a.sco`, `tony4b.sco`) | 500 and 2,000: it counts as its second part and starts with the first |

The assassinations have a table of their own in `bell3m.sco`, a case for each target in the order of the checklist: 3,000,
3,000, 3,000, 4,000, 6,500, 7,500, 4,000, 3,000 and 3,000. The bag of Industrial Action has 10,000 more. A triathlon pays
1,000 (`racesp.sco`). The gang wars, the drug wars and the bike races work their pay out while they run, and the
checklist does not name it. *Confidence: script.*

### How friendships rise

The checklist has a category for the five friends of Niko, with the liking of each, and
[`skills.toml`](../../packages/gta-iv/skills.toml) the ways to raise it.

- **The level is 75.** Word 69 of a friend's record is 0 at first and 75 once his special help is set up, with three
  numbers of the help behind it. It is 75 for all five friends in SGTA400, and for Roman and Little Jacob in SGTA412.
  *Confidence: verified* that the number is there; that the game compares the liking with it is inferred from two
  wikis, which name the same number.
- **It begins at 50.** Respect and liking are both 50 in the records of Brucie, Packie and Dwayne in SGTA404, before Niko
  works for them. Missions move them from there. *Confidence: verified.*
- **In the episodes no liking brings anything**, so their friends are not in this category: no word of the records of
  Terry, Clay, Armando and Henrique holds 75 in SGTA401 and 414, and gta.wiki says that their help does not wait
  for the friendship.
- **90 for the achievement** Liberty City (5): all friends who are still alive. It is no item.

| What | Points of liking | Source |
|---|---|---|
| An outing with three stops | about 20 | seen with Little Jacob (talk page of Grand Theft Wiki); gta.wiki gives for Roman 8 for a strip club, 7 for Burger Shot, 5 for a bar and 4 for darts, which comes to the same |
| A drug delivery | 1, and 3 of respect | gta.wiki; the talk page saw the same 1 |
| Coming late | -5 | both |
| Leaving the friend behind | -10, and -5 of respect | gta.wiki; the talk page saw 10 for not driving him home |
| Saying yes to his plan and ringing back at once to cancel | 0 | Grand Theft Wiki, gta4.net |
| A race for Brucie | 1 | gta.wiki alone, so it is not in `skills.toml` |

What an outing brings with Brucie, Dwayne and Packie is not published, so their ways have no time. The activity scripts of the game would tell. The minutes of an outing are an estimate. *Confidence:
community sources, not tried in the game.* When Roman cannot be reached comes from gta.wiki alone; both saves in
which he is a friend agree. He is dead after the deal: mission number 91 is the deal and 92 the other way, for SGTA400
has 92 done and Roman still a friend.

### How Terry and Clay get tougher

The Lost and Damned keeps how tough the two are in the statistics 168 (Terry) and 169 (Clay), `f32`, and once more in
the globals 11142 and 11143. Both begin at 20 and end at 100, which SGTA401, a finished save, holds for both. The checklist has a
category for it, and [`skills.toml`](../../packages/gta-iv/skills.toml) the ways to raise it.

| What | Points for each of the two who is alive |
|---|---|
| A mission in which they ride along, or any other with them as backup | 8 |
| A gang war won with them as backup | 4 |
| Losing a wanted level with them as backup | 0.64 for one star, and twice as much for each star more; nothing after a cheat |
| Riding close beside them, within 14 m and faster than 5 m/s | 0.96 every 30 seconds |

- **What it brings:** health from 350 (Terry) and 475 (Clay) up to 1000, armor, aim, damage and better weapons. The
  game works these out when the number rises and keeps them beside it, so the two statistics alone are not to be edited.
- **The 13 other members** have a record of seven words each from global 38938 on, the level at word 3: one more for
  each job they survive, best at 7. A dead one is replaced by a new one at level 1, so it is no item: SGTA401 holds 3, 2
  and eleven times 1.
- **Billy, Jim, Brian and Jason** have a level from global 39059 on that only their own missions raise.
- **The Ballad of Gay Tony** has nothing with a level that brings something: its scripts count fights, wins, jumps,
  shifts and drug wars.

*Confidence: verified* for the place of the two numbers, which SGTA401 holds in the statistics and in the globals.
The start at 20, the points and what they bring are read from `ability_backup.sco`, `gangwar1.sco` and the scripts of
the missions, which agree, and were not tried in the game. No save of the episode below 100 was at hand.

## Values that can be edited

An edit is offered only where the save holds the value once, or where every other place
that has to change with it is known, and the game reads it when it loads. These have
`edit` in the layout:

| Value | Place | Limits |
|---|---|---|
| Money, shown money, health, armor and their highest values | block 1 | as in the layout |
| Rounds for each weapon the player holds | block 1 anchor + 0x98, ten `u16`, one per slot | 1 to the most the game lets the player carry |
| The weapon in a slot, main game only | block 1 anchor + 0x70, ten `u32`, one per slot | the numbers of that slot in `WeaponInfo.xml` |
| Hour of the day | block 0 anchor + 0x34 | 0 to 23 |
| Respect and liking of a friend | the friend's record, see above | 0 to 100, the script's own limits |

- **Weapons:** the ten `u32` at block 1 anchor + 0x70 hold the weapon in each slot:
  unarmed, melee, handgun, shotgun, SMG, rifle, sniper, heavy, thrown and special. The
  number is the weapon's place in the game's list: 1 to 3 melee, 4 and 5 thrown, 7 and 9
  handguns, 10 to 18 the other weapons of the base game, 20 + *n* for `EPISODIC_n`, and
  46 for the parachute's slot.
  *Confidence: verified.* All 47 weapons in the seven saves lie in the slot that
  `WeaponInfo.xml` names for them. The highest number of rounds is `ammomax` of the
  same file. The layout names the rounds by weapon, so an empty slot takes none.
  65535 is without end, the reward for 100%; SGTA401 and 402 hold more than `ammomax`
  (5000), so the game reads larger numbers too, but the editor does not write them.
  The minigun has no `ammomax` and stays read-only.
- **Another weapon in a slot:** an empty slot has the number 0 and no rounds, a filled one its weapon and the rounds,
  and nothing else in the save repeats them. *Verified* in fifteen different sets of slots from saves of all three games;
  the slots lie in the save once in each. An edit writes the same: a number of the slot itself and rounds up to
  `ammomax`. *How the game takes a weapon that the editor gave was not tried.*
- **Hour:** the fraction at `simple_vars.hour_fraction` belongs to the minute alone
  (minute / 60 in all seven saves), so the hour can change without it.

These stay read-only, with the reason:

| Value | Why |
|---|---|
| Minute | `hour_fraction` holds it a second time |
| Day, month, day of the week | they belong together, and how is not proven |
| Weather | three linked values; which pairs are allowed is not proven |
| Highest wanted level | stored four times, each with a level of chaos that goes with it |
| Which weapon a slot holds, in the episodes | the numbers that each of them takes are not all seen; one from another slot has no known effect |
| Position | stored twice, and the game goes on at the safehouse; it is shown on the map |
| Never tired, fast reload, fireproof, free health care | 0 in every save; the effect of another value is not seen |
| Clothes, statistics | kept again in other blocks or in the scripts' data |

### Checklist items that can be marked

The checklist marks an item in the save where every value the game writes with it is
known. `mark` in `progress.toml` holds them; the values that go with an item are the ones
in the sections above.

| Category | What is written with an item | Not done again |
|---|---|---|
| Unique stunt jumps, all three games | the record, the count in block 15; in the base game also statistic 270 and, with the last one, the entry | yes |
| Pigeons and seagulls | the record becomes a free place, the statistic follows; the game counts the entry and gives the reward | no, the game reuses the place |
| Most wanted, vigilante | the record or the count, the protected counter; the entry with the last one | yes |
| Minigames, all three games | the entry | yes |
| Activities with friends, all three games | the bit; the friend's entry with the last one | yes |
| Random characters, all three games | the character's record becomes that of a finished one, the entry | no, the meetings that were left are not known |
| Random characters met | the word, statistic 286 and global 34180 | yes |
| Gang wars, drug wars, club management | both counters; the entry with the last one | yes |
| Bike races, triathlons, base jumps | the bit or the word, their counters; the entry with the last one | yes |
| Mission scores of The Ballad of Gay Tony | score and statistic | yes, as never scored |
| Friendships | the liking in the friend's record, and nothing else; the special help is an item of its own and stays read-only | yes, as one point below |
| Girlfriends | the number and its statistic, after the first date | yes, as one point below |

- The game's own percentage (statistics 0, 133 and 187) moves by the share of the entry.
- A random character who is marked before the story brings them up is still brought up
  by the story. The game then lets the meetings happen and does not count them again.
- Statistic 269 (stunt jumps found) and the races won (210) are left as they are, and so is
  global 34180 when a random character is marked as finished: nothing is counted by them
  but an achievement.

These stay read-only, with the reason:

| Category | Why |
|---|---|
| Story missions | what the story offers next is in the scripts' data of each contact |
| Brucie's races | drawn in an order per borough; three protected counters (globals 64679 to 64681) say how far it is |
| Exotic Exports | which car is next is drawn once and stands among the locals of a script; see "Clothes, phones and mission targets" |
| Assassinations, drug deliveries, bike thefts, dirty laundry | a job script that is saved while it runs holds the job it is at and finishes the series itself (`bell3p.sco`, `jacob3p.sco`, `jim3p.sco`, `stubbs3p.sco`) |
| Car thefts | `car_theft_texts.sco`, saved while it runs, counts the cars in a variable of its own |
| Special abilities | the friend's entry in the phone holds the ability too |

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

## Where the player saved

`player.coords` (block 1 anchor + 4, three floats) is where the player stood when the game
was saved. It equals the second copy at anchor + 84 in all seven saves, the saved camera
stands a few metres away, SGTA404 is at the first safehouse, and SGTA412, an autosave, is
somewhere else. After loading, the game goes on at the safehouse. *Confidence: verified.*

## Areas

`common/data/info.zon` lists the neighbourhoods as boxes: name, type, two opposite
corners, level and the label of their text. The texts are in the table `MAIN` of
`common/text/american.gxt`; a file under `update/` takes the place of either. *Confidence:
verified on the Complete Edition install, 2026-12-26.*

- There are 263 boxes with 74 names, and every label has a text. A neighbourhood is up to
  a few dozen boxes, so an outline is one box and a name repeats.
- A box that is wholly under sea level is a tunnel under a river. It would hide what is
  over it on a map, so it is left out. With that rule the smallest box seen from above
  names the same neighbourhood as the smallest box in space for all but 10 of 1171
  pickups and stunt jumps; those 10 are at bridges and tunnels. 16 lie in no box.
- The Lost and Damned has a zone file of its own that moves one border a little; The
  Ballad of Gay Tony has none. The map uses the base game's file for all three.
- `map.zon` has boxes for the boroughs in the same form. Its labels have no text, but the
  level of a box says which borough it is: 0 is Broker with Dukes, 1 Bohan, 2 Algonquin and
  3 Alderney. The boxes reach far out over the water. The reader gives them after the
  neighbourhoods, by these names.
- **Each neighbourhood names its borough**: that of the box around its middle. No file says
  where Broker ends and Dukes begins (the level in `info.zon` is the same almost everywhere),
  so the reader has the 12 labels of Broker and the 8 of Dukes, as grandtheftwiki.com lists
  them ("Broker", "Dukes"). Charge Island is one of Dukes there, though its box in `map.zon` is
  Bohan's. The five bridges between boroughs name none, and the box they are over counts.
- `american.gxt` is a GXT file of version 4: tables by name, each with the hash of a label
  (one-at-a-time, in lower case) and the place of its text in UTF-16.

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

### The marks of the map

- `pc/textures/blips.wtd` holds the marks of the game's map, the letters and faces of
  the contacts among them. Each episode has its own at the same path below `TLAD` or
  `TBoGT`. Together they are 345 pictures, most of 64 by 64 pixels, others down to
  16 by 16. *Observed on 2026-12-27.*
- The episodes call their contacts `episode_blip_1` and so on, and each means others by
  them. The codec `gta-iv.map-icons` therefore puts `tlad/` or `tbogt/` before the names
  of an episode's file. Other marks with the same name in two files are the same picture,
  but for the weapons of TBoGT. *Observed.*
- The compiled main scripts say which mark belongs to whom: a table from the contact to
  the number of the mark, one from the mission to the contact, and one with a mark for
  each place friends can be taken to. The native function `6a90123d` gives a mark its
  picture. *Observed for all contacts in `packages/gta-iv/world-map.toml`; what is only a
  fitting picture is called so there.*
- The game marks no QUB3D machines, stunt jumps, pigeons or seagulls on its map.

### World bounds

The tile map covers world x and y from -3000 to 3000, with north (greater y) at
the top; one tile is 500 world units. *Observed: the 28,360 car nodes of the
game's own `paths.img` lie on the drawn roads. Fitting the bounds to the
brightest pixels under the nodes gives a middle of (-1, -1) and half spans of 3000
and 2999. Half spans 20 units larger or smaller already lose a fifth of the
score.* No published source for the bounds was found.

### Roads

`gta-iv.roads` reads the 64 files `nodesN.nod` of `pc/data/cdimages/paths.img`, which
the game's traffic drives by. The map is cut into 8 by 8 squares with a file for each:

| Part | Size | What is read |
|---|---|---|
| header | 16 bytes | the numbers of all nodes, of those for vehicles (they come first), of the others, and of links |
| nodes | 32 bytes each | at 18 the first link, at 20 and 22 x and y in eighths of a metre, at 28 flags |
| links | 8 bytes each | the file and the number of the node a link leads to, at 5 its lanes: bits 0 to 2 lead there, bits 3 to 5 back |

The flags of a node: the number of its links in bits 16 to 19; bit 21, an expressway;
bit 23, a yard, an alley, a parking lot or the airfield; bit 25, for boats, which is
left out. A link between two expressway nodes is a highway, one with a node of bit 23 a
lane, any other a street. A node without links is a place to park or to stand.

*Source of the layout: GTAMods, "Paths (GTA4)", which calls it incomplete, gives no
meaning for the lanes, and counts the flags from a place four bits further on. Observed
in the files of all three games:* the number of links agrees with the first link of the
next node for every vehicle node; all 45,376 pairs of links say the same number of lanes
from both sides; of 121 pieces of expressway with an opposite carriageway beside them,
all 121 have it on the left when bits 0 to 2 lead there, as right-hand traffic wants;
drawn by flag, bit 25 is the water around the islands and bit 23 the airport and yards.

The episodes have files of their own with 5 % more links, nearly all of bit 23. The map
uses those of the base game for all three.

### Marker positions from the scripts

A compiled script (`.sco`) starts with six `u32`: magic (`0x0E726373` encrypted,
`0x0D524353` plain), code size, local count, global count, flags and a signature.
The code follows, encrypted by the cipher above, then the initial values of the
locals and the globals. *Observed: the sizes add up in all 366 scripts of the base
game, which are all encrypted.* *Instruction set and plain magic: GTAMods, SCO.*

The positions are constants in the code. `script.rs` follows the code one instruction
at a time with a stack of its own and tells of each call of a game function, each call
of a script function, each stored value and each switch, with the arguments it knows.
The readers in `gta_iv/` look for what a script does ("the first place it marks on the
map"), never for an offset. A reader that does not find what it expects, or the number
of places it expects, fails with the reason and the layer shows none. Each episode has
its own `script.img`; the cipher and its key are the base game's.

**Base game**

| Markers | Script | Place shown |
|---|---|---|
| Story missions | `main.sco` (missions and contacts), the mission's own script | the contact that gives the mission; for a mission that starts without one, the first place its script marks on the map |
| Brucie's races | `brucie5m.sco` | the start of each race |
| Minigames, friend activities | `main.sco` | the first place with the activity's map icon, in the script's order; QUB3D the last inside place `puzzle.sco` knows, where the machine stands; boating and helicopter rides the first place their scripts mark |
| Exotic Exports | `roman10m.sco` | the one place where all ten are delivered: where a car stands is drawn |
| Assassinations | `bell3m.sco` | the place of each target |
| Girlfriends | `dating_michelle.sco` | in front of the home of each: where the car stands when she is brought home, 2 to 7 m from where she is picked up. The scripts of all five have the same list. While a mission waits at the house of Kate's family, she is picked up elsewhere |
| Drug deliveries | `jacob3m.sco` | the place of each job |
| Car thefts | `main.sco` | Stevie's garage, for all 30 |
| Random characters | the script of each meeting | where the script of the next meeting creates the character. The word at 0x1c of the character's record says which one that is |
| Roman's fares | `roman8m.sco` | where the passenger of each fare waits, with a line to where they go, by the numbers the save keeps for both. Before the first job it has none, and the mark is at the cab depot |
| Vigilante | the placements of the map | police stations where cars are parked, see below |
| 50 unique stunt jumps | `stunt.sco` | the middle of the take-off zone, whose two corners are the first two of the five points the script registers for each jump, with a line to the middle of the landing zone, whose corners are the next two. The fifth is where the camera stands |
| 200 pigeons | `initial.sco` | the pickups created with model hash `0x98952AEB` (`cj_pigeon_1`), in creation order |
| Pickups that come back: 120 weapons, 57 first aid, 40 body armour | `initial.sco` | see "Pickups that come back" below |
| 30 most wanted | `main.sco` | the address given with police records 1 to 30, the record's number being the first argument |

**Pickups that come back.** `initial.sco` of each story creates every pickup with the same command (hash `0x675E5940`:
model, how it comes back, rounds, place, turn, handle). `0x3FC62578` is `cj_first_aid_pickup` and `0x972DAA10`
`ec_bpjacket`, the body armour (the name is in `minigame.ide`). The model of a weapon is worked out by a function of
the script, which is called right before with the weapon's number in the game's list (block 1 has the same numbers).
All 217 of the base game and of The Lost and Damned and the 216 of The Ballad of Gay Tony are on drawn land.
*Verified by the test `real_data.rs` on the owner's install.* The pigeons are created by the same command and come back
never: their second argument is 3, that of a weapon 15 and that of first aid and armour 2.

**Places in the city.** `main.sco` of each story fills a table with the places that the map has an icon for: number,
place, kind, shop, icon, a number, borough. The numbers of the kinds and shops differ between the stories, those of the
icons do not: 21 Burger Shot, 22 Cluckin' Bell, 24 internet café, 46 pool, 47 bar, 49 bowling, 50 clothes, 51 club,
52 darts, 56 helicopter tours, 57 restaurant, 59 gun shop, 61 fire station, 66 strip club, 70 comedy club, 71 cabaret,
75 Pay 'n' Spray, 79 garage, 91 car wash, 109 golf, 110 arm wrestling, 113 air hockey, 120 cage fights; what they show
is seen in the textures of `blips.wtd`. 121 (one place in Westminster in The Ballad of Gay Tony) is unknown and left out.
The clothes shops share an icon; their shop numbers go up as Russian Shop, Modo, Perseus. The three shop scripts keep one
list of shops, which has the same four places: Hove Beach, North Holland, Middle Park East and The Exchange.
*Verified on the owner's install: 58, 64 and 67 places, without garages, triathlons and icon 121 (`real_data.rs`).*
What a story uses is told by `startup.sco`, which starts the script of each kind: the clothes shops only in the first
story, `ambcomedyclub` and `ambcabaret` not in The Ballad of Gay Tony.

**Things in the city.** Codecs `gta-iv.city-thing-positions`, `.tlad-` and `.tbogt-` (`gta_iv/city_things.rs`,
`gta_iv/world/rooms.rs`). They read no script but what stands where ([gta-iv-world.md](gta-iv-world.md)):

- `startup.sco` ties a script to a model with the command `0x71C30148` (name, hash of the model, two numbers, reach), so
  wherever the city has such a thing it can be used: `puzzle_launcher` (QUB3D), `vendor`, `burgervendor`, `nutvendor`,
  `sprunk`, `atmobj`, `telescope`. All three stories tie the same models of these kinds.
- A **room** that can be walked into is a model of its own kind, from the section `mlo` of the lists of models: its name and
  seven numbers, then a line for each thing in it (model, place, turn), then its parts from `mloroomstart` to `mloend`. It
  stands in the city like any other model, and what is in it is turned with it. 114 rooms have a name in the codec. The
  stairs of the apartment houses are models by the floor (`harlgen`, `projectsg`, `ten_strgrnd1`), so those within 45 m are
  one house. Tunnels and platforms are left out.
- An episode adds its own lists by the lines `IDE`, `DELAYED_IDE` and `IPL` of its `content.dat`.
- `common/data/maps/ambient.ipl` (`ambientE1.ipl`, `ambientE2.ipl`) has the points where a script waits, by its name: cable
  cars, toll booths, the card game of The Lost and Damned (`hi_lo_cards`), the way up the Rotterdam Tower.
- The **stations** are the rows of `common/data/paths/tracks*.dat` whose fourth number is not 0; the fifth is the name.
- On the owner's install, in every story: 99 food stands, 76 places with telescopes, 31 with cash machines, 26 with drinks
  machines, 26 stations, 41 houses with stairs, 3 toll plazas and 5 arcade machines (6 in The Lost and Damned); 89, 99 and
  113 rooms. *Verified by the test `real_data.rs`.*
- The unknown icon 121 of The Ballad of Gay Tony is 9 m from the room `e2_maison`, so it is Maisonette 9.

**The episodes**

| Markers | Game | Place shown |
|---|---|---|
| Story missions, minigames, friend activities, random characters, stunt jumps | both | as in the base game |
| 50 seagulls | both | the pickups in creation order |
| Bike thefts | The Lost and Damned (`jim3m.sco`) | where each bike stands |
| Dirty laundry | The Lost and Damned | the first place of the job, for four of the five: the third is drawn from seven places |
| Gang wars | The Lost and Damned (`gangwarc.sco`) | the ten places where a war breaks out |
| Bike races | The Lost and Damned (`racelauncher.sco`) | the start of each race |
| Mission scores | The Ballad of Gay Tony | the mission's place, except the second part of "Blog This!", which starts by phone |
| Club shifts | The Ballad of Gay Tony (`clubsecurity.sco`) | the door of the club |
| Drug wars | The Ballad of Gay Tony (`drugwarscontrol.sco`) | the ten places where a war breaks out |
| 3 triathlons | The Ballad of Gay Tony | the start of each |
| 15 base jumps | The Ballad of Gay Tony (`basejumplauncher.sco`) | where each jump starts |

The 25 gang wars and the 25 drug wars are only counted: the save does not say where one
was won. Their items stand at the ten places in turn.

No place at all: the special abilities of friends (a phone call, wherever the player
is), the friendships (the friend says on the phone where he waits) and the weapons for
wars won.

*Observed on the Complete Edition install, 2026-12-26.* What holds it up:

- The stunt jumps, take-off and landing, equal the block 15 records of SGTA400 bit for bit and in the same
  order. The pigeons equal the 200 pickups of SGTA404 the same way, and the most
  wanted the police database of SGTA400; `mostwanted.sco` places 29 of the 30 targets
  there and the other one 3 units away.
- The fourteen bridges lie in the middle between the two boxes that `stat_bridge.sco` watches on either
  side. The same script marks each bridge on the map for a moment, and those points are at most 32 units away.
- Every place lies inside the map. On the map image all lie on drawn land but for two
  of the nine assassinations, three stunt jumps in each game, four pigeons and one
  seagull of The Ballad of Gay Tony, although three quarters of the image is open sea.
- A test reads all of this from an install when `SA_MOD_MANAGER_REAL_GTA_IV_ROOT` names
  one, and expects the counts above.

### Parked police cars

Vigilante work begins in any police car, so the map shows where one is easy to find.
`common/data/images.txt` names the archives of the map in `pc/data/maps`; each keeps its
placements in `<name>_stream0.wpl` and the numbers after it. These are binary: a header of
17 `u32` with the version (3) first, the count of the objects at 0x4, two counts that are
0 in every file at 0x8 and 0xC, and the count of the parking places at 0x10. The objects
follow with 48 bytes each, then the parking places with 56 bytes each: `f32` x, y and z
first, and flags at 0x2C. Bit 2 of the flags marks the places for the police; the ones for
fire engines and ambulances have bits of their own.

73 places have the police bit. The game does not fill each of them every time, so places
closer than 60 units are taken as one station, and only stations with three or more are
shown: 12 of them, 5 in Broker, Dukes and Bohan, 6 in Algonquin and 1 in Alderney. The parts of
the city that are open from the start come first, and in each part the most central station.
*Observed on the Complete Edition install, 2026-12-27.* gta.wiki has police cars at the
stations of all boroughs and the most at the one of the airport, where the files have the
largest group too.

Sources: [galaxygas/Eyefinder PR #13](https://github.com/galaxygas/Eyefinder/pull/13),
[GTAmodding/GTAIV-Issues-List #218](https://github.com/GTAmodding/GTAIV-Issues-List/issues/218),
[GTAMods Saves (GTA 4)](https://gtamods.com/wiki/Saves_(GTA_4)) and
[GTAMods List of statistics (GTA4)](https://gtamods.com/wiki/List_of_statistics_(GTA4)).

## Clothes, phones and mission targets

Read 2026-12-28 from the scripts of the three games and compared with seven saves. Global `g` stands in block 3 at
20076 + 4 g after the size; an array is its length and then its elements.

**Clothes (base game only).** One word for each garment, 1 once it is owned: tops from global 8230, pants 8276, shoes
8303, hats 8324, glasses 8329, outfits 8333. The arrays are longer than what the game gives out. The shop scripts
`binco_brook_s` (the Russian shop, 34 pieces), `modo_manhat_5` (24) and `perseus_manhat_8` (22) name the number, the
price and the text of each piece; Modo's prices are elsewhere. Five come from a mission or from Happiness Island: top 27
(`happytshirt`), top 43 (`gerry2`), hat 3 (`packie3`), outfits 15 (`jimmy3`) and 16 (`ray2`). *Verified: SGTA400 has
exactly these 85, and its 22 purchases at Perseus for $16,900 are the prices of the list; SGTA404 and SGTA412 have the
nine that Niko starts with.* The shops of the episodes are never started.

**Phone.** Bit `b` of the ringtones is `CP_RINGTONE_(b+11)`, bit `b` of the themes is `CP_ANIMTM_b`:

| | GTA IV | The Lost and Damned | The Ballad of Gay Tony |
|---|---|---|---|
| Ringtones | global 194 | 197 | 198 |
| Themes | global 195 | 198 | 199 |

22 ringtones (bits 5 to 24, 27, 28) and 12 themes (bits 1 to 12) are sold. Bits 25 and 26 are the song of the busker,
which `ambbusker.sco` gives with the third gift; no save here has them, and they are in no list.

**Mission targets of The Ballad of Gay Tony.** `main.sco` (194990 to 207451) works the score of a mission out from 2 to
7 targets. It keeps the best result of each one in a statistic of its own (1 to 39, 121 to 179, 238 to 252, 335 to 358,
423 to 428, 462, 470, 471), -1 before the mission is played. The limits are in global 43139 + 12 m + w for mission m in
the order of the scores: w 0 and 1 the time, 2 and 3 the damage at most, 4 headshots, 5 accuracy, 6 speed (the statistic
divided by 1,670), 7 vehicles destroyed, 11 milliseconds, which are compared in whole seconds. The special targets are
1. *Verified: SGTA402 has 100% in every mission and meets all 107; the scores of SGTA403 follow from its targets.* Two of
the 109 are left out, the damage in "I Luv LC", because their statistics were not found. The statistic of the helicopter
damage in "Not So Fast" is 462, inferred from the saves in which that mission was not played.

**Other finds**

- Statistic 318 counts pool games cleared from the break, and 329 bowling games with 300 points.
- Globals 30169 to 30171 of The Ballad of Gay Tony are 1 once the dance reached 200 points in Bahama Mamas, Maisonette 9
  and Hercules. The order of the clubs is inferred.
- Global 10982 + 84 c + 41 is 1 while a friend offers help: c is 0 for Roman, 3 Little Jacob, 7 Dwayne, 8 Brucie, 13
  Packie. It follows from a liking of 75, which the friendships of the checklist show already.
- **Stevie's cars and Exotic Exports by name.** Both orders are drawn once and stand among the locals of a script that is
  saved while it runs. The record of a script in block 3 begins with its name, and its locals 134 bytes after the first
  letter of that.
  - `car_theft_texts`: local 514 is the length of the list plus one, 515 on the order, 546 the place in it. The numbers
    are those of the script's own table of models: 0 Banshee, 1 Bobber, 2 Bobcat, 3 Buccaneer, 4 Comet, 5 Cavalcade,
    6 Cognoscenti, 7 Coquette, 8 DF8-90, 9 Dilettante, 10 Dukes, 11 Contender, 12 Faggio, 13 Infernus, 14 Intruder,
    15 Manana, 16 Huntley Sport, 17 Moonbeam, 18 NRG 900, 19 Patriot, 20 PMP 600, 21 Rancher, 22 Rebla, 23 Sabre GT,
    24 Sentinel, 25 Sultan, 26 Super GT, 27 Turismo, 28 Voodoo, 29 Washington.
  - `roman10p`: local 552 is the length, 553 on ten rows of car, place and position. The cars are in the order of the
    choice in `roman10m.sco`: Banshee, Cavalcade, Feltzer, Intruder, Patriot, PMP 600, Sabre GT, NRG 900, PCJ 600, Sanchez.
  - Both names stand in other lists of the save too. The record of the first is the one with more than sixteen zeros
    behind the name, and that of the second comes after the list of what is loaded.
  - *Verified on one save each: SGTA400 for Stevie, SGTA412 for the exports. Both orders are permutations.* Without the
    record the save has only the count, which is 0 before the job begins, and the checklist says no more than that.
- Comedy and cabaret acts, websites, television and the song service keep nothing for each one.
