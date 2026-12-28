# Saints Row: The Third (original PC) save format

Facts used by the `saints-row-3-saves` package (`packages/saints-row-3-saves/`)
and its layout. The original game and the Remastered both depend on it. Observed facts were measured read-only on the owner's saves on
2026-12-15. No save files or game data are committed (OD3).

Sources:

- saintsrowmods forum thread "SR:TT save game schema" — community field-order
  notes for the `.sr3s_pc` format.
- Corrodias "SR3 Save Editor C" source archive — offsets used for money,
  activities, missions, homies and other sections.
- Owner saves `sr3save_00..02.sr3s_pc` (108,776 bytes each) in the Steam
  `978300` remote folder. *Observed.*

## Framing

- The file is exactly 108,776 bytes (`0x1A8E8`). The leading `u32` is a
  reflected CRC-32 (polynomial `0xEDB88320`, init `0`, no final xor, stored
  little-endian) over bytes `0x04..0x1A8E8` followed by `0x118` zero bytes:
  the in-memory save buffer is `0x1AA00` bytes and the hash covers the whole
  buffer while the file write only emits `0x1A8E8` bytes. The load path does
  not appear to check this snapshot hash, but the package verifies and
  recomputes it for byte-identical output. *Confidence: verified on all three
  owner saves; disassembly evidence from the IdolRecomp save spec.*
- Offsets below are absolute from the start of the file. All integers are
  little-endian unless noted. *Observed.*

## Header

| Offset | Type | Meaning | Confidence |
|---|---|---|---|
| `0x00` | `u32` | reflected CRC-32 as above | verified |
| `0x04` | `u32` | version (`0`) | observed |
| `0x08` | `u32` | minor version (`101`) | observed |
| `0x0c` | `u32` | build version (`1`) | inferred |
| `0x10` | `u32` | unknown constant (`666`) | inferred |
| `0x14` | `char[65]` | level name (`sr3_city`, NUL-padded) | observed |
| `0x58` | `u64` | closest crib object handle | documented |
| `0x60` | UTF-16LE `char[9]` | save time, e.g. `17:00:59` | observed |
| `0x72` | UTF-16LE `char[9]` | save date, e.g. `07.10.26` (MM.DD.YY) | observed |
| `0x84` | `u32` | mission save description id (`127` in new-game slot, `23`/`38` in others) | inferred |
| `0x88` | `u32` | percent complete (`0`, `98`, `97` observed) | observed |
| `0x9c` | `f32` | elapsed seconds (float copy) | observed |
| `0xa0` | `u32` | elapsed seconds (integer copy) | observed |

The 200-entry saved-cheat checksum array follows the cheat count near `0xcc`;
the package does not claim its fields.

## Known sections

- `0x3f0` four `i32` counters: aerial stunts found, secret areas found, jumps
  found, collectibles count. In observed saves these were `(0,0,0,0)` for the
  new-game slot and `(12,0,7,80)` / `(11,0,6,80)` for the two progressed
  saves. *Observed.*
- `0x400`: `collectibles count` × 16-byte records: `u64` handle at `0x00`,
  `u32` collectible type at `0x08` (`0..3`, 20 of each in the complete set),
  four bytes padding. *Observed.* Only those that were found are listed.
