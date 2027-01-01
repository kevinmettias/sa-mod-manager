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
  (`GameFiles/Resources/Texture.cs`, `GameFiles/RpfFile.cs`), and the path files
  (`GameFiles/Resources/Node.cs`, `GameFiles/FileTypes/YndFile.cs`):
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
and 14 do not count. The checklist still lists groups 6 (bail bonds, arms
trafficking, hunting and rampages), 8, 12 and 14 (golf and tennis with friends), in
categories that say so; group 4 is one entry, `MGSP`, whose name is not known. Any 14 random events give the full 5 points; until then each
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
each label. The triathlons and sea races are named as the races themselves are on the
screen (`triathlonsp.c`, `offroad_races.c`): the list's own names for them are of other
places, such as South Coast for the northernmost race. `FHPB` and `DHP1` have no text there. The table gives `FHPB` the number of
the mission `finale_heist2_intro.c`, the planning meeting of the Big Score, and `DHP1`
that of `docks_prep1.c`, so they are named after their heist.

**Other flag words** in the block (*Source: `flyunderbridges.c`,
`photographywildlife.c`, `photographymonkey.c`*):

- `BRIDGES_FLOWN_UNDER_FLAGS`, `_2` and `_3`: 96 bits for flights under bridges
  and knife flights together. Bits 33–36 and 50–60 are the 15 knife flights;
  every other bit is a flight under a bridge. The script can set 53 of them, 0 to
  32, 37 to 49, 61 to 64 and 67 to 69, and counts every one it sets, so the
  checklist has 53 flights. The text of the game speaks of 50 bridges.
  *Confidence: verified — 10 and 1 set bits equal `SP_UNDER_THE_BRIDGE_COUNT` and
  `SP_KNIFE_FLIGHTS_COUNT`.*
- `WILDLIFE_PHOTOGRAPHY_FLAGS`: bits 4–11, 14, 16, 18, 19, 21–26, 29 and 31 are
  the 20 animals. *Confidence: documented; no owner save has one.*
- `PHOTOGRAPHY_MONKEY_FLAGS_1` and `_2`: the 50 monkey mosaics, 32 to a word.
  *Confidence: documented; no owner save has one.*

### Results, medals and extra content

None of this counts toward the game's 100%. The checklist has it in categories that
say so. "Owner's save" here is the Enhanced save at 50.8%, 2026-12-26.

- **Best result of a mission:** `fStatCompletion`, a float in
  `FLOW_STRUCT.MF_MISSION_ARRAY.MF_MISSION_STRUCT_n` beside `completed`, and in each
  record of `SAVED_RANDOM_CHARACTERS`. It is the share of objectives met in the best
  run. Exactly 100 is gold, above 50 silver, the rest bronze; a skipped mission is
  stored as 50. *Confidence: verified — the 6 missions and 7 strangers at 100 in the
  owner's save equal the game's own counter of golds,
  `FLOW_CUSTOM_STRUCT.iMissionGolds` (13), and `completed` agrees with the completion
  list, which has one entry for both versions of a heist. Source: `mission_stat_watcher.c`.*
- **Missions without a medal:** 14 of the 94 have no objective, so they have no gold
  entry: `FIB4I`, `FB4P3` (Getaway Vehicle), `FH2I`, `FINI`, `FINC`, `FINC2`, `MEA1`,
  `MEJ1`, `MET1` and `DRF1` to `DRF5`. The Third Way keeps its result in record 26,
  `FINC1`. *Source: `mission_stat_watcher.c`,
  `standard_global_init.c`.*
- **Heist approaches:** `MF_CONTROLS_STRUCT.MF_CONTROL_INTIDS.INT_HEIST_CHOICE_*`
  holds the chosen approach: jewel store 1 smart, 2 loud; docks 3 freighter, 4
  offshore; agency 6 fire crew, 7 roof; the Big Score 8 subtle, 9 obvious. A
  preparation of only one approach is listed once that approach is chosen or the
  preparation is passed. *Confidence: 1 and 4 verified, the others documented.*
- **Strangers and freaks:** bit 2 of `RC_FLAGS` is set when the mission is passed (the
  word is then 63). This proves the five that are no entry of the completion list:
  What Lies Beneath, Grass Roots - The Pickup and The Drag, Paparazzo - The Meltdown
  and The Highness. 41 have objectives and so a gold medal. *Confidence: verified — the
  flag agrees with the completion list for all 58 that are on it, rampages included.
  Source:
  `randomchar_controller.c`.*
- **Rampages:** `RAMPAGE_SAVED_ARRAY`, `MedalIndex` 1 bronze, 2 silver, 3 gold.
  *Confidence: documented; the owner's save has no 3, and none is in the counter of
  golds. Source: `rampage1.c`.*
- **Flight school:** `PILOT_SCHOOL_SAVED_ARRAY`, `eMedal` 3 is gold, a score of 90 or
  more. **Shooting range:** `SHOOTING_RANGE_SAVED_ARRAY`, `SRANGE_ROUNDn_MEDAL` with the
  same values; three rounds for each of six weapon types and four for the rail gun.
  Both keep a record for each character and never replace a better one, so the best of
  the three counts. The rail gun is listed once one of its rounds has a medal, because
  the first version of the game does not have it. *Confidence: documented. Source:
  `pilot_school.c`, `range_modern.c`.*
- **Triathlons and off-road races:** `TRI_RANKS_BestRank_0` to `2` and
  `OFFROAD_RANKS_BestRank_0` to `5` hold the best place, 0 before the first finish.
  They have places and no medals, so the checklist asks for a first place.
  *Confidence: documented. Source: `triathlonsp.c`, `offroad_races.c`.*
- **Properties:** `PROPERTIES_SAVED_DATA`, 16 records with `propertyOwner`: 0 Michael, 1
  Franklin, 2 Trevor, 145 nobody. The Vanilla Unicorn becomes Trevor's in the mission
  Hang Ten. *Confidence: verified — the five owned in the owner's save belong to
  characters who can own them. Source: `standard_global_reg.c`, `trevor4.c`.*
- **Peyote plants:** `PEYOTE_PICKUP_OF_TYPE_FOUND`, four words of flags: 15 plants on
  land, 6 that make a bird, 6 in the sea, and the secret ones. *Confidence:
  documented; no owner save has one. Source: `animal_controller.c`.*
- **Murder mystery:** `MURDER_MYSTERY_PROGRESS`, 7 bits, all set when it is solved: four
  writings on walls, the drowned body, the letter in Solomon Richards's office and the
  body in the mine. *Confidence: documented; 0 in the owner's saves. Source:
  `murdermystery.c`.*
- **For-sale signs:** `FOR_SALE_SIGN_DESTROYED_FLAGS`, 15 bits. *Confidence: documented;
  0 in the owner's saves. Source: `forsalesigns.c`.*

- **Parachute jumps:** `BASEJUMP_SAVED_STRUCT.BJ_iCompletedFlags`, a bit a jump, in the
  order of the checklist; the names are those the script shows. The list's two entries
  are done when all six from the ground, or all seven from a helicopter, are.
  *Confidence: documented; 0 in the owner's saves. Source: `bj.c`.*
- **Stock car races:** `COUNTRY_RACE_SAVED_STRUCT`, a flag for each of the five cars,
  which the first place wins (`COUNTRY_RACE_bStallionUnlocked` and four more); after the
  fifth race they start over, and the flags stay. *Confidence: verified — all five are set
  in the owner's saves, with the next race back at the first and a best time beside it.
  Source: `country_race_controller.c`.*
