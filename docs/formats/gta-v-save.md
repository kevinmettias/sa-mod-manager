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
each label. `FHPB` and `DHP1` have no text there. The table gives `FHPB` the number of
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

**The save cannot prove these, so the checklist leaves them out:**

- Gold in the stunt plane time trials. The stored rank is the place in a race with one
  plane, always 1; beside it is only the best time (`stunt_plane_races.c`).
- The seven secret peyote plants. The game stops writing the flags after the 27th
  plant, and the secret ones come after it (`animal_controller.c`).
- The seventh off-road slot in `OFFROAD_RANKS`: no race of the game's list uses it.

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
that. It starts with the text `GTA-V-PROGRESS-3`; offsets count from the end of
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
marks a mission or round this save cannot reach. Sections 23–26 are one byte an item:
16 property owners 0x2c38 (0 nobody, 1 Michael, 2 Franklin, 3 Trevor), 27 peyote plants
0x2c48, 7 steps of the murder mystery 0x2c63, 15 for-sale signs 0x2c6a.

Section 27 at 0x2c80 is the only one that can be changed: 10 signed 32-bit words for
each of Michael, Franklin and Trevor, in the order cash, special ability, stamina,
strength, lung capacity, driving, flying, shooting, stealth and armour. The table ends
at 0x2cf8.

**Unrecorded is never "not done".** A section the save does not hold has the item
count 0, and a number it does not hold is -1 (or not a number).

## Writing a save

The codec writes a decoded save back (`encode = "gta-v.save"` in the layout):

1. It compares section 27 with the values in the body and writes the ones that differ
   into the body by name.
2. It computes the title checksum and `CHKS` again.
3. It makes the table anew from the changed body. If that is not the table it was given,
   nothing is written. This refuses a change to a number that is only shown.
4. It encrypts the body with the same key, if the file's body was encrypted.

A save whose `CHKS` does not match, or whose body cannot be read, is refused. Nothing in
the body moves, so an unchanged save gives its own file back byte for byte. *Confidence:
verified on two Enhanced saves and one legacy save: the unchanged file is identical;
each of the 30 values changed alone comes back as written, with both checksums right and
only 2 to 4 words of the body different. Not verified: loading an edited save in the
game.*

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

When a skill reaches 100 for the first time, the game writes the play time to
`SPn_<skill>_MAXED`. The codec does the same, and does not touch one that is set.

### Armour

`PP_INFO_STRUCT.ARMOUR.SPn_ARMOUR`, 0 to 100, is put on the character when the save
loads. *Confidence: documented. Source: `startup_positioning.c`, `initial.c`.*

### What cannot be changed, and why

- **Health** is saved but not put back on load.
- **Ammunition and weapons:** one count is shared by all weapons of a kind, and owning a
  weapon is spread over bit fields, slots and attachments. A single value would leave the
  rest behind.
- **The counters behind a skill**, such as the distance run: the game's own statistics
  page shows them, and the points do the same job without a false record.
- **Clock, weather, missions and collectibles:** several parts of the save record each of
  them, and a counter must stay equal to its flags.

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
- The published scripts do hold them, so a map file of the user's own can have them:

| Places of | Script |
| --- | --- |
| start of each mission | `standard_global_init.c`: the mission table names a blip, and the blip table gives its place; some blips have one place for each character |
| which entry of the completion list is which mission | `standard_global_reg.c` |
| strangers and freaks | `randomchar_controller.c`; three missions have no place there |
| random events | the `re_*.c` file of the event |
| hobbies and jobs, properties | the blip table of `standard_global_init.c`, and the script of the activity |
| flights under bridges, for-sale signs, murder mystery, peyote plants | `flyunderbridges.c`, `forsalesigns.c`, `murdermystery.c`, `animal_controller.c` |

### Package data for the map

`packages/gta-v/world-map.toml` names the codec `gta-v.map-tiles` and these bounds.
It has no marker layer, and its `no_markers` line tells the user why.

## Open questions

- A save with a gold rampage, a peyote plant, a step of the murder mystery or a
  destroyed for-sale sign would turn those facts from documented to verified.
- The in-game names of the 60 random events; the published text list has none.
- Whether the game loads an edited save. Every check above was made without starting it.
- The legacy game's tiles and texture layout.