- `11156` (`0x2b94`): `60` activity records × 12 bytes — `u32` name hash,
  `u32` completed, `u8` single-player completed, `u8` co-op completed, two
  filler bytes. *Source: Corrodias Sr3SaveFile constants; observed.* 56 of them
  are activities; see [Names of the records](#names-of-the-records).
- `11928`: activity discovery bitfield (8 bytes). *Source: Corrodias.*
- `12856`: 32 gang-operation handles × 8 bytes. *Source: Corrodias.* They are those
  that were destroyed; the list is empty in a new game.
- `14320`: 128 mission records × 16 bytes — `u64` handle, `u64` status
  bitfield. *Source: Corrodias.* See [Places by handle](#places-by-handle).
- `17204`: 28 homie records × 8 bytes — `u32` name hash, `u32` status
  (`1` = gained in observed saves). *Source: Corrodias; observed.* The first 24
  are used. That source has the homies of the expansions at `91796`, which is in the
  middle of another list; they are at `0x16948`, see [Expansions](#expansions).
- `0x2ea0`: hitman lists, `0x2f14`: vehicle thefts, `0x2f50`: challenges,
  `0x3098`: survival, `0x3340`: statistics, `0x4428`: upgrades. All are below.
- `19056`: player money in cents (`2478549` = `$24,785.49` observed).
  *Source: Corrodias Sr3SaveFile `OFFSET_FOR_MONEY`; observed.*
- `0x900..0x2b54`: avatar appearance and customization blob (8788 bytes).
  *Source: Corrodias.*

## Names of the records

A record is told by the hash of its name in the tables of the game: CRC-32 of the
name in lower case, initial value `0`, no final xor, as in Saints Row 2. The tables
are in `misc_tables.vpp_pc`; both editions name the same records and ask for the same
numbers, but for `HomieSlot1`, which is free in the original. *Confidence: every record
below was read in two progressed saves of the Remastered (97 and 98 %) and a new game.
A save of the original has not been read.*

- **Activities.** `_A_<kind>_<district>_<number>`: ten kinds, 56 names. The other four
  records are `Angel's Casino`, `Zombie Area`, `daedelus_area` and `steel_mill_area`.
  They are areas of missions and stay `0` at 98 %.
- **Homies.** 24 names of `homies.xtbl`. `taxi` and `emergency` stay `0`. `mayor_tate`,
  `swat_team` and the mayor's favor are one end of the mission "Zombie Attack", and
  `zombie_horde` the other, so no save has both. `angel` and `angel-masked` are the
  same person.

## Assassinations

`0x2ea0`: `u32` `7`, the number of lists. From `0x2ea4`, seven records of 16 bytes:

| Offset | Type | Meaning |
|---|---|---|
| `0x0` | `u32` | targets of the list: 7, 7, 7, 4, 4, 4, 3 |
| `0x4` | `u32` | how many are dead |
| `0x8` | `u8[8]` | one for each target, in the order of `sr3_city_hitman.xtbl`: `7` dead, `4` can be met, `0` and `2` wait for the list |

*Confidence: verified: the count agrees with the sevens in all lists of both saves.*

## Vehicle thefts

`0x2f14`: five records of 12 bytes: `u32` hash of the shop (`chop01` to `chop05`), `u32`
vehicles delivered, `u32` bits. Bits 0 to 5 are the vehicles in the order of
`sr3_city_chop_shop.xtbl`, and bit 8 is set once the list is open. *Confidence: verified:
the count agrees with the bits in both saves.*

## Challenges

`0x2f50`: 41 records of 8 bytes: `f32` how much was done, `u32` status, `1` open and `3`
done. The game stops counting at the goal. Records 0 to 25 and 36 to 40 are in the order
of `sr3_city_challenges.xtbl`. Records 26 to 35 are in the order in which the program
registers them: near misses, bail-out damage, money for vehicle mods, human shields,
two wheels, multi-kills, base jumps, kills without a weapon, STAG commandos, stoppies.
*Confidence: verified: in both saves a record is done exactly when its number is at the
goal of its name, for all 41.*

`0x3098`: 26 records of 16 bytes for survival: `u64` handle, `u32` value, `u32` state whose
low byte is `2` once it was won, and whose second byte is `1` for all 26 after the start of the
story. Challenge 39 counts the ones with `2`, and challenge 38 the 32 gang operations at `12856`.
Both agree in all three saves; only one survival is won in the later two.

## Statistics

`0x3340`: 149 records of 8 bytes: the value, `u32` or `f32`, and a `u32` that is `0`, or the
number of the statistic for a share of hits. The order is that of the list of names in the
program, without those that the game computes from something else. The package reads four:

| Offset | Statistic | How it was checked |
|---|---|---|
| `0x3360` | compliments paid | the same number as challenge 36 |
| `0x3380` | gang members taunted | the same number as challenge 16; with civilians and police it is the sum of all taunts |
| `0x34f0` | gang members killed | three below the sum of the three gangs behind it, in both saves |
| `0x3568` | brutes killed | between people run over and mascots; 55 with challenge 0 done at 30 |

Other places that challenges confirm: `0x3488` hijacked vehicles, `0x34c0` boats destroyed,
`0x35f0` distance of big air, `0x37c0` distance through the windshield.

Seven statistics of that list are not in the save: time played as a man and as a woman,
money gambled, testicular assaults, taunts and compliments together, "Dukes" hijacks and
customized cars. The values at `0x3590` and `0x3598` stand where kills with the bat and hits
with the jar would fit, which is not proven.

## Upgrades

| Offset | Type | Meaning |
|---|---|---|
| `0x4428` | `u32[283]` | hash of the name in `unlockables.xtbl` |
| `0x49a0` | 283 bits, room for 352 | bought or given, lowest bit first, in the order of the names |
| `0x49cc` | 283 bits, room for 352 | on sale or given |

The order of the names is not that of the table of the original, so a bit is found through
the name at its place. 124 upgrades have a price. For 118 of them `respect_levels.xtbl` has
the level from which they are sold; the other six are never on sale. *Confidence: verified:
at respect level 50 all 118 are on sale and none of the six, at level 48 all but the nine of
levels 49 and 50, and each upgrade that was bought is on sale.*

## Places by handle

Missions, stores, crib doors, blocks and finds are objects of the city. They are in the zone
files (`.czn_pc`) inside `sr3_city_0.vpp_pc` and, for the expansions, `dlc1.vpp_pc` to
`dlc3.vpp_pc`. An object has a `u64` handle, that of its parent, a type and properties, each
under the hash of its name. The save names objects by the handle. The handles are the same in
the original and the Remastered, compared for every kind below. The lower half of a handle is
unique within each list, so the package looks for that half.

A new game has every record already, but for the lists of what was found or destroyed. A value
of `0` in an older save therefore means "not yet".

| Offset | Records | Fields | What it is |
|---|---|---|---|
| `14320` | 128 × 16, 113 used | handle, `u32` status | 53 missions and 60 activities |
| `0x3098` | 26 × 16 | handle, `u32`, `u8` state, `2` once won, `u8` open | survivals |
| `0x4e68` | 10 × 24 | handle, `u32` locked, `u32` unlocked, `u32` stronghold of a gang | cribs and strongholds |
| `0xff18` | 113 × 16 | handle, `u32` state, `2` once done | 63 stunt jumps (`jump collection`) and 50 `barnstorming`; their count is at `0xff10` |
| `0x112a8` | 33 × 16 | handle, `u32` flags | hoods: 18 on land, 15 of water and of the cyberspace; bit 0 is set once explored |
| `0x11670` | 154 × 16 | handle, `u32` taken | blocks of the city takeover |

- **Status of a mission.** Bit 0: can be started now. Bit 2: done and closed. Bit 6: was done
  once, and stays when the mission can be played again. Bit 7 is set for what is played as a
  mission. In a new game only the first mission has bit 0. *Confidence: verified for bit 6:
  in the two later saves the missions with it are those whose achievements the account has.*
- **Names and order.** The object has the text key of the title, and a list of the missions
  that have to come first. `MM_K_02` has the title of `MM_K_03` and the other way round.
  `mm_m1_5` has no title. `m23` and `m24` are the two ends of `m22`, which opens again
  after either.
- **Blocks.** Each names the object that decides it: 64 stores and properties, 56 activities,
  32 gang operations and the two cribs that are for sale. The parent of a block is its hood,
  and that of a hood its district: Downtown has 43 of them, New Colvin 37, Stanfield 35 and
  Carver Island, with Arapice Island, 39. *Confidence: verified that what is taken equals the
  stores, activities, gang operations and bought cribs that are done, and that the five
  achievements of the districts were unlocked with all of them taken.* No save with only a part
  of the stores was at hand.
- **Finds.** The numbers of stunt jumps and barnstormings done agree with the counters at `0x3f8`
  and `0x3f0` in all three saves. The hood of a find is the one whose outline it lies in. The
  same method gives the right hood for all 96 stores and gang operations, whose hood is known
  from their block. What lies over water is named after the nearest hood.
- **Hoods.** Bit 0 is `0` for all in a new game and `1` for all 18 in the later saves, which agrees
  with challenge 10 and its achievement. What bits 1 and 2 mean is not known.

Store names and prices are in `shop_names.xtbl`.

## Weapon upgrades

`0x4bc8` has room for 50 `u32` hashes of the weapons that were upgraded, and `0x4c90` a `u32` for
each at the same place: bit 0 for level 2, bit 1 for level 3, bit 2 for level 4, the last. These
names are hashed with their capitals as they are written. *Confidence: verified by the rounds of
the magazine, which the save has too: the police shotgun holds 12 with the value 3 and 14 with the
value 7, as `weapon_upgrades.xtbl` says for levels 3 and 4.*

The 17 weapons with four levels are listed. The baseball bat and the grenades have upgrades of another
kind, and no save with one of them was at hand.

## Expansions

| Offset | Records | Fields | What it is |
|---|---|---|---|
| `0x16644` | 9 × 12 | `u32` name hash, `u32` completed, `u8` alone, `u8` together | activities of Genki Bowl VII; `dlc1_a_tbp_test` is a leftover that is never done |
| `0x16948` | 10 × 8 | `u32` name hash, `u32` status | homies of the expansions |
| `0x19138` | 21 × 16 | as the missions above | six missions and nine activities of Genki Bowl VII, three missions each of Gangstas in Space and The Trouble with Clones |

*Confidence: verified: between the two later saves the last mission of Gangstas in Space was played,
its record and the homie Kwilanna changed, and the account has the achievement.* The original is also
sold without expansions; a save without these records has no items for them.

## What the save does not tell

- Which mission ends an act, and which end the first act had. The achievement "Titanic Effort" was
  unlocked in the hours of `mm_m16_5`, `m17` and `m18`.
- Whether a mission was played with somebody else.
- What the upgrades of a stronghold are. That has not been read, and is not proven to be missing.

## Checksum

- Algorithm: `crc = (crc >> 8) ^ T[(crc ^ byte) & 0xFF]` with the standard
  reflected CRC-32 table (`T[1] = 0x77073096`), initial value `0`, final
  result not complemented, stored little-endian at `0x000`.
- Covered bytes: `file[0x004:0x1A8E8]` followed by `0x118` zero bytes (the
  in-memory buffer is `0x1AA00` bytes; the last `0x118` are never written to
  disk). Hashing only `0x04..EOF` without the zero tail does not match.
- Verified on all three owner `sr3save_00..02.sr3s_pc` files. The console
  Apollo patch's `CRC32(0x04..EOF) XOR 0xFFFFFFFF` does not apply to PC
  saves. *Confidence: verified; source: IdolRecomp SR3 save-format spec
  `team-a/spec-save-format.md` §6.1.*

## World map

- The original SR3 packfiles live under `packfiles\pc\cache\*.vpp_pc` and use
  VPP_PC version **6** (magic `0x51890ACE`, version `6`):
  header fields from `0x154` are entry count, package size, index size
  (`count * 24`), names size, uncompressed data size and compressed data size
  (`0xFFFFFFFF` when the archive is stored uncompressed). The index starts at
  `0x800`; each 24-byte entry is `name_offset, 0, data_offset, size,
  compressed_size, 0`; names follow at the next 0x800 boundary and data at the
  next 0x800 boundary after names. *Confidence: observed on the Steam
  install; matches the community v6 extractor layout.*
- The pause-map texture is in `interface.vpp_pc` (uncompressed):
  `ui_map_world_city.cvbm_pc` (118 bytes, data offset `0x4bc6000`) and
  `ui_map_world_city.gvbm_pc` (2,097,152 bytes, data offset `0x4bc6800`).
  The header is `GEKV` version 13, header size `0x76`, data size
  `0x00200000` at `0x0c`, width `2048` at `0x20`, height `2048` at `0x22`,
  pixel format `400` (DXT1) at `0x24`, source name
  `ui_map_world_city.tga` at the tail. The data is DXT1 as in SR2.
  The `saints-row-3-saves.vbm-pc` codec decodes it to a 2048x2048 RGBA image.
  *Confidence: observed; verified by decoding the owner install.*
- The world-to-image transform is not yet located; the map is uncalibrated
  pending calibration pairs or decompiled engine code. *Confidence: unknown.*

## Open questions

1. World-to-map calibration transform.
2. Full field offsets for the remaining gameplay sections beyond the verified
   layout entries.