- **Stunt plane time trials:** `SPTT_DATA_SAVED_STRUCT.SPTT_TIMES`, the best time of each
  of the five in whole seconds, rounded up. The script holds the slowest time for gold and
  for bronze: 70 and 130 seconds, 75 and 120, 72 and 120, 120 and 170, 115 and 180; silver
  ends halfway between. A trial flown within the time for bronze opens the next. The rank
  beside the times is the place in a race with one plane, always 1. *Confidence: verified —
  the owner's saves have 67, 72, 56, 104 and 112 seconds, and the times for the medals are
  those [the wiki](https://gta.wiki/w/Stunt_Plane_Time_Trials) lists. Source:
  `stunt_plane_races.c`.*
- **People for the Altruists:** `RANDOM_EVENTS_SAVED.RE_NUMBER_OF_PEDS_DELIVERED`. The
  fourth opens the camp for a fight, and winning it writes 1000. *Confidence: the count is
  verified (3 in the owner's saves), the 1000 documented. Source: `altruist_cult.c`.*
- **Stocks:** `FINANCE_SAVED_ARRAY.Profloss`, what all sales made or lost so far.
  *Confidence: documented; a loss in the owner's saves. Source: `appinternet.c`.*
- **Money spent:** the integer stats `SP0_MONEY_TOTAL_SPENT`, `SP1_` and `SP2_`, added up.
  *Confidence: documented. Source: `achievement_controller.c`.*

- **Director Mode:** `DIRECTOR_SAVED_STRUCT`. `BitsetCharacterStoryUnlock`,
  `BitsetCharacterHeistUnlock`, `BitsetCharacterSpecialUnlock` and
  `BitsetCharacterAnimalUnlock` have a bit for each actor, `BitsetTravelLocationRevealed` one
  for each place, and `DirMode_LaunchCount` is how often a scene was started. The order of the
  bits is in `progress/director.rs`; story bit 15 (Lester) and special bit 9 (the mime) are
  never set, and the game's own count leaves them out. Of the places, bits 0, 1 and 29 are not
  places to find. `DirMode_bookmarkcat10` to `19` are the ten actors that were played last,
  where 328 and 329 are the Online characters. *Confidence: the actors are verified (24 from
  the story, 8 of the crews and 2 special ones in an owner's save, which fit its missions),
  the rest documented; 0 in the owner's saves. Source: `director_mode.c`, and the scripts of
  the heist boards and random events that set the bits
  ([decompiled scripts](https://github.com/calamity-inc/GTA-V-Decompiled-Scripts)).*
- **Time in first person:** the 64-bit stat `FIRST_PERSON_CAM_TIME`, in milliseconds.
  *Confidence: verified — with the time in third person it makes up `PLAYING_TIME` within
  0.1 seconds. Source: `achievement_controller.c`.*
- **A weapon with every part:** the parts and the colour of each weapon, which are in the
  record of the weapons ("Weapons and ammunition"). The gun shop asks for each part it sells
  for the weapon, of the magazines and scopes only for the largest, and for a colour or a
  special finish. *Confidence: documented; none in the owner's saves. Source:
  `gunclub_shop.c`.*

**What the achievements for these ask:** 15 hours in first person, Online included; one weapon
with every part; for the Director Mode 1, 5 and 10 started scenes, where 5 and 10 videos from
the Rockstar Editor do as well, every actor of a kind unlocked and then a scene as one of them,
every place travelled to, and a scene as an Online character. *Source:
`achievement_controller.c`, `gunclub_shop.c`, `director_mode.c`.*

**What the achievements for the rest ask:** one person brought to the Altruists, stocks above
0, 200 million spent, and one gold medal or first place in each of six kinds of hobby
(flight school, shooting range, sea, street and off-road race, triathlon). *Source:
`achievement_controller.c`.*

**The save cannot prove these, so the checklist leaves them out:**

- The private fares of the cab company, and the other small jobs of a property. A bit is
  set when one was offered, and all of them are cleared when none is left (`main.c`).
- *Which* of the seven golden peyote plants were eaten. The save has only how many in the right order; see below.
- Three stars for three minutes with all three characters together (`ACH21`), and to be eaten by
  a shark (`ACH22`). `achievement_controller.c` gives both and keeps nothing.
- A vehicle with every part (`ACH28`). `carmod_shop.c` wants any part in each slot that the model has, turbo, colored
  smoke, xenon lights and bulletproof tires, and a window tint but on a motorbike. It looks at the vehicle in the shop
  and keeps nothing. The save has the parts of the vehicles in a garage, so a full one could be told as long as it is
  kept there, but not that there was none. Which slots a model has is in public dumps of the game
  ([DurtyFree](https://github.com/DurtyFree/gta-v-data-dumps)), whose numbers agree with the game's own for three cars in
  the owner's save; how a fitted turbo or smoke looks in the record of a garage is not verified.
- The seventh off-road slot in `OFFROAD_RANKS`: no race of the game's list uses it.

### Objectives, bail bonds, golden plants, garages and hold-ups

Read 2026-12-28 from the [decompiled scripts](https://github.com/calamity-inc/GTA-V-Decompiled-Scripts) and compared
with the owner's three saves.

**Objectives.** Each thing a mission asks for before it gives gold has an integer stat, `MS_*`, with the best result so
far and 1 more; 0 is none yet. The game writes it only when a result is better, so objectives met in different runs add
up. `func_1988` in `main.c` has the limit and the direction of each. 331 are shown in 120 missions. `MS_ARM3_TIME`,
`MS_DH2A_ACCURACY` and `MS_FH2B_GOLD_DROP_TIME` have no stat in any save, and of the fifteen of the assassinations ten
are only time and money, so the table has 318. *Verified: 50 and half of the share of objectives that are met, rounded
up, is the stored percentage of 60 of the 61 missions played in one save; the other is an assassination.* Of two
approaches or three endings only what was played can be played again, so the others are left out by the same rule as their
medals. The words are after [WikiGameGuides](https://docs.google.com/document/d/1S9HmPZJ3EtJxf0qo7qm3XcFqSMuFAsmVP7_yHGr5c3s)
and [PowerPyx](https://www.powerpyx.com/gta-v-gold-medals-walkthrough-all-missions/).

**Bail bonds.** `BAIL_BOND_SAVED_STRUCT.Launcher_Bit_Flags`: bits 0 to 3 are the jobs that are done (quarry, farm, hobo
camp, mountain), bits 4 to 7 the targets who were killed (`bailbond_launcher.c`). `ACH27` wants one alive. *Verified: all
four are done in one save, two of them alive, as the 100% list has them.*

**Golden peyote plants and the Beast.** `FLOW_CUSTOM_STRUCT.spInitBitset`: bits 11 to 13 count the plants eaten in the
right order, from Sunday to Saturday; bit 7 is set for all seven, 8 when the trail was followed, 9 when the fight was
lost and 10 when the Beast is beaten (`vehicle_gen_controller.c`, `player_controller.c`). *Documented; 0 in all saves.*

**Garages.** `VEHICLE_GEN_SAVED_DATA_STRUCT.VEHICLE_GEN_PROPERTIES.VEHGEN_<n>`, bit 5 when owned: 12 to 14 hangars, 15 to
17 marina slips, 18 to 20 helipads, 21 to 23 garages, each time Michael, Franklin, Trevor. *Verified: Trevor's hangar and
helipad and two garages in one save.*

**Hold-ups.** `SHOPROBBERIES_SAVED_STRUCT.ShopRob_NumTimesRobbed_Array.ShopRob_NumTimesRobbed0` to `18`, how often each
shop was robbed, in the order of `func_308` in `shoprobberies.c`. *Documented; 0 in all saves.*

**Hunting.** `HUNTING_HISCORE_FREE_MODE` is the best score, 30 for bronze, 60 for silver and 90 for gold, and
`CHALLENGE_FREE_MODE0` to `2` count the five challenges of each kind (`hunting_ambient.c`). *Verified: 79 and 1.*

Not in the save one by one: films, television, private fares (only how many were started), towing, stocks. Clothes have a
bit each (`COMPONENTS_ARRAY`), but which of them a shop sells was not read. Tattoos are kept only as those worn, and cars
bought on a website lose their mark on delivery.

### The stats

Three blocks hold the stats this package reads. Each is an array of records with no
fixed order, found by structure hash. The stat names are plain text in the user's
own `GTA5_Enhanced.exe`. *Confidence: verified.* *Source: the executable's text;
owner saves.*

- `CBaseStatsSaveStructure__CIntStatStruct`, `0x83125968`: 8 bytes a stat, name hash
  and signed 32-bit value (2599 and 2642 records).
- `CBaseStatsSaveStructure__CFloatStatStruct`, `0x21d25675`: 8 bytes a stat, name hash
  and 32-bit float.
- `CBaseStatsSaveStructure__CUInt64StatStruct`, `0xb8db3f29`: 12 bytes a stat, name
  hash, high and low half of a 64-bit value (106 records).

| Stat | Meaning | 1.6 / 47.8 / 48.6% |
| --- | --- | --- |
| `NUM_HIDDEN_PACKAGES_0` | letter scraps | 0 / 1 / 1 |
| `NUM_HIDDEN_PACKAGES_1` | spaceship parts | 0 |
| `NUM_HIDDEN_PACKAGES_2` | epsilon tracts | 0 |
| `NUM_HIDDEN_PACKAGES_3` | nuclear waste | 0 |
| `NUM_HIDDEN_PACKAGES_4` | submarine pieces | 0 |
| `USJS_FOUND`, `USJS_COMPLETED` | stunt jumps found and completed | 0 and 0 / 3 and 1 / 3 and 1 |
| `USJS_FOUND_MASK`, `USJS_COMPLETED_MASK` | one bit a stunt jump | bits as many as the counters |

`PLAYING_TIME`, a 64-bit stat, is how long the story was played, in milliseconds. In
the owner's saves it is the sum of `SP0_`, `SP1_` and `SP2_TOTAL_PLAYING_TIME` to the
millisecond, and between two saves of one evening it grew by as much as the one of the
character who was played. *Confidence: verified.*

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
flights, not all of them. The checklist counts all 50, 53 and 15. *Source:
`completionpercentage_controller.c`, `flyunderbridges.c`.*

## The progress table

Fixed offsets cannot describe the body, so `sa-mod-manager-gta-v-codec` appends a
table after the decrypted save, and `packages/gta-v/save-layout.toml` describes
that. It starts with the text `GTA-V-PROGRESS-8`; offsets count from the end of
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
| 0x28 | gold medals by the game's own counter |
| 0x2c | 1 when the body of the file was encrypted, else 0 |
| 0x30 | 19 counters, in the order of `COUNTERS` in `progress/items.rs` |
| 0x7c | how long the story was played, in seconds, -1 when not recorded |
| 0x80, 0x84 | where the uncovered squares of the map start (from the marker's end, negative) and how many there are, 0 when not recorded |
| 0x88 | how many whole squares the uncovered parts make up, rounded down |
| 0x90 | 28 item counts, one a section, the last at 0xfc |
| 0x100 | the sections |

Sections 0–7 are completion entries of 24 bytes (label 16, done u32, offset of the
flag in the decrypted save u32): missions 0x100, hobbies 0x778, strangers 0xb68,
random events 0xd48, miscellaneous 0x12e8, friends 0x1408, uncounted strangers
0x1468, uncounted activities 0x1780. Sections 8–18 are one byte an item: letter
scraps 0x18b8, spaceship parts 0x18ea, epsilon tracts 0x191c, nuclear waste 0x1926,
submarine pieces 0x1944, stunt jumps found 0x1962 and completed 0x1994, bridges
0x19c6, knife flights 0x19fb, wildlife 0x1a0a, monkey mosaics 0x1a1e.

Sections 19–22 are results of 24 bytes (label 16, done u32, best result i32): 80
missions 0x1a50, 63 strangers 0x21d0, 39 medals 0x27b8 (5 rampages, 12 flight school
lessons, 22 shooting range rounds), 9 places 0x2b60 (3 triathlons, 6 off-road races).
The best result is a percentage, a medal or a place, and 0 for none. An empty label
marks a mission or round this save cannot reach; once one version of a heist or of the
ending is passed, that includes the other versions. Sections 23–26 are one byte an item:
16 property owners 0x2c38 (0 nobody, 1 Michael, 2 Franklin, 3 Trevor), 27 peyote plants
0x2c48, 7 steps of the murder mystery 0x2c63, 15 for-sale signs 0x2c6a.

Section 27 at 0x2c80 holds 10 signed 32-bit words for each of Michael, Franklin and
Trevor, in the order cash, special ability, stamina, strength, lung capacity, driving,
flying, shooting, stealth and armour.

| Offset | Content |
| --- | --- |
| 0x2cf8 | 3 when the entries at 0x2d0c are there, else 0 |
| 0x2cfc | 3 when the places at 0x2d54 are there, else 0 |
| 0x2d00 | who is played: 0 Michael, 1 Franklin, 2 Trevor, -1 when not known |
| 0x2d04, 0x2d08 | hour and minute of the game clock, -1 when not known |
| 0x2d0c | 3 completion entries of groups that do not count: `OJHU` hunting, `SC_FR_GOL` golf and `SC_FR_TEN` tennis with friends |
| 0x2d54 | x, y and z (floats) of Michael, Franklin and Trevor, not a number when not known |
| 0x2d78, 0x2d7c | 1 when the ending took Michael, and when it took Trevor, -1 when not known |

| 0x2d80 | 3 when the save has a record of the weapons, else 0 |
| 0x2d84 | ammunition: 14 numbers (i32) for each of the three, in the order of `AMMUNITION` in `progress/weapons.rs`, -1 when no weapon takes it |
| 0x2e2c | weapons: 34 numbers (i32) for each of the three, in the order of `WEAPONS` there, 1 or 0, -1 when not recorded |
| 0x2fc4 | how far east and north (floats) the home of Michael, Franklin and Trevor is, not a number when not known; see "The characters' places" |
| 0x2fdc | 4 item counts for what follows: 3 figures, 13 parachute jumps, 5 stock car races, 5 stunt plane trials, each 0 when not recorded |
| 0x2fec | figures (i32): people brought to the Altruists, what was made with stocks, what the three spent, at most 2,147,483,647 |
| 0x2ff8, 0x3005, 0x300a | one byte an item: jumps landed, stock car races won, and the medal in each trial (3 gold, 2 silver, 1 bronze, 0 none) |

| 0x3010 | 9 item counts for what follows, in its order, each 0 when not recorded |
| 0x3034, 0x3038, 0x303c | i32 each: scenes started in the Director Mode, seconds in first person, weapons with every part |
| 0x3040, 0x305b, 0x3068, 0x3074, 0x308a | one byte an item, 1 when unlocked: 27 actors from the story, 13 of the heist crews, 12 special ones, 22 animals (the last is the wild animal), 27 places |
| 0x30a5 | 1 byte, whether an Online character was among the last actors |
| 0x30a8 | 5 item counts for what follows, in its order, each 0 when not recorded |
| 0x30bc | six numbers, -1 when not recorded: golden peyote plants, the Beast beaten, the best score of the hunt, and how many of the five challenges of the hunter, the camera and the weapons are done |
| 0x30d4, 0x30d8, 0x30e4 | one byte an item, 1 when done: 4 bail targets brought in alive, 12 hangars, marina slips, helipads and garages, 19 shops held up |
| 0x30f8 | 318 objectives of 8 bytes: the hash of the statistic, 0 when this save cannot play the mission, and its value |

The table ends at 0x30a8.

**Unrecorded is never "not done".** A section the save does not hold has the item
count 0, and a number it does not hold is -1 (or not a number).

## Writing a save

The codec writes a decoded save back (`encode = "gta-v.save"` in the layout):

1. It compares the table with one made from the body, and writes what differs into the
   body by name, together with everything else the game keeps about it (below).
2. It computes the title checksum and `CHKS` again.
3. It makes the table anew from the changed body. Every changed value must come back as it
   was given, and everything else must be as before, apart from what follows from the
   change: the counters, the percentage, the entry of a finished collection, the place of
   a race. Otherwise nothing is written. This refuses a change to a number that is only
   shown.
4. It encrypts the body with the same key, if the file's body was encrypted.

A save whose `CHKS` does not match, or whose body cannot be read, is refused. Nothing in
the body moves, so an unchanged save gives its own file back byte for byte. *Confidence:
verified on two Enhanced saves and one legacy save: the unchanged file is identical;
each of the 30 values changed alone comes back as written, with both checksums right and
only 2 to 4 words of the body different. Every item that can be marked, the two parachute
entries apart, was turned the other way and back in the two Enhanced saves, 1240 changes;
where the game keeps nothing more than the item (all kinds but stunt jumps, races, random
events and medals), the save was then the same to the byte, percentage, counters and title
included. The parachute entries were marked and read back in one save. Not verified:
loading an edited save in the game.*

### Cash and special ability

`SP0_TOTAL_CASH`, `SP1_…` and `SP2_…` are the money of the three characters. The scripts
load from this stat and keep it between 0 and 2147483647. `SPn_SPECIAL_ABILITY_UNLOCKED`
is the length of the special ability bar, 0 to 100. The game adds to it and does not work
it out from anything else. *Confidence: documented. Source: `main.c`,
`stats_controller.c`.*

### Skills

The other seven skills are stats that the game **works out again every few seconds** and
overwrites: a start value, what the character has done, and the points that scripts gave
him, rounded down and kept between 0 and 100. Changing only the stat would last until
the next update. The codec therefore also changes the points,
`PP_INFO_STRUCT.STAT_UPDATES.STATSm.SPn__STATS`, so that the game arrives at the new
value. *Confidence: verified — this sum gives exactly the stored number for all 63 skills
of three saves (seven skills, three characters). Source: `stats_controller.c`.*

| Skill, stat | `STATSm` | Start M / F / T | What counts |
| --- | --- | --- | --- |
| stamina `STAMINA` | 1 | 47 / 51 / 23 | (`DIST_RUNNING` − `STAT_OFFSET_1`) / 175, and the minutes of `TIME_SWIMMING` and `TIME_DRIVING_BICYCLE` |
| strength `STRENGTH` | 2 | 21 / 49 / 79 | (`UNARMED_HITS` − `STAT_OFFSET_2`) / 20 |
| lung capacity `LUNG_CAPACITY` | 3 | 22 / 46 / 28 | seconds of `TIME_UNDERWATER` / 30 |
| driving `WHEELIE_ABILITY` | 4 | 54 / 71 / 31 | (`NUMBER_NEAR_MISS` − `STAT_OFFSET_3`) / 50 |
| flying `FLYING_ABILITY` | 5 | 31 / 19 / 82 | minutes in planes / 10, minutes in helicopters / 10, `PLANE_LANDINGS`, and flight school medals |
| shooting `SHOOTING_ABILITY` | 6 | 79 / 24 / 69 | (`HITS_MISSION` − `STAT_OFFSET_6`) / 40, (`HITS_PEDS_VEHICLES` − `HITS_MISSION` − `STAT_OFFSET_7`) / 80, and shooting range medals |
| stealth `STEALTH_ABILITY` | 7 | 81 / 21 / 49 | (`DIST_WALK_ST` − `STAT_OFFSET_4`) / 45 and (`KILLS_STEALTH` − `STAT_OFFSET_5`) / 2 × 1.5 |

A gold, silver and bronze medal give 12, 9 and 7 points in a flight lesson (10, 7 and 5
in the first two for Trevor; 5, 3 and 2 in the fifth; none in the tenth and eleventh)
and 3, 2 and 1 in each of the 22 shooting range rounds.

Scripts add points for hobbies and events, too: 3 for each game of tennis won and for each bridge or knife
flight, 2 for a stunt jump and for driving from under 20 m/s to 53 m/s in one go, 1 for each pose of yoga.
[`skills.toml`](../../packages/gta-v/skills.toml) makes tasks of all this, with estimates of the time. The
program itself raises the special ability; how fast is not known.

When a skill reaches 100 for the first time, the game writes the play time to
`SPn_<skill>_MAXED`. The codec does the same, and does not touch one that is set.

### Armour

`PP_INFO_STRUCT.ARMOUR.SPn_ARMOUR`, 0 to 100, is put on the character when the save
loads. *Confidence: documented. Source: `startup_positioning.c`, `initial.c`.*

### The game clock

The native block `CSimpleVariablesSaveStructure` has the members `GameClockHour` and
`GameClockMinute`, unsigned 32-bit numbers (member type 0x06). They read 23:13, 19:55 and
3:32 in three saves. Names and types are in the save's own schema. *Confidence:
documented; that the game sets its clock from them follows from the names and from a
loaded game going on at the time it was saved, and was not tried with an edited save.*
The same block has the old, new and forced weather by number; what a number stands for is
not proven, so the weather is not offered.

### The completion list

Marking an entry does what the scripts do themselves when they finish one
(`standard_global_reg.c`): `Marked_as_Completed`, and the packed flag `891 + entry number`.
Taking a random event back also clears its `Runtime_defined_location`.

`completionpercentage_controller.c` adds everything up again at each start. The codec
writes the same results: `Game_Complete_Percentage`, `TOTAL_PROGRESS_MADE`, the percentage
in the title, `NUM_MISSIONS_COMPLETED`, `NUM_MINIGAMES_COMPLETED`, `NUM_ODDJOBS_COMPLETED`,
`NUM_RNDPEOPLE_COMPLETED`, `NUM_RNDEVENTS_COMPLETED` (never above 14),
`NUM_MISC_COMPLETED` (miscellaneous and friends together), and in whole percent
`PERCENT_STORY_MISSIONS`, `PERCENT_AMBIENT_MISSIONS` (strangers and 14 events together) and
`PERCENT_ODDJOBS` (hobbies and group 5). *Confidence: verified — worked out again for an
entry marked and taken back, all of these are what the game had stored in two saves.*

`Has_100_Percent_Been_Reached` is left alone: the controller sets it, and gives the reward,
when it finds 100%.

What else belongs to an entry decides whether it can be marked:

| Entries | What the game keeps besides | |
| --- | --- | --- |
| golf, darts, strip club, cinema, property and vehicle purchase, Chop, booty call, hookers, shop hold-up, all friend activities, hunting, yoga, cable car, car wash, fairground, shops, TV, stocks | nothing | can be marked |
| tennis | bit 5 of `TENNIS_SAVE_DATA.TENNIS_iSavedFlags`, set with the first win (`tennis.c`) | can be marked |
| random events | `RANDOM_EVENTS_SAVED.RE_VAR_COMPLETE.RAND_EVENT_Var<kind>`, one bit a variation; the scripts offer an event only while its bit is clear (`re_*.c`) | can be marked |
| races | the place or a won bit, and which race is open (below) | can be marked when open |
| missions | `FLOW_STRUCT`: the step each of the story's strands is at, which decides the next mission; also unlocks, calls and mails | read-only |
| strangers and freaks, rampages | `RC_FLAGS`, the next mission of the same stranger, unlocks and mails (`randomchar_controller.c`) | read-only |
| shooting range, flight school | the medals of each round and lesson for each character; the entry follows from them | read-only |
| parachute jumps | `BJ_iCompletedFlags`, a bit a jump: bits 3–6, 8 and 12 are the six base jumps, 0–2, 7 and 9–11 the seven from a helicopter; `FLAG_EXTREME4_BJUMPS_FINISHED` with the last of all, after which the player always has a parachute (`bj.c`, `initial.c`, `main.c`) | can be marked, one by one or each kind as a whole |
| bail bonds, arms trafficking | the step each job is at, and what it unlocks | read-only |
| spaceship parts, letter scraps, diving, sonar | set when all are brought in, with the reward | read-only |
| stunt jumps, under the bridge, knife flights | set with the 25th, 25th and 8th | follow from the single ones |

*Confidence: documented. Source: the scripts that call the function which marks an entry,
in root-cause/v-decompiled-scripts. For five entries, booty call, hookers, fairground, TV
and stocks, the script was not read; that they keep nothing else is inferred.* The bits of
the 60 random events agree with their entries in both Enhanced saves, so the pairing of kind and variation with an entry is *verified*. Two
events, the getaway driver and the crash rescue, add a heist crew member, which `main.c`
does at the next start from the same bit; taking the event back does not take the crew
member away.

### Races

| Races | Place or win | Which is open |
| --- | --- | --- |
| off-road 1–6 | `OFFROAD_RANKS_BestRank_n` | `OFFROAD_eCurrentRace`, the last open one |
| triathlons 1–3 | `TRI_RANKS_BestRank_n` | `TRIATHLON_eCurrentUnlock`, the last open one |
| street races | `iStreetRaceWon`, bits 0–4: South Los Santos, City Circuit, Airport, Freeway, Vespucci Canals | `iStreetRaceUnlocked`, the same bits; `eStreetRaceToUnlock` |
| sea races | `iSeaRaceWon`, bits 0–3: East Coast, North East Coast, Raton Canyon, Los Santos | all open |

`initial.c` places the races on the map from these at every start. Marking a race stores
third place, the least that counts, when there is none, and opens the next; a race that is
not open is refused. Taking it back clears the place or the bit, and leaves the races
after it open. *Confidence: documented; places, bits and entries agree in the two Enhanced
saves. Source: `offroad_races.c`, `triathlonsp.c`, `controller_races.c`, `initial.c`.*

### Collections

A single pickup, jump, flight or photograph can be marked. Each has a flag and a counter,
and most have more:

| Collection | Written together with the flag |
| --- | --- |
| letter scraps, spaceship parts | `NUM_HIDDEN_PACKAGES_0`, `_1`; the second copy of the flags in `LETTER_SCRAPS_SAVED_STRUCT` and `SPACESHIP_PARTS_SAVED_STRUCT`; `PERCENT_HIDDEN_PACKAGES` |
| epsilon tracts | `NUM_HIDDEN_PACKAGES_2`; the game hides them one after the other, so they are marked in order |
| nuclear waste, submarine pieces | `NUM_HIDDEN_PACKAGES_3`, `_4` |
| stunt jumps | `USJS_COMPLETED`, `USJS_FOUND` and its mask, `PERCENT_USJS`, `STUNT_JUMPS_iStuntJumpsCompleted`, and the list's entry with 25 |
| flights under bridges, knife flights | `SP_UNDER_THE_BRIDGE_COUNT`, `SP_KNIFE_FLIGHTS_COUNT`, and the list's entry with 25 and with 8 |
| wildlife | `NUM_HIDDEN_PACKAGES_7`; bit 1 of the word when all 20 are sent |
| monkey mosaics | `NUM_HIDDEN_PACKAGES_6`; the last one is refused, because the reward is given in the moment it is photographed |
| peyote plants | `NUM_HIDDEN_PACKAGES_5`; taking one back also clears `PEYOTE_ANIMAL_SEEN` of its kind |
| murder mystery | nothing; the last two steps need the five before them |
| for-sale signs | nothing |

Once the game has ended a collection and given its reward, nothing in it can be taken
back: the reward would stay, and could come a second time. *Confidence: documented.
Source: the scripts named above; the figure `PERCENT_USJS` is named by no script, and is 2 for one jump of 50 in both
Enhanced saves.*

### Results

The best result of a mission that is passed can be changed, 0 to 100, and
`FLOW_CUSTOM_STRUCT.iMissionGolds` moves with every 100 gained or lost, as in
`mission_stat_watcher.c`. A medal can be changed between bronze, silver and gold once the
game has given one, and a place in a race between 1 and 3 once it was finished.

- A rampage stores its medal twice: `MedalIndex` 1, 2, 3 and the `fStatCompletion` 50, 75,
  100 of `RC_RAMPAGE_n` (`rampage1.c`).
- In flight school and at the shooting range the best of the three characters counts. A
  better medal goes to the one who leads, a worse one to all who are above it. These medals
  feed the flying and shooting skill, which the game works out again within seconds, so
  such a change can also move that skill.
- A mission, lesson or round without a result is refused: passing it for the first time
  has more to it than the result.

*Confidence: documented for the scripts, verified for the counter: it equals the results
of 100 in the owner's save.* Whether a changed count of golds lets the game give the
achievement for them was not tried.

### Weapons and ammunition

What each of the three carries is in the script save block, not in the native part of the
file: `PP_INFO_STRUCT` > `WEAPONS` > `SP0_WEAPONS` (Michael), `SP1_WEAPONS` (Franklin) and
`SP2_WEAPONS` (Trevor). Each has two records with one group of five numbers a slot:

- `WEAPON_INFO`, slots 0 to 43, for the weapons the game came with. A slot belongs to one
  weapon, and most slots are never used.
- `DLC_INFO`, slots 0 to 50, for weapons that updates added, in the order of the game's own
  list of extra content. That order depends on the version, so a weapon is found there by
  its hash and never by its slot.

| Member | Content |
| --- | --- |
| `WEAPON_IN_SLOT_n` | joaat hash of the weapon's name, 0 for none |
| `AMMO_IN_SLOT_n` | rounds, of the whole kind and not of this weapon |
| `MOD_IN_SLOT_n` | attachments, one bit each, in the game's order for that weapon |
| `TINT_IN_SLOT_n` | colour, 0 for the standard one |
| `CAMO_IN_SLOT_n` | livery, -1 for none; not in every version |

**Weapons.** These 34 can be given and taken away, by slot of `WEAPON_INFO`:

| Slots | Weapons |
| --- | --- |
| 1-6 | knife, nightstick, hammer, baseball bat, crowbar, golf club |
| 7 | stun gun |
| 8-10, 38 | pistol, combat pistol, AP pistol, pistol .50 |
| 11, 12, 36 | micro SMG, SMG, assault SMG |
| 13-15 | assault rifle, carbine rifle, advanced rifle |
| 16, 17 | MG, combat MG |
| 18-20, 37 | pump, sawed-off, assault and bullpup shotgun |
| 21, 22 | sniper rifle, heavy sniper |
| 23-25 | grenade launcher, RPG, minigun |
| 26-29 | grenades, sticky bombs, tear gas, molotovs |
| 31 | jerry can |
| 33 | parachute |

- A weapon that is given gets its hash, the ammunition its kind has already, the standard
  colour, no livery and its *standard* attachments. Those are not 0: the magazine a weapon
  is sold with has a bit too, and the game takes off every part whose bit is 0.
- Without another weapon of the kind it comes with 100 rounds, 5 of what is thrown or
  launched, or a full jerry can.
- A weapon that is taken away leaves five zeros. Its attachments, colour and livery are
  gone with it; giving it back does not bring them back.
- The game empties the slot of the assault SMG by itself when the save does not have the
  offer that came with a Social Club account.
- The gun shops ask the character what he has. `SPn_WEAP_PURCH_n` only logs what was bought,
  and is left alone, like the weapon in hand and the record of the weapons a mission takes
  away for a time (`SNAP_WEAP`).

**Ammunition.** All weapons of a kind share one count, and each slot repeats it. On load the
game sets every count to 0 and raises it to the number of each slot, so the highest one
counts. The table shows that one, and a change is written to every slot of the kind, in
`DLC_INFO` those of the later weapons that the story allows:

| Kind | Most | Later weapons that share it |
| --- | --- | --- |
| pistols | 9,999 | SNS, heavy, vintage and marksman pistol |
| submachine guns | 9,999 | combat PDW, machine pistol |
| rifles | 9,999 | special carbine, bullpup rifle |
| machine guns | 9,999 | Gusenberg sweeper |
| shotguns | 9,999 | musket, heavy shotgun |
| sniper rifles | 9,999 | marksman rifle |
| minigun | 9,999 | |
| grenade launcher, RPG | 20 each | |
| grenades, sticky bombs, tear gas, molotovs | 25 each | |
| jerry can | 4,500 | |

- For bullets the most depends on the shooting skill: 250 (500 for machine guns), 1,000 above
  a skill of 50, and 9,999 at 100. The save may name more; the game then holds what the
  skill allows.
- A kind for which the character has no weapon is -1 ("None" in the editor), and ammunition for it is
  refused: the game keeps none without a weapon. For the same reason the last weapon of a
  kind takes its ammunition along.
- Weapons are changed before ammunition, so a weapon and its ammunition can go into one edit.
- Any other weapon in `DLC_INFO` stays as it is, its ammunition too. The Mk II weapons are
  among them: their special magazines take another kind of ammunition. Later weapons cannot
  be given here, because their slot depends on the version.

The game writes the record of the character who is played when it saves, and gives it back to
him on load; the other two get theirs when the game makes them, before a switch or for a
mission.

*Confidence: documented, not tried in the game. The members, slots and rules come from the
decompiled scripts (root-cause/v-decompiled-scripts: `standard_global_reg.c`,
`startup_positioning.c`, `controller_towing.c`, `selector.c`, `player_controller.c`; the list of
weapons the story allows: `animal_controller.c`), the kinds and the highest counts from the
public dump of the game's weapon data (DurtyFree/gta-v-data-dumps, `weapons.json`). In two
saves of the owner every slot in use held the hash that belongs there.*

### What cannot be changed, and why

- **Properties:** a purchase also sets a stat and property bits, starts the income, calls
  and jobs, and takes the money.
- **Health** is saved but not put back on load.
- **Weapons that updates added, attachments, colours and liveries:** the slot of such a
  weapon and the order of its attachments depend on the version of the game. What is in the
  save stays as it is.
- **The counters behind a skill**, such as the distance run: the game's own statistics
  page shows them, and the points do the same job without a false record.
- **Weather:** the numbers of the weather types are not proven.
- **Where the characters are:** see "The characters' places"; the save holds the place in
  the script's record and in the native one, with the interior and the vehicle beside it.

## Random events

The save names the 60 events by a code. Each event script passes a number, and a
variant for an event that has several, to one function that gives the entry of the
completion list. This joins 59 codes to a script, and the variant's place to the list
of events on gta.wiki. The names are therefore descriptions, not game text.
*Confidence: verified for RE2A, RE3A, RE3B, RE12B, RE14A, RE18, RE24A, RE24B, RE31A,
RE35, RE37B, RE37C, RE49A, RE51B, RE66 and RE67, where the place the owner's save keeps
for the finished event is the one in the script; otherwise documented. RE4A is the third
place of `re_bikethief.c`: the older set of udoprog does not pass its number, the one of
root-cause does. Source: the `re_*.c` files of both sets; gta.wiki, "Random Events in
Grand Theft Auto V".*

RE8A Abandoned vehicle: Grand Senora Desert; RE8B Abandoned vehicle: wind farm; RE66
Countryside gang fight; RE28 Gang intimidation; RE32A Rogue Altruists; RE35 Luring a
girl into an alley; RE25 Escape paparazzi; RE44A Prisoner lift 1; RE44B Prisoner
lift 2; RE1A Arrest: Grapeseed; RE1B Arrest: Senora Freeway; RE2A ATM robbery; RE3A
Bicycle thief 1; RE3B Bicycle thief 2; RE15A Border patrol: Grand Senora Desert;
RE15B Border patrol: Tataviam Mountains; RE15C Border patrol: Raton Canyon; RE6
Burial; RE7 Bus tour; RE11A Car theft: North Chumash; RE11B Car theft: Los Santos
International Airport; RE12A Chase thieves: Hawick; RE12B Chase thieves: Textile
City; RE13A Chase thieves: Grapeseed; RE13B Chase thieves: Route 68; RE14A
Construction accident; RE16 Countryside robbery; RE18 Crash rescue; RE20 Drug
shootout; RE21 Deal gone wrong; RE4A Sport bike thief; RE22 Domestic; RE24A Drunk
driver: La Puerta; RE24B Drunk driver: Sandy Shores; RE29 Getaway driver; RE31A
Hitchhiker: Banham Canyon; RE31B Hitchhiker: Mount Chiliad; RE31C Hitchhiker: East
Joshua Road; RE31E Hitchhiker: Great Chaparral; RE62 Snatched; RE37A Mugging:
Strawberry Avenue; RE37B Mugging: Hawick; RE37C Mugging: Pillbox Hill; RE49A
Security van: La Puerta; RE49B Security van: Little Seoul, Vespucci Boulevard; RE49D
Security van: Paleto Bay; RE49E Security van: Little Seoul, Adam's Apple Boulevard;
RE49F Security van: Vespucci Canals; RE49G Security van: Little Seoul, San Andreas
Avenue; RE49H Security van: San Chianski Mountain Range; RE49I Security van: Tongva
Hills; RE49J Security van: Cypress Flats; RE49K Security van: La Mesa; RE51A Shop
robbery: Rockford Hills; RE51B Shop robbery: Del Perro; RE52 Stag do running man;
RE9 Simeon Yetarian; RE67 Duel; RE68 Sea plane; RE69 Monkey mosaic artist.

The Altruist camp shootout is not one of the 60.

## What opens when, and what ends

[`story.toml`](../../packages/gta-v/story.toml) says after what each item of the checklist opens and what
ends it. It was read from the decompiled scripts named at the top of this page: `initial.c` (the strands of
the story), `flow_controller.c`, `code_controller.c`, `randomchar_controller.c` (the strangers) and the
script of each activity.

| What | How the game decides it |
|---|---|
| Missions | strands that wait for each other. Of Lester's targets the story needs only the first |
| Only Trevor | from Mr. Philips to Friends Reunited the others cannot be played, so what belongs to them pauses, and he has no friend to call. He may enter the city: `exile_city_denial`, which keeps people out, is started only with Caida Libre |
| Out of the city | from Caida Libre to Monkey Business Michael and Trevor are kept out of Los Santos, and with them their strangers there |
| Without Michael | from Bury the Hatchet to Fresh Meat he is a prisoner and cannot be played, so what belongs to him pauses |
| Skills | each of the three trains his own, so they pause and end with him. The exile is no gap: most ways work outside the city |
| Friends | from Repossession on |
| Properties | each has a buyer and a mission that puts it on sale |
| Collections | each script is started by one mission: spaceship parts, letter scraps, submarine pieces, waste, signs, tracts |
| Gold medals | the replay menu offers every finished mission, so they never end |

**One event ends early:** Simeon's, which is switched on after Friend Request and off with Mr. Philips. It is
one of 57 random events, of which the game asks for 14.

**The Big Decision** takes a character away in two of its three endings, with everything only they can do.
None of it is needed for the game's own 100% if that is reached with the third. The story keeps who is gone in
`FLAG_MICHAEL_KILLED` and `FLAG_TREVOR_KILLED` of `MF_CONTROL_FLAGIDS`, set when the ending is chosen. The replay
menu offers all three endings afterwards and marks them done too, so the missions themselves do not tell.
*Confidence: documented; 0 in the owner's saves. Source: `initial.c`, `standard_global_reg.c`.*

Not proven: when the peyote plants first appear. No save with an ending was at hand. The two random events that
were open here are settled: RE16 is `re_prisonvanbreak` and RE20 is `re_cultshootout`, by the function in the
`re_*.c` files that gives each script its number and the one that gives each number its entry of the completion
list. In spite of its name `re_cultshootout` is the drug shootout: its people stand at the farm north of Grapeseed
and it uses the leaf icon. The Altruist camp has a script of its own, `altruist_cult.c`.

### Who gives a mission

A `[[person]]` in `story.toml` is the one whose letter or icon stands on the map, not the one who asks in the
scene. `standard_global_init.c` lists the icon of every story mission and who of the three can start it. So
Minor Turbulence belongs to Michael, whose letter it carries, but only Franklin can start it. The heists have an
icon of their own; Lester plans them. For the strangers it is the person who stands at the mark
(`randomchar_controller.c`), with the name that gta.wiki gives. Minute Man Blues stays with Joe and Josef, whose
icon it has, although another man asks there. Hao sends the message for each street race (`comms_controller.c`),
Maude the ones for the bail bonds (`bailbond_launcher.c`), and Oscar Guzman directs the arms runs (gta.wiki,
"Oscar Guzman"). A gold medal goes with its mission. Nobody gives the Prologue, the rampages and the random events.

### Who can do what

The `[[character]]` tables in `story.toml` say who of Michael, Franklin and Trevor can start an item or do it. What
is in none of them is open to all three. *Confidence: documented where a script is named, else inferred.*

| Items | Source |
|---|---|
| Story missions and their medals | the bits in the mission table of `standard_global_init.c`, one for each character. gta.wiki agrees for the 25 or so missions whose page says who can start them. The Prologue has bits for Michael and Trevor, but the game itself starts it, as Michael. The Bureau Raid has two entries: by the front door only Michael, by the roof Franklin too |
| Strangers, rampages | the table of `randomchar_controller.c` has one owner for each |
| Hobbies | the bits of the icons in `standard_global_init.c`: tennis Michael and Trevor, yoga Michael, hunting and arms runs Trevor, Chop and the street races (`launcher_racing.c`) Franklin, the others all three |
| Bail bonds, wildlife photographs, murder mystery | `bailbond_launcher.c` Trevor, `photographywildlife.c` Franklin, `murdermystery.c` Michael |
| Random events | the test of the character in the event's own script; gta.wiki, "Random Events in GTA V", agrees |
| Properties | the owner in `main.c`. Hookies takes everyone but Trevor |
| Collections | no script of a collection tests who picks a thing up, except the two named above. The Epsilon tracts, the mosaics and the for-sale signs only start with a mission or a message of one of the three |

### Where the details of a card come from

| Detail | Source |
|---|---|
| Who can start it | the two tables above, for story missions and strangers. They fill the `[[character]]` tables, so a card's `needs` does not repeat it |
| Hours of the strangers | the same table of `randomchar_controller.c`: Mary-Ann, Tyler, Kerry and Mark 7:00 to 20:00, Barry's last mission 8:00 to 20:00, Hao 20:00 to 5:00. The hours of a story mission only make the clock jump, so they are not on the card |
| Hours of hunting and the bus tour | `launcher_hunting_ambient.c`, 5:00 to 19:00; gta.wiki, "Tour Bus", 7:00 to 19:00 |
| Hours of the hobbies | `launcher_golf.c`, `launcher_tennis.c`, `launcher_offroadracing.c` (only the third race), `launcher_racing.c`; Solomon's office in `murdermystery.c` |
| Fees and vehicles of the races | `launcher_racing.c`, `launcher_offroadracing.c` |
| Incomes of the properties | `main.c` and its texts; free rides, car work and golf: gta.wiki, "Properties in GTA V" |
| Cheaper weapons for medals | `gunclub_shop.c`: 10, 15 and 25 %; per character: gta.wiki, "Shooting Range" |
| Epsilon | `epscars.c`, `epsrobes.c`, `epsdesert.c`; gifts and the two ends of the last mission: gta.wiki |
| Money for each barrel, the burial, the case | `main.c`, `re_burials.c`, `re_dealgonewrong.c` |
| Whole collections, outfits, vehicles won | texts of the scripts, and the page of each on gta.wiki |
| Plans and crews of the heists | gta.wiki, "Heist Crew Members in GTA V" and the page of each heist |
| Shares and Lester's targets | gta.wiki, "Lester's Assassinations"; that the BAWSAQ needs an account: a text of `main.c` |
| Where to look (`place`) | words, not positions, from the page of each activity on gta.wiki: "Random Events in GTA V", "Sea Races", "Offroad Races", "Shift Work", "Triathlon", "Bail Bond", "Arms Trafficking", "Rampages in GTA V", "Hunting" and the pages of the places. The save keeps where a finished event took place, which agrees for 16 of them |
| Film studio | `restrictedareas.c`: open to Michael and Trevor after Mr. Richards, to Franklin after The Ballad of Rocco |

gta.wiki and the older GTA Wiki on Fandom agree on each point taken from them, but one began as a copy of the
other, so that is weaker than a script. *Confidence: documented where a script is named, else inferred.*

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

**Texture dictionary**, the same in both games, little-endian. A pointer is 64 bits;
its top four bits name the segment, 5 for system and 6 for graphics, and the rest is
the offset. The inflated resource is the system segment (0x2000 bytes for a tile)
followed by the graphics segment. *Confidence: verified on all twelve tiles of both
games.* *Source: CodeWalker `Texture.cs`; owner installs.*

| Offset | Dictionary |
| --- | --- |
| 0x08 | pointer to the page counts |
| 0x30, 0x38 | pointer to the list of texture pointers, u16 count |

| Offset | Texture record, GTA V Enhanced |
| --- | --- |
| 0x08, 0x0c | u32 pixel blocks, u32 bytes a block |
| 0x18, 0x1a | u16 width, u16 height |
| 0x1f | DXGI format: 0x47 BC1, 0x4d BC3 |
| 0x22 | mip levels |
| 0x28, 0x38 | pointer to the name, pointer to the pixels |

| Offset | Texture record, GTA V Legacy |
| --- | --- |
| 0x28 | pointer to the name |
| 0x50, 0x52 | u16 width, u16 height |
| 0x56 | u16 bytes in a line of pixels |
| 0x58 | format in four letters: `DXT1` is BC1, `DXT5` is BC3 |
| 0x5d | mip levels |
| 0x70 | pointer to the pixels |

A Legacy record has 0 at 0x1f, where an Enhanced one has its format; the reader
tells the two apart by that. The `x64b.rpf` of the Legacy install holds the same
twelve tiles, in the same sizes and formats, from 0xde3000 on.

### The marks of the map

- **One sheet has them.** `x64b.rpf` has, at 0x14d1400 of the Enhanced install, a
  dictionary of 8 textures. Its `blips_texturesheet_ng` is 1024x1024 in BC3 with 3
  levels, and its pixels are the first of the graphics segment, which follows one system
  page of 0x2000 bytes. The byte at 0x08 of the page counts is the number of system
  pages, 1 here. *Confidence: verified.* *Source: owner install, 2026-12-27.*
- **The cells have no names.** The sheet is 16 by 16 cells of 64x64 pixels, white shapes
  with a black edge. What names them is in `minimap.gfx`, which is encrypted. The cells
  are in the order of the game's numbers for its marks, without the numbers that have
  no cell: row 0, column 2 is 36 (`radar_cable_car`), column 3 is 38
  (`radar_raceflag`), and row 1, column 8 is 78 (`radar_michael_family`). *Confidence:
  inferred for the order, from about 120 cells whose picture fits the published name of
  the number, such as letters, a hospital and the vehicles.* *Source: the list of marks
  in the FiveM documentation.*
- **The codec names a mark by its cell**, as in `blips_texturesheet_ng/1_8`, and paints it
  when a colour follows, as in `blips_texturesheet_ng/1_8#6cb7d6`: white becomes the
  colour and black stays.
- **Which mark and which colour** the scripts say: `standard_global_init.c` gives every
  mission, activity and property its mark, `randomchar_controller.c` the strangers and
  `blip_controller.c` the colour. A mission or a stranger has the colour of the one who is
  played, or, when he cannot begin it, of the one it waits for: 42 for Michael
  (`#6cb7d6`), 43 for Franklin (`#afedae`), 44 for Trevor (`#ffa75f`). Everything else is
  white. *Confidence: documented.* *Source: public decompiled scripts; colours from the
  FiveM documentation.*
- `update/update.rpf` has a newer dictionary with this sheet and two more for GTA Online,
  at 0xa0cabe00, too far in to look for. The marks of the story are the same in both, but
  for the hangar, the helipad and the marina. *Confidence: verified by comparing the
  pixels.* Whether the archive of the Legacy install has the sheet was not checked.

### The map picture

`read_map_image` in `sa-mod-manager-gta-v-codec` reads 30 MB of the archive, draws
the `minimap_sea` tiles over the enlarged `minimap` tiles and returns an opaque
2048x3072 picture. Run inside the sandbox by the real program, it gives the map of
both installs.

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

### The map as shapes

Close by, the game does not draw its radar from the tiles above but from meshes. They
are in `x64e.rpf`, among the first files of the archive (0x166600 to 0x2fee00 in the
Legacy install, 0x166e00 to 0x300a00 in the Enhanced one): 65 resources whose dictionaries
hold 405 drawables with the names `minimap_<row>_<column>.#dd`, 161,600 corners and
145,308 triangles. Both installs hold the same ones. *Confidence: verified.* *Source:
both owner installs, read as below; the outline agrees with that of a public drawing of
the radar to the last digit.*

A resource starts as a texture does, and has only a system segment. A list is a pointer
with a u16 count 8 bytes after it, and leads to that many pointers.

| Where | Offset | Field |
| --- | --- | --- |
| dictionary | 0x20, 0x28 | the hashes of the names, and their count |
| | 0x30 | list of the drawables |
| drawable | 0x50 | pointer to the list of the models |
| | 0xa8 | pointer to the name |
| model | 0x08 | list of the geometries |
| geometry | 0x38 | pointer to the index buffer |
| | 0x58 | u32 count of the indices |
| | 0x60, 0x70 | u16 count of the corners, u16 bytes of one: 16 |
| | 0x78 | pointer to the corners |
| index buffer | 0x10 (Legacy), 0x18 (Enhanced) | pointer to the indices, u16 each, three for a triangle |

A corner is x, y and height as f32 and four bytes of red, green, blue and alpha. **x and y
are the coordinates of the world**, so no bounds are needed. The height says what lies over
what: -12 the sea, 0 the land, 6 buildings and yards, 12 the roads; the file does not keep
that order. Where a road goes into a tunnel its corners have different colours, and it goes
over from the one to the other. The sea of the meshes ends some way off the coast; beyond it
is only what the tiles show.

`read_map_drawing` in `sa-mod-manager-gta-v-codec` reads the first few megabytes of the archive
and returns the triangles from the lowest to the highest. `sa-mod-manager-map-drawing` paints
any part of them at any size.

### Roads

`gta-v.roads` reads the path files (`nodes0.ynd` to `nodes1023.ynd`) that the game's traffic
drives by. The map is cut into 32 by 32 squares with a file for each that has a road or a way
on the water. They are resources too, so they are found without the index of the archive: 259
in `x64e.rpf`, one after the other from 0x301200 to 0x51c200 in the Legacy install and from
0x303200 to 0x51e200 in the Enhanced one, with the same 77,651 nodes and 162,266 links.
*Confidence: verified.* *Source: both owner installs, read as below.*

| Where | Offset | Field |
| --- | --- | --- |
| file | 0x10 | pointer to the nodes, 40 bytes each |
| | 0x18, 0x1c, 0x20 | u32 counts of all nodes, of those for vehicles (they come first) and of those for people |
| | 0x28, 0x30 | pointer to the links, 8 bytes each, and their u32 count |
| node | 0x10, 0x12 | u16 square, u16 number in the square |
| | 0x14 | u32 hash of the name of the street, not read |
| | 0x1a | u16 first link |
| | 0x1c, 0x1e | i16 x and y in quarters of a metre |
| | 0x20, 0x21, 0x24 | flags |
| | 0x25 | the number of links in bits 3 to 7 |
| link | 0x00, 0x02 | u16 square and number of the node it leads to |
| | 0x06 | bit 1, a change of lane; bits 5 to 7 the lanes that lead there, bits 2 to 4 those back |

A node with 0x20 at 0x24 is for boats, and one with 10, 14 or 18 in bits 3 to 7 of 0x21 is
where people cross a street; both are left out. A link between two nodes with 0x40 at 0x24 is
a highway. One with a node that has 8 at 0x20 (off the road) or 0x10 at 0x24 (without traffic:
yards, driveways, the airfield) is a lane, and any other a street. The links by which a car
changes to the lanes beside its own are left out: they zigzag between two carriageways, and
the roads hang together without them. That leaves 7,116 roads from crossing to crossing.

*Source of the layout: CodeWalker. Verified on the owner's files:* the numbers of links add up
to the count in every file; every link is listed at both of its nodes with the same lanes; of
4,272 pieces of highway with an opposite carriageway beside them, 4,254 have it on the left,
as right-hand traffic wants; and drawn over the map the roads lie on its roads.

`update/update.rpf` has a newer set. 128 of 76,541 places are not in it and 2,265 are new. It
lies 2.6 GB from the start of that archive, too far to look for without its index, so the map
uses the older one. The files say nothing about speed; `[routes] speeds` is assumed.

### The characters' places

`PP_INFO_STRUCT.LAST_KNOWN_XCOORD.SPn_LAST_KNOWN_XCOORD`, with the same for `YCOORD` and
`ZCOORD`, is the place the scripts last noted for Michael (0), Franklin (1) and Trevor (2).
0, 0, 0 means none. `PP_INFO_STRUCT.PP_CURRENT_PED` is the one who is played. *Confidence:
verified for Franklin, who is played in all three saves: his place is within half a unit of
`CPlayerPedSaveStructure.Position`, the native record of the player. Trevor's is recorded
in two of them, inside the map's bounds; Michael's in none, so for these two the meaning
rests on the script that writes all three the same way. Source: `standard_global_reg.c`,
`animal_controller.c`; owner saves.* The map shows every place that is recorded.

**Why one can be missing.** A place is noted when the player switches away from somebody, and for the one who is
played when the game saves. `flow_controller.c` clears the places of all three after every story mission and then
gives a new one only to those for whom that mission has a scene of its own afterwards. So 0, 0, 0 with the time -15
(`LAST_TIME_ACTIVE`) and the scene 318 (`g_ePlayerLastScene`) means: not played since the last story mission. He
is not away; `SPn_AVAILABLE` says whether he can be played. *Confidence: verified for one mission: the last one of
the owner's saves is Eye in the Sky, which has such a scene only for Trevor, and there the places of Michael and
Trevor are as the rule says.*

**What the game does then** (`player_controller_b.c`): it uses the scene of the last mission, else the noted place if
that is less than three hours of the game's time old, else it draws one of many scenes by the hour and by where his
family is in the story. So there is no place to show, only a likely one. *Confidence: documented.*

**His home, out of the save itself.** Each scene has a weight, and for Michael his house comes up most: about 76 %
of the weight from midnight to 9:00 and 38 % later, once his family is back. For Franklin it is about 70 % from 3:00
to 9:00 and 38 % or less later. Trevor's scenes were not counted. So a home is a likely place, not the place.

`RESPAWN_LOCATION_DATA.SAVEHOUSE.SAVEHOUSEn` has two bits for every house one can save in: bit 0, it is open, and
bit 1, the map shows its icon. The story sets both for the house somebody moves into (`initial.c`, the calls that
end in `func_870` of `flow_controller.c`), so the codec takes a house with both bits as the home. A new game starts
with bit 1 alone, which is a house not opened yet.

| `n` | House | Open with both bits | Front door |
| --- | --- | --- | --- |
| 0 | Michael's | from Complications, but not while he is out of the city | `doorhash_m_mansion_f_l` |
| 1 | Trevor's trailer, for Michael | while he is out of the city | `doorhash_t_trailer_cs` |
| 2 | Trevor's trailer | from Mr. Philips; without the icon from Friends Reunited to Caida Libre | `doorhash_t_trailer_cs` |
| 3 | the flat in Vespucci | from Friends Reunited to Caida Libre | `doorhash_t_apartment_vb` |
| 4 | the strip club | from Hang Ten | `doorhash_stripclub_f` |
| 5, 6 | Franklin's first and second house | one after the other | `doorhash_f_house_sc_f`, `doorhash_f_house_vh_f` |

After Hang Ten the trailer and the strip club both have both bits; the codec then takes the club, which came later
(*inferred*: the scripts ask only for the nearest open house, never for the one home). The numbers and owners are in
the calls of `REGISTER_SAVE_HOUSE` in `standard_global_reg.c`.

The save has no place for a house, but its native block `CSaveDoors__DoorState` holds each of the 322 doors with its
place (`postion`, spelled so) under `doorEnumHash`, the JOOAT of the door's name in small letters. So the home is
read from the player's own file, and nothing has to be written down here. `progress/homes.rs` in the codec has the
table above, because a layout cannot look a record up by a hash. *Confidence: verified in both owner saves for the
houses 0, 3 and 6, and all six doors are in both; each stands within 4 units of where the scripts have its house, and
the front of the club 35 from the office. The states of the other houses are documented, not seen.*

### Uncovered map

The game covers what the player has not been to on its own map. The save keeps how
much of it is gone in the array `fogOfWar` of the block that holds the game's simple
variables (structure `0x660fb7c3`, member at 136): 128 rows of 128 bytes, 0 for a
covered square and 255 for an open one, with steps in between at the edge.

The rows go from north to south and each from west to east, over x -3447 to 4200 and
y -3646 to 7722. *Confidence: verified.* *Source: the four numbers -3447, -7722, 7647
and 11368 (west, north with its sign turned, width and height) stand one after the
other in the game's program; with them all 210 places that the save SGTA50000 has as
done lie on open squares.* That these four belong to the covered map is *inferred*
from this fit; other bounds near them would fit those places as well.

A square counts as seen from 128 on, which is a choice of the package.

"San Andreas Sightseer" (`ACH50`) is given by the script `achievement_controller` once
`GET_MINIMAP_FOW_DISCOVERY_RATIO` is 0.975 or more
([decompiled scripts](https://github.com/calamity-inc/GTA-V-Decompiled-Scripts),
[completion and autosave](https://github.com/Goodvibes74/gta5-under-the-hood/blob/HEAD/docs/core/completion-and-autosave.md)).
The checklist measures the same from the array: the sum of all squares, where 255 is a whole one,
against 97.5 % of the 16384, which is 15975. *Confidence: verified for the 0.975; inferred that the ratio is
taken over the whole array: guides say that the sea counts, and how the program works the
ratio out has not been seen.*

### Names of the districts

The game has 97 zones in `popzone.ipl` and their names in `global.gxt2`. Both are in
encrypted archives, so the installed game cannot supply them: reading them needs the 101
index keys (about 27 KB) and 272 tables (about 280 KB), and the check above found none of
these in the executable. The way community tools get them is a memory dump of the running
game or a file with the keys, and neither belongs in this package. Published dumps of the
zones exist, and the boxes can go into a `map.toml` of the user's own as `[[area]]` tables. Which zones make up the city and the two counties is
in no file either; the package lists them by name, with its source (`packages/gta-v/world-map.toml`).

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
- The published scripts do hold them, so a map file of the user's own can have them:

| Places of | Script |
| --- | --- |
| weapons, health packs, body armour and parachutes that come back | `pickup_controller.c`: 129 weapons, 76 health packs, 46 armours and 2 parachutes; each is created with `SET_PICKUP_REGENERATION_TIME(…, 600000)`, ten minutes |
| 44 shops with their names | `shop_controller.c`: one function gives the place of a shop by its number, another the key of its name; from 44 on they are of GTA Online |
| bars, cinemas, tennis courts, golf, darts, the strip and comedy club, Tequi-la-la, shooting ranges, the cable car, fairground rides, yoga, car washes | `standard_global_init.c`: the marks of the map, each with the number of its picture (93 bar, 135 cinema, 122 tennis, 109 golf, 103 darts, 121 strip club, 102 comedy club, 136 music venue, 119 shooting range, 36 cable car, 266 fairground, 197 yoga, 100 car wash). A second mark for darts, in Tequi-la-la, is left out: whether it can be played there was not checked |
| 5 hospitals, 7 police stations | `standard_global_init.c`: where the player goes on after dying and after an arrest |
| 14 places with telescopes, 4 with arcade machines, 50 with drinks machines, 62 with cash machines, 79 buildings to enter, parked aircraft, boats and special vehicles | the map files (`.ymap`) in `x64a.rpf` to `x64w.rpf`, see below |
| the same and money in the 12 wrecks under water | `underwaterpickups.c`: created again when the player returns to the wreck; the money and the heavy weapons once a game day |
| health packs in the homes | `savegame_bed.c` |
| start of each mission | `standard_global_init.c`: the mission table names a blip, and the blip table gives its place; some blips have one place for each character |
| which entry of the completion list is which mission | `standard_global_reg.c` |
| strangers and freaks | `randomchar_controller.c`; three missions have no place there |
| random events | the `re_*.c` file of the event |
| hobbies and jobs, properties | the blip table of `standard_global_init.c`, and the script of the activity |
| flights under bridges, for-sale signs, murder mystery, peyote plants | `flyunderbridges.c`, `forsalesigns.c`, `murdermystery.c`, `animal_controller.c` |

**Map files without a key.** The index of an archive is encrypted, but its resources are not: each starts at a multiple of
512 bytes with 16 bytes of no use and a plain deflate stream, as the tiles of the radar do. The first bytes of an unpacked
map file are always the same, and `0x50524430` stands at `0x10`, so they can be picked out by trying every block. At
`0x30` is the pointer to the list of data blocks, at `0x4C` its length; a row has the hash of what is in the block, its
bytes and its pointer. 3461354627 are things (128 bytes: model at 8, place at 32), 164374718 rooms (160 bytes, the same two
places), 1860713439 parking places (80 bytes: place at 16, model at 44, 0 for any car). Pointers count from the start
without their highest digit. All hashes are Jenkins' one-at-a-time of the small letters. *Observed on the owner's install of
the older edition: 6,021 files with 748,958 things and 241 rooms. The rooms with names in the published scripts stand where
those places are.* A thing within 150 metres of the middle of the map and close to the height 0 is part of a room and counts
from the middle of that, so it is left out. All archives together have 37 GB, so no codec reads this while the map opens.


### Package data for the map

`packages/gta-v/world-map.toml` names the codec `gta-v.map-tiles`, the codec
`gta-v.map-shapes` for the shapes over it, and these bounds.
It has no layer with positions, and its `no_markers` line tells the user why. Its layers
with `no_positions` list the categories that are places but have no position the package
can commit: wildlife photographs (the animals roam), shops held up, garages, hangars,
helipads and marina slips, the bail jobs, and the hidden packages (money briefcases: 11
under water and 4 at the Altruist Camp, whose places are in `underwaterpickups.c` and
`altruist_cult.c`). The map shows those categories with their items as having no place,
and says why; a map file of the user's own gives them places and takes the place of the
layer of the same category, as it does for every collectible and item. Categories that
are no places at all (skills, Director Mode, feats and the objectives of gold medals)
have no layer and are listed on the checklist alone. Its three `[[player]]` tables show
the characters. Its `[icons]` name a mark for the items, which show on a map file of the
user's own and in the lists.

The hidden packages are not in the save, so they are listed with `state = { by_hand = true }`:
every item is unknown in every save and the user marks each one by hand. The values are
from the scripts: 11 cases of $7,500 to $25,000 in the first eleven wrecks of
`underwaterpickups.c` ($143,500 together; its twelfth wreck holds a $3,000 case that is
not one of the hidden packages), and 4 cases of $25,000 each at the Altruist Camp, created
by `altruist_cult.c` during the Altruist Cult Shootout (all 15 are $238,500 together).

## Open questions

- A save with a gold rampage, a peyote plant, a step of the murder mystery or a
  destroyed for-sale sign would turn those facts from documented to verified.
- The in-game names of the 60 random events; the published text list has none.
- Whether the game loads an edited save. Every check above was made without starting it.
- Whether the game sets its clock from `GameClockHour` and `GameClockMinute`, and whether a
  changed count of golds makes it give the achievement.

### World files on the Enhanced edition, observed 2026-12-30

The Enhanced install holds map files of two layouts. The archives of the city's outer districts and hills
(`x64j` and its neighbours) hold the layout noted above for the older edition; `x64a` and some others hold a
compact one with other block type numbers.

**The layout of the older edition, met in Enhanced's `x64j.rpf`.** The list of data blocks is at the pointer at
0x30 (system segment 5) and its count is the u16 at 0x4C; a row is 16 bytes: type hash (u32), bytes (u32) and
pointer (u64, segment 5). The blocks that are read are the ones noted above: things (type 0xce501483, 3461354627;
128 bytes, the hash of the model's name at 8, place at 32), rooms (0x09cc28be, 160 bytes, the same two places) and
parking places (0x6ee83bdf, 80 bytes, place at 16, model at 44, 0 for any car). *Verified on `x64j.rpf`: 586 map
files, 11,266 placed model hashes between them; the drawable dictionaries (type 0x4068e798) and drawables (type
0x4068c7f0) of the same archive name their models, and the lower-case one-at-a-time hash of 3,985 of those names
is a placed hash: `HW1_27_Ground_LOD` is 0x07dcbb9c, `hw1_01_ground` is 0xfa6080d3. No suffix such as `.#dd`
belongs to the hash; the name inside the resource has its ending cut off.* `read_placements` in
`sa-mod-manager-gta-v-codec` reads these three kinds: on x64j.rpf it gave 10,941 placements in 0.3 s.

**The compact layout, met in Enhanced's `x64a.rpf`.** Unpacked, its map files (349 in x64a, each 48 to 96 KB) have
the same header, but other block types: 0x33ef3515, 0xfb2879a8, 0xf48f9112 (twice), 0x58fcea50, 0xfda46598,
0x2cb8cab0, 0x4a, 0x13, 0xc71ec7f7, 0xc4b2f638, and their blocks are smaller:

| Type | Bytes | Content |
| --- | --- | --- |
| 0xc71ec7f7 | 32-byte records, 473 in the first file | x, y, height at 0, 4, 8; a u32 at 0x14; 0x101 at 0x18 |
| 0x2cb8cab0 | 80-byte records | x, y, height at 48, 52, 56; a heading and 5.0 at 64 |
| 0xf48f9112 | 64-byte records (62,848 and 896 bytes) | x, y, height at 48, 52, 56; a heading at 60 |
| 0xfb2879a8 | 80-byte records | x, y, height, x at 0..12; a heading at 16; small counts |
| 0xfda46598, 0x13 | pairs of indices | not read |
| 0x4a | u32 hashes | a list of hashes (111 u32 in the first file) |

- In x64a the u32 at 0x14 of the 0xc71ec7f7 records takes 120 different values over 45,225 records, and every one
  of a file's values is in its 0x4a list. None of them is the hash of any drawable name seen so far, so which
  number names the model there is not yet known; these records are not read by `read_placements`.
- `x64a` holds almost no drawables; the models whose names hash to its placed numbers are found by scanning the
  archives of the districts or by naming them from the same map files' own blocks.

### What the archives of the Enhanced edition hold

Unpacking the first decompressible stream of every 512-byte block (any deflate block kind, not only a dynamic one with a complete first code) names the resources by the first number of what it unpacks to:

| First u32 | What it holds | Seen in |
| --- | --- | --- |
| 0x4069b018 | map file (`.ymap`), magic 0x50524430 at 0x10 | x64a, x64c, x64e, x64f, x64g, x64h, x64i, x64j |
| 0x4068c308 | texture dictionary (`.ytd`): texture names inside, e.g. `im_wall_overlay03`, `boats_tilesheet02` | x64b, x64f, x64i, x64l, x64v, x64w, x64j |
| 0x4068c7f0 | drawable (`.ydr`): carries its own name, as `cs_remote_01.#dr`, `p_amanda_note_01_s.#dr` | x64f, x64g, x64h, x64i, x64j, x64m |
| 0x4068e798 | drawable dictionary (`.ydd`): names of its drawables inside, as `hw1_hillside_emm_a_LOD` and `cs1_01_emis_slod_dummy_children.#dd` | x64j, x64q, x64r, x64t, x64u |
| 0x4068e340 | animation clips (`.clip`), names as `p_cargo_chute_s_deploy.clip` | x64c |
| 0x4068e108 | small resources of 8 KB with no names (x64d holds thousands) | x64d |
| 0x406b1940, 0x406d2a40 | not yet named (the last is the road network) | x64k, x64l, x64n, x64o, x64p |

- A whole archive scanned (x64j.rpf, 1.6 GB, 6.4 s in a release build): 586 map files, 733 texture dictionaries,
  5,230 drawables and 691 drawable dictionaries, with 420,000 printable runs of four or more letters among them.
- The deflate header of a resource may be any kind: the radar tiles and most map files start with a dynamic block
  whose first code is complete, but many drawables start with a fixed one. A reader of the world's resources
  must try the plain deflate stream itself, not only the radar's test.

**Drawable dictionaries and textures of the Enhanced edition, looked into 2026-12-30** (not read by a codec yet):
- A drawable dictionary (`0x4068e798`, e.g. x64j 0x1c200, 8 KB unpacked) has pointers at 0x20 and 0x30 (segment 5)
  with counts 8 bytes after them (0x28, 0x38: u16 pairs like 0x00010001); an array of pointers at 0x40; the names
  of its drawables as plain strings, often written together (`hw1_hillside_emm_LODhw1_hillside_emm_a_LOD`), and
  repeated small blocks of type 0x406b77d8 inside (likely shader or texture groups). The drawable objects
  themselves are not laid out yet.
- A texture dictionary (`0x4068c308`, e.g. x64j 0x78c600, 860 KB unpacked) parses with the same layout as the radar
  tiles' dictionaries: pointer at 0x30 and count at 0x38 (20 texture records there), and `resource.rs`'s Enhanced
  record offsets hold: name pointer at 0x28, width and height at 0x18/0x1a, format at 0x1f (0x47 BC1, 0x4d BC3, with
  mip count 3 to 9), block count/bytes at 0x08/0x0c and the data pointer at 0x38 into the graphics segment
  (`0x60000000` onwards). Names are the models' own, e.g. `hw1_01_superlod`, `slod_prop_palm_med_01a`,
  `prop_lod`, sometimes two written together (`prop_telegraph_01prop_lodpole`). The system segment is one 0x2000 page
  (byte 1 at the pages pointer + 8), the graphics segment is the rest; the radar reader only needs to be widened
  from one texture to a list. The count of blocks covers the smaller mip levels too (a 512x512 BC1
  texture says 21,845 blocks of 8 bytes, of which the largest level is 16,384), and the data pointer
  is the start of the largest level. *Verified:* `read_texture_dictionary` decoded all 20 textures of
  that dictionary, e.g. `hw1_01_superlod` 512x512 RGBA.


**A drawable of the Enhanced edition (`0x4068c7f0`), looked into 2026-12-30** (x64j 0x15cc600, `hw1_01_props_combo06_dslod`, 8 KB unpacked; not read by a codec yet):
- Its header follows the offsets the radar meshes use (`vector_tiles.rs`): the name pointer at 0xa8 leads to
  `hw1_01_props_combo06_dslod.#dr`; the pointer at 0x50 leads to the list at 0xa50 whose first entry points to the
  model at 0x970 (type 0x406bb948); the model's pointer at 0x978 leads to 0xa80 whose first entry points to a
  geometry at 0x6a0 (type 0x406bb7e8); the geometry's pointers at 0x38 and 0x78 lead to the index buffer at 0x930
  (type 0x406b90b8, data pointer 0xa9c) and to the corner data at 0x7b0; u32 at 0x58 is 3 indices, u16 at 0x60 and
  0x70 are 3 and 0x24 (36).
- The corner data of that geometry (about 0x70 bytes for its 3 corners) is not the plain 16-byte place-and-colour
  of the radar meshes: it looks packed, with 0x3f800000 / 0xbf800000 values and repeated 0xffff1dff markers.
  The vertex layout and the texture-group references have to be found out before geometries can be built.


**A corner and a triangle of the Enhanced edition** (x64j drawables `hw1_01_decalsa`, `hw1_01_emissive_a`,
`hw1_01_emissive_hw1b_01`, observed 2026-12-30):
- The u16 at geometry + 0x70 is the vertex stride. The vertex buffer at +0x18 points through +0x38
  to the Enhanced vertex declaration. It contains 52 u32 offsets, 52 stride bytes and 52 format bytes.
  Slots 0 and 4 describe position and normal (format 6, three floats). Slot 28 describes the first UV
  (format 16, two floats). Read each offset from the declaration and check the field fits the stride.
  Street and terrain meshes also use strides of 24, 40, 52, 56, 64, 68 and 72 bytes.
- In the three examples above the geometry's pointer at 0x78 leads to corners of 36 bytes, one after the
  other: x, y and height as f32 at 0, 4 and 8 (local metres, quantised, e.g. -39.284, -10.590, -16.212); the
  normal as f32 at 12, 16 and 20 (e.g. 0.117, -0.992, 0.0); 4 bytes at 24 that are not a float (0xffff1dff in many,
  a packed colour or auxiliary value); and the texture coordinates as f32 at 28 and 32 (`u`, `v`; a quad had
  (0.336, 0.320), (0.673, 0.320), (0.673, 0.011), (0.336, 0.011)).
- The index buffer at geometry + 0x38 (type 0x406b90b8) points through +0x18 (or +0x10) at u16 indices, three for
  a triangle with the front as the counter-clockwise order: 0, 1, 2, 2, 3, 0, 4, 5, 6. The u32 at geometry + 0x58
  is how many indices there are (1,218 for `hw1_01_decalsa`), the u16 at + 0x60 how many corners (556).
- The shader group at drawable +0x10 can have its own texture dictionary at group +8. A standalone
  drawable may store the diffuse sheet there while the external dictionary holds just the normal and
  specular sheets. For example, `dt1_13_build2` carries its own `dt1_13_rsn_mc_groundz_tint`.
  The render bucket byte at material +0x39 distinguishes opaque surfaces (0) from transparent,
  decal and cutout materials (1 to 3). This allows road markings and foliage to use texture alpha.
- The placement record's u32 at +0x54 gives the level of detail. Values 0 and 5 are the detailed
  objects. Values 1 through 4 and 6 are their distant replacements. Use the latter for an overview
  and to fill gaps in the close view.


**Shader and texture references of an Enhanced drawable** (x64j 0x1f53e00, `hw1_01_emissive_a.#dr`, 8 KB unpacked,
observed 2026-12-30; not yet read by a codec):
- The drawable has no texture dictionary name string. It holds a shader group at 0x1210 (type 0x406b7940), a shader
  at 0x1260 (type 0x406bb978) whose name pointer at 0x1238 leads to `RSN_DC_Emissive_Windows_0002`, and a list at
  0x11c0 of sampler entries. The first starts with 0xf1fe2b71, which is the one-at-a-time hash of the lower-case
  `DiffuseSampler`; beside it stand other u32 values (0x79045347, 0x24c5ab07, 0xd79bfc1e, 0xba54c190, 0x5eebed48,
  0x4620a35d, 0xe9437406, 0x0c772bc9) and small words with high bits and an index (0xc00003, 0xc01003, 0x400007,
  0x400407, 0x400807, 0x1001007). Which of them are texture names and which are texture dictionaries is not yet
  known.
- The one texture of x64j whose name contains `hw1_01_emissive` is `hw1_01_emissive_shell` (128x128, in two
  dictionaries); the lower-case one-at-a-time hashes of `hw1_01_emissive_a`, `hw1_01_emissive` and
  `hw1_01_emissive_shell` do not appear in the drawable as plain u32, so the link is through something else
  (a 64-bit hash, a dictionary number or the shader's parameters).


**The table beside a drawable's shader** (x64j 0x1f53e00, `hw1_01_emissive_a.#dr`, observed 2026-12-30): at
0x1190 stands a table that begins with 0x04000202 and 0x0c00000c and holds eight-byte entries
`(hash, packed)`: (0xf1fe2b71, 0x6), (0x79045347, 0xa), (0x24c5ab07, 0xe), (0xd79bfc1e, 0x00c00003),
(0xba54c190, 0x00c01003), (0x5eebed48, 0x00400007), (0x4620a35d, 0x00400407), (0xe9437406, 0x00400807),
(0x0c772bc9, 0x01001007). Only 0xf1fe2b71 is known: the lower-case hash of `DiffuseSampler`. None of
position, normal, tangent, texcoord0, blendweight, emissive, diffuse or specular hash to the others. At 0x12a0,
beside the shader struct, stands 0x8f245469 (the hash of `emissive`) and the four bytes `atem`; whether that is a
texture dictionary name hash, and whether the table is a vertex declaration (the packed words look like type,
count and offset fields: low bits 3 or 7 and offsets 0xc00000 / 0x400000 / 0x1000000) or a list of shader
parameters, is not settled yet.

**Texture names inside Enhanced drawables** (x64j `hw1_01_decalsa`, block 0x1e18400, 114,688 bytes unpacked, observed
2026-12-30):
- The drawable holds its texture names as plain strings, loose in the resource and pointed at by small
  `0x406b7940` objects (`BJ_Weeds01`, `hw1_1_decal2_combi`, `HW1_01_DecalsA_pal`, `hw1_01_decalsa_pal`,
  `hw1_1_RN_JA_alfasign_combi`, `_ML_KToverlay01`, `OS_RNBJ_BVwalloverlay_0002`); `hw1_1_decal2_combi`,
  `_ml_ktoverlay01` and `os_rnbj_bvwalloverlay_0002` are textures of x64j's dictionaries. The drawable's own
  name string sits in the same run (`hw1_01_decalsa.#dr`). The `0x406b7940` objects are referenced from
  shader structs (0x406bb978 region, e.g. 0x16fe0, 0x173b8, 0x177e0, 0xfee0, 0x17c10), not from the geometries.
- A geometry (0x406bb7e8) has pointers at +0x18 to its vertex buffer, +0x38 to its index buffer, and the
  counts as before; it holds no texture name itself.
- The shader-group list at 0x198a0 holds five entries: two `0x406bb7d8` blocks and three `(hash, "meta")` structs
  (`0x14e49f72` twice, `0xf08729d4` — the hash of `decal`), each pointing to a `(hash, packed)` table like the one
  above. Those tables share their hash sets between shaders (0xc8e8c282, 0x8e84df1f, 0x184d4d47, 0xf1fe2b71,
  0x79045347, 0x24c5ab07 ...), so they are vertex or parameter names and not texture names: `0x8f245469`
  (`emissive`) beside `atem` (the four characters of `meta` reversed) names a material, not a texture.
- Which texture a geometry's shader draws with is still to be worked out; the texture names of a drawable are
  readable now and can guide the choice.

**How a geometry finds its textures** (x64j `hw1_01_decalsa`, block 0x1e18400, observed 2026-12-30):
- The shader group (`0x406bb978`, one per drawable) points at +0x10 to a list of material pointers; the low u16 of the
  word at +0x18 is how many. A material (`0x406bb978`'s effect, checked against CodeWalker's `ShaderFX` in
  `Drawable.cs`) begins with a name hash and the preset `meta` (`0x6d657461`); at +0x08 stands the parameter block, at
  +0x10 the texture references, at +0x18 the unknown parameters and at +0x20 the parameter table. The parameter table
  is eight bytes `[buffers, textures, unknowns, samplers, params, 0, 0, 12]` then `params` pairs of name hash and
  data: the low two bits are the kind (0 texture, 2 sampler, 3 constant buffer) and for a texture the index is
  `(data >> 2) & 0xff` into the texture references, an array of pointers to `0x406b7940` objects whose name is at
  +0x28. A geometry's material number is not its place in the list: `DrawableModel` holds a pointer at +0x20 to a u16
  per geometry (`ShaderMapping`), which is the material it draws with.
- The parameter names tell the sheets apart: `diffusetex` (`0xc8e8c282`), `diffusetexture` (`0x2d14f172`),
  `diffusetexture_layer0` (`0xce7b968e`), `ColorTexture` (`0x37aee870`) and `gDiffuse` (`0x48c10f15`) name the
  diffuse sheet, `tintpalettetex` (`0x2c8d7182`) a palette, and the rest samplers and constants. In
  `hw1_01_decalsa` the five materials' diffuse sheets are `_ML_KToverlay01`, `BJ_Weeds01BJ_Weeds01_a`,
  `hw1_1_decal2_combi`, `OS_RNBJ_BVwalloverlay_0002` and `hw1_1_RN_JA_alfasign_combihw1_1_RN_JA_alfasign_combi_a`.
- For `hw1_01_decalsa` the five entries give `HW1_01_DecalsA_pal` and `_ML_KToverlay01`, `BJ_Weeds01BJ_Weeds01_a`,
  `HW1_01_DecalsA_pal` and `hw1_1_decal2_combi`, `HW1_01_DecalsA_pal` and `OS_RNBJ_BVwalloverlay_0002`, and
  `hw1_1_RN_JA_alfasign_combihw1_1_RN_JA_alfasign_combi_a`. Palette strips (`_pal`) are lookup strips the decal
  shaders combine with the second texture, not surfaces of their own.
- A first try at this binding (2026-12-30) assumed the material list was in geometry order and took any referenced
  name; the repaint was worse (large plain areas, rainbow patches) and was reverted. With the material number read
  from `DrawableModel.ShaderMapping` and the diffuse sheet named by its parameter, the repaint is the best so far:
  the red block downtown and the yellow patch on the west side are gone, the park and city blocks are their own
  textures, and the airport's buildings and the docks wear theirs.

### The world as the codec `gta-v.world` reads it

Observed on the owner's Enhanced install on 2026-12-31, all numbers counted in the 18 archives that are read (`x64c` and
`x64e` to `x64u`).

- **Dictionaries of models (`0x4068e798`) name their models by hashes.** 0x20 is the pointer to the hashes, u32 each, 0x28
  their count (u16), 0x30 the pointer to the list of models in the same order. The name inside each of these models is
  that of the dictionary, `ch1_01_1a_slod1_children.#dd` for all of them, so it says nothing. *Verified: 75,482 models
  have another name inside than the one they are listed by. By the lists 73,847 of 73,853 simple versions have a model,
  by the names inside 1,988.*
- **Things that can break (`0x4068c7a0`)**: 0x30 is the pointer to the shape while it is whole, a drawable with
  `0x406e5710` in place of `0x4068c7f0` and no name; 0x58 the pointer to the name, `pack:/prop_bin`. *129,551 things are
  of such a model; 496 have none at all.*
- **The ball around a drawable** (0x20 and 0x2c) is not to be trusted: for some pieces of the ground its middle lies 500
  metres beside all corners, and one reaches 173,000 km. The codec measures the corners.
- **A thing of a map file** (128 bytes) has its model at 8, place at 32, turn at 48 (the other way round), **scale** at 64
  (along the ground) and 68 (upwards), its **parent** at 72 (i32, -1 for none), at 76 from how far away it is seen (-1:
  its kind says so), at 80 from how near what it stands for is seen, and its level at 84: 0 itself, 1 to 4 and then 6 ever
  simpler versions, 5 itself without any. *Three in ten have a scale other than 1, from 0.05 to 3.3.*
- **The parent** is a place in the list of things of its own map file when the thing there is of a simpler level, and
  otherwise in the one of the parent file, whose name is at 12 of the block `0xd3593fa6` (its own is at 8). A list with
  the same name can be something else, without things; the one with things is meant. *With this 299,790 of 300,180 things
  of level 0 have their simple version. Its model stands 18 metres away from them in the median.*
- **Kinds of things**, in files with the same first number: blocks `0x82d6fc83` (144 bytes), `0x76b0c56c` (160, for what
  is there only at some hours) and `0x10506455` (240, rooms). At 8 is from how far away one is seen, at 88 the hash of its
  name, at 144 of the second kind the hours, the lowest bit for midnight. Night lights have `0x01e0007f`. The map shows
  noon, so they are left out.
- **A dictionary of textures** can have its list on several pages of 0x2000 bytes. Their count is the byte 8 behind the
  pointer at 0x08, which can itself lie behind the first page. The sizes of a texture (their number at 0x22 of its record)
  lie one behind the other.
- **What only a script asks for.** The lowest bit of the flags at 16 of the block `0xd3593fa6` says that the game does not
  load the file by itself. 340 of the 4,512 map files hold things and are such ones: the arches and tents of races, what a
  mission leaves lying around, two rooms that hang 832 metres above the crossing at 42, -780, and every state of a place
  that the story changes, such as the cargo ship afloat and sunk or the railway bridge before and after the crash. The
  module keeps those that stand there when nothing has happened yet, by the names that the published scripts ask for
  (`crates/package-modules/gta-v/src/asked_for_maps.rs`), and the parent files of those. *39 places were painted with and
  without the others on 2026-12-31: no ground, water or building is missing without them.*
- **`x64c.rpf`** has the map files of North Yankton, which only the prologue shows. They are left out, and its models,
  which are used everywhere, are not.
- **`update.rpf`** has 1,422 map files with 291,031 things. None of them has the name of one of the game's own, so they
  replace nothing: they belong to the story's later states and to GTA Online, and are not read.
- **Draw distances** are those of the game's own picture. The 3D view multiplies them by how much finer its picture is.

An archive is looked through once for all of this, and what was found in it is kept (`Survey`). *On this PC that took 60
seconds for all of them on 16 threads, which is how long the disk takes to read 29 GB; putting the world together from
them takes 5.*

### Daylight materials in the satellite and 3D maps

The Enhanced airport dictionaries at offsets 1796303360 and 1801064448 in `x64g.rpf` expand to
8,994,816 and 17,309,696 bytes. Both contain runway concrete. The smaller one also contains
`taxiway2` and `taxiway_edgings_darker`. The scanner and the live reader allow up to 32 MiB for
a dictionary at first; it is 128 MiB now, as the largest one expands to 73 MiB. They keep the 8 MiB bound for a drawable. The scan also records drawable offsets
for reuse after all the placement hashes are known.

- A material's own diffuse sampler takes precedence even when its name contains `decal`.
  An empty slot stays empty until a matching private texture is found. A missing overlay
  cannot borrow another mesh's image. DXGI format 65 is a single byte of opacity per
  pixel. The airport uses this for dark tire tracks.
- For four-layer terrain the second vertex colour is at slot 25, format 28. Its green
  channel mixes the two pairs of layers, and blue mixes the two textures in each pair.
  Where sampler 3228957110 is present, the second UV set (slot 29) addresses a
  blend mask. The first vertex colour's alpha interpolates from the mask to the
  second colour. The map samples the compressed mask at each vertex, then draws
  an opaque base and weighted overlays in the same order in both views. Texture
  alpha on these surfaces does not cut holes in the ground.
  The result can be softer than a per-pixel mask on large triangles.
  See [CodeWalker's terrain shader](https://github.com/dexyfex/CodeWalker/blob/master/CodeWalker.Shaders/TerrainPS.hlsl).
- Reflection proxies, mirror-only models and additive window lighting would obscure the
  actual buildings and trees when drawn as ordinary opaque surfaces. The daylight map
  omits these copies. It keeps the underlying window and facade geometry.
- On opaque surfaces the red and green channels of the first vertex colour control
  natural and artificial ambient light, respectively. The map combines them into
  one brightness value capped at the previous daylight level. See
  [CodeWalker's lighting functions](https://github.com/dexyfex/CodeWalker/blob/master/CodeWalker.Shaders/Common.hlsli).
  Cutouts and decals retain their separate opacity and tint rules.
- Bucket 6 uses flow and fog data. The map transforms the detailed surface triangles
  into world coordinates and passes them to the water renderer. The sea already covers
  the tidal canals. The continuous lake and river strips still cover their original reaches.
  The shoreline foam sampler uses parameter 2277761961. The beach texture's red channel
  controls coverage, as in [CodeWalker's water shader](https://github.com/dexyfex/CodeWalker/blob/master/CodeWalker.Shaders/WaterPS.hlsl).
