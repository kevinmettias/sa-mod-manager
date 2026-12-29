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
story. Challenge 39 counts the ones with `2`, and challenge 38 the 32 gang operations.
Both agree in all three saves; only one survival is won in the later two. The value is `600` for the
one that was won and `150` and `160` for two that were not. It is no sum of the cash or respect of their
waves, so what it counts is *not known*, and no counter of the wins was found. A survival is therefore
not offered for marking.

## When the phone lists something

The tables of the game in `misc_tables.vpp_pc` name the mission that opens each of these, and
`story.toml` of the package has them:

| Table | What it says |
|---|---|
| `sr3_city_survival.xtbl` | `Unlock_Requirement` of each survival: `m03` for 24, `m05` and `m19` for one each. A survival is joined with the save by `ctg_object_name` of its object in the zone files, whose second text names who attacks. The groups of the waves say the same for all 26. `Whored Two` are zombies in `notoriety_spawn.xtbl` |
| the same | `Cash_Reward` and `Respect_Reward` of each wave, for three kinds of difficulty: `Medium_Cutoff` is 12 and `Hard_Cutoff` 24. The checklist adds the waves up and names the sum of the easiest and of the hardest. That the cutoffs count the survivals that were won is *inferred*, and so the checklist does not say when they get harder |
| `exploration_diversion.xtbl`, `barnstorming.xtbl`, `collectibles.xtbl` | the pay of a stunt jump, of a hood and a district that is explored, of a flight through a narrow place (at most, with 1.5 and 2 times for flying upside down and on the side), and of each kind of collectible with its thresholds at 5, 10, 15 and 20. That the threshold is paid beside the collectible is *inferred* from the names |
| `sr3_city_hitman.xtbl` | where each target is and what draws it out (`Spawn_Trigger_Info`), its mission (`Gameplay_Unlock_Requirement`), and the place in the list before of the target that has to be dead (`Target_Unlock_Requirement`). `Gameplay_Forced_Unlock` is `m22` for all but four |
| `sr3_city_chop_shop.xtbl` | the mission of each shop, and the hood in which each vehicle drives or is parked with its guards |
| `sr3_city_challenges.xtbl` | `Unlock_Name` of each challenge: `m03`, `m06`, `m07` or `m10` |

*Confidence: the triggers and hoods of the targets and vehicles are verified against the messages of the
game (`hud_us.le_strings` and its neighbors), which say the same. That a mission opens them once it is
done is inferred from the names of the fields; nothing in the three saves speaks against it.* For Tony the
place in the list before is that of Officer Dealy, while his message goes on from Chandler's, so the
package names neither.

What a mission pays is in its `scripted_mission_start` in the zone files: `script_mission_cash` (`f32`),
`script_mission_respect` (`u32`) and `script_mission_unlockables`, the hashes of names in `unlockables.xtbl`,
whose texts say what each is. *Observed for all missions; that the amounts are paid as they stand there has not
been checked in the game.* Where two of the unlockables belong to the two ends of a choice, the reward says "or".

An activity has a table of its own, `_a_<kind>_<district>_<number>.xtbl`, whose level has `Cash_Award`,
`Props_Award` (respect), `Reward` and `Reward2`. `Reward2` is a homie in four of them: Pierce in `rm_dt_01`,
Angel in `es_sw01`, Kinzie in `ha_nw_01` and Zimos in `es_ne_01`. `activity_types.xtbl` names an `Unlockable`
for some kinds, such as `Gang_NPC_Strippers` for the Escorts. *Observed for all 56; that the last one comes with
all activities of the kind is inferred.*

What targets, vehicles, whole lists of vehicles and challenges pay is in the tables named above. A store has its
`Income`, its `Discount` and its `Total_Owner_Discount` in `shop_names.xtbl`, by the `shop_franchise` of its object.
The game says that the income is hourly; that the second discount needs all stores of the kind is inferred from its name.

`store_weapons.xtbl` names the mission after which Friendly Fire sells a weapon: `m06` for four, `m10` for two of
those on the checklist. The four that it never sells and a mission unlocks are in the missions' own lists.

Two stores have `mission_only` in their `shop_flags`, Havemayer Estates and the `Friendly_Fire_MMP03`, and cost
$100. `mission_us.le_strings` has the objectives "Purchase Estates" and "Purchase Friendly Fire", and `MM_P_03`
is "Takeover the City". The other stores, the collectibles, the gang operations and the stunts name no mission
in their objects, so nothing is said about when they open.

Two of the 36 have a wrong place in the list of the phone. For Jake it says Camano Place, while the text
of his message and the table both say Salander. For Ulysses it says Henry Steel Mills, while the point that
the table names for him is in Salander. All other points lie in the hood that the list gives. *Verified* with
the outlines of the hoods ([saints-row-3-city.md](saints-row-3-city.md)).

## Gang operations, rewards and clothes

Read 2026-12-28 from `SRTTR.exe` and the tables of the Remastered.

**Gang operations.** The list at `0x3238` holds the operations that were *found*. The `u32` at `0x3338` has a bit
for each at the same place, set once it is destroyed: the game writes both in the loop at `0x1402a6f00`, coming near
one sets the first mark (`0x1404c3280`), and destroying it sets both (`0x1404c3192`). Until 2026-12-28 the checklist
took the list alone, so it counted what was only found. *Verified in the program; the saves at hand have none or all.*

**Rewards.** What missions, activities and cribs unlock stands among the unlockables, whose names and bits are under
[Upgrades](#upgrades). The expansions and patches have the same two lists again: names at `0x16044` (350 places, 73
used) and bits at `0x165BC`. What gives each is in the mission's own `script_mission_unlockables`, in `Reward` of the
activity tables, or beside the crib in the zone files: the Morningstar, Deckers and Luchadores come with the cribs
Safeword, Burns Hill Reactors and 3 Count, boats and aircraft with the two cribs that are for sale. *Verified: between
two saves with "Gangstas in Space" between them, the rover, the space costume, the two other outfits and the Space
Saints changed from 0 to 1.* That Safeword brings the Morningstar is inferred from the other two.
- `M17_Vehicle_STAG_Tank_Upgrade`, the prototype tank, is 0 because one of the three prototypes of `m17` is given up:
  see [Choices of the story](#choices-of-the-story). `M22_Vehicle_STAG_NForcer` is 0 although its mission is done. The
  checklist leaves both out.

**Clothes.** Two lists of 8 bytes for each garment, the hash of its name in `customization_items.xtbl` and its
variant: the number at `0x4F6C` and the list from `0x4F70`, and for what `customization_stores.xtbl` marks as `dlc4`
the number at `0x12040` and the list from `0x12044`. The five clothes stores sell 460 different ones. *Verified: of the
43 that are owned here, 21 are in the first list and 22 in the second, just as the mark says.* The store table of the
original has not been read, so the checklist looks in both lists. Whole outfits have lists of their own (`0x90C0` and
`0x169CC`), but no store outfit was bought in the saves at hand, so what buying one writes is not known.

## Statistics

`0x3340`: 149 records of 8 bytes: the value, `u32` or `f32`, and a `u32` that is `0`, or the
number of the statistic for a share of hits. They are the statistics 68 to 216 of the program, one
after the other: the loop at `0x1402eb960` of `SRTTR.exe` reads them. The names are in a list
of the program, each with its number *behind* it, and both editions have the same 217. The kind of
value is that of `stats.xtbl`. The package has all of them.

| Offset | Statistic | How it was checked |
|---|---|---|
| `0x3360` | compliments paid | the same number as challenge 36 |
| `0x3380` | gang members taunted | the same number as challenge 16; with civilians and police it is the sum of all taunts |
| `0x3390` | cars customized | went from 9 to 10 between two saves, and "The American Dream" was unlocked in the time between them |
| `0x34f0` | gang members killed | three below the sum of the three gangs behind it, in both saves |
| `0x3568` | brutes killed | between people run over and mascots; 55 with challenge 0 done at 30 |
| `0x3590`, `0x3598` | kills with the bat, hits with the jar | by their place alone |
| `0x35a8` | nut shots | by its place alone |

*Confidence: verified for the order: other places that challenges confirm are `0x3488` hijacked
vehicles, `0x34c0` boats destroyed, `0x35f0` distance of big air and `0x37c0` distance through the
windshield, and the kinds of value fit all three saves.*

- What the game calls "hit pct" is a number of hits, to be held against the shots before it. The
  number of the statistic behind the value marks such a record.
- Challenges confirm the units: metres for big air, two wheels, wheelies, stoppies, the windshield
  and the oncoming lane, seconds for streaking and vehicle surfing.
- Statistics 0 to 67 are not in the save. The program works some of them out, such as the missions
  that were finished, and keeps the others in [the player profile](#the-player-profile): time played,
  time as a man and as a woman, testicular assaults, taunts and compliments, "Dukes" hijacks.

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
| `0x4e68` | 10 × 24 | handle, `u32` locked, `u32` level, `u32` look | cribs and strongholds |
| `0xff18` | 113 × 16 | handle, `u32` state, `2` once done | 63 stunt jumps (`jump collection`) and 50 `barnstorming`; their count is at `0xff10` |
| `0x112a8` | 33 × 16 | handle, `u32` flags | hoods: 18 on land, 15 of water and of the cyberspace; bit 0 is set once explored |
| `0x11670` | 154 × 16 | handle, `u32` taken | blocks of the city takeover |

- **Status of a mission.** Bit 0: can be started now. Bit 2: done and closed. Bit 6: was done
  once, and stays when the mission can be played again. Bit 7: what the mission unlocks was given.
  The end of a mission looks at it, gives nothing where it is set, and sets it else (`0x14027baa0`);
  nothing takes it back. So a mission that is played again unlocks nothing. In somebody else's game
  the status of that game counts. In a new game only the first mission has bit 0. *Confidence: verified for bit 6:
  in the two later saves the missions with it are those whose achievements the account has.*
  Bit 4: was finished together with somebody else. The program counts "coop - missions and
  strongholds completed" by it (`0x14027fac0`), where it asks for bit 2 or 3 to count the missions
  that are done, and it copies the status into the save as it is (`0x140283310`). *Confidence:
  documented by the program; no save with such a mission was at hand.*
- **Levels of a stronghold.** `0`: not yours. `1`: yours. `2` and `3`: with its first and second upgrade.
  The look is the level that is on show, `0` for a crib. "Pimped Out Pad" is given once a
  stronghold reaches level 3 (`0x140212563`). *Confidence: documented by the program; verified for 0
  and 1.*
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
  from their block. What lies over water is named after the nearest hood. Sierra Point has no
  blocks, so its five finds go by the outline of [the city](saints-row-3-city.md).
- **What the game writes for a stunt.** Two of the saves are of one session, with one jump and one
  barnstorming between them. For each of the two the game set the state from `0` to `2` and added
  one to the counter at `0x3f8` or `0x3f0` and to the statistic at `0x3640` or `0x3638`. No other
  number of the save goes from the older count to the newer. Marked in the older save, both give
  the same bytes in all three places as the newer save has. *Confidence: verified by comparing the
  saves; a marked save has not been loaded in the game.*
- **Hoods.** Bit 0 is `0` for all in a new game and `1` for all 18 in the later saves, which agrees
  with challenge 10 and its achievement. What bits 1 and 2 mean is not known.

Store names and prices are in `shop_names.xtbl`.

## Weapon upgrades

`0x4bc8` has room for 50 `u32` hashes of the weapons that were upgraded, and `0x4c90` a `u32` for
each at the same place: bit 0 for level 2, bit 1 for level 3, bit 2 for level 4, the last. These
names are hashed with their capitals as they are written. *Confidence: verified by the rounds of
the magazine, which the save has too: the police shotgun holds 12 with the value 3 and 14 with the
value 7, as `weapon_upgrades.xtbl` says for levels 3 and 4.*

16 weapons, the electric grenade, the grenade, the flashbang and the molotov have four levels, the Reaper
Drone has three (`Special-DroneLvl2` and `Lvl3` are all of it in `weapon_upgrades.xtbl`), and the
baseball bat has two. Each level has its `upgrade_price` there. "Cowboy Up" (`0x1403e98c0`) wants one weapon with all of its upgrades in each of
eight slots: melee, pistol, SMG, shotgun, rifle, explosive, special and grenade. *Confidence: the
names of the bat and the grenades are those of `items_inventory.xtbl`, as for the others; no
save with one of them upgraded was at hand.*

## Expansions

| Offset | Records | Fields | What it is |
|---|---|---|---|
| `0x16644` | 9 × 12 | `u32` name hash, `u32` completed, `u8` alone, `u8` together | activities of Genki Bowl VII; `dlc1_a_tbp_test` is a leftover that is never done |
| `0x16948` | 10 × 8 | `u32` name hash, `u32` status | homies of the expansions |
| `0x19138` | 21 × 16 | as the missions above | six missions and nine activities of Genki Bowl VII, three missions each of Gangstas in Space and The Trouble with Clones |

*Confidence: verified: between the two later saves the last mission of Gangstas in Space was played,
its record and the homie Kwilanna changed, and the account has the achievement.* The original is also
sold without expansions; a save without these records has no items for them.

## Choices of the story

`0x12030` is a byte with a bit for each choice (written at `0x1402a7549`):

| Bit | Choice | Mission |
|---|---|---|
| 3 | the Syndicate tower was blown up | "The Belgian Problem" (`m06`) |
| 4 | Killbane was killed | "Three Way" (`m22`) |
| 5 | Killbane was unmasked | "Murderbrawl XXXI" (`m21`) |

The tower has a reward for either side as well: `Cash_Bonus_Modifier` for the one that stays and
`Respect_Bonus_Modifier` for the one that falls. The script of the mission takes the other one off
the list of rewards. Both are among the [upgrades](#upgrades), and the checklist goes by them first, because a mission
that is played again writes the byte anew. The achievement comes with the byte, each time the choice is made
(`0x140627652`: 5 for the tower that falls, 4 for the other), and the bonus once. *Confidence: verified for the tower
that stays: the owner's saves have the reward and the account has "Tower Defense".*

Seven missions leave out a part of what they unlock, each in its script with `mission_set_excluded_reward`:

| Mission | Left out |
|---|---|
| `m06` | `Cash_Bonus_Modifier` or `Respect_Bonus_Modifier` |
| `m09` | `Lump_Sum_of_Money` or `Weekly_cash_for_hos` |
| `m13` | `Homie_Josh` and `Homie_Nyteblayde` for handing Josh to Cyrus, else `Auto_Complete_City_Takeover_District` |
| `m16` | `Vehicle_Customization_Price` or `Weapon_Customization_Price` |
| `m17` | one of `M17_Vehicle_Jet_Bike`, `Crib_Weapon_Satchel_Charges` and `M17_Vehicle_STAG_Tank_Upgrade` |
| `m19` | `Homie_Zombie_Backup`, or `Homie_Mayor_Reynolds` and `Homie_SWAT_Backup` |
| `m21` | `M21_Weapon_Killbanes_Gloves` or `M21_Clothing_Killbanes_Mask` |

*Verified for the first six: in the save at 98 % just what the choice left out is 0, and the rest is 1.* What was left
out does not come later, for a mission unlocks once.

## The player profile

`sr3DEF_PROFILE` stands beside the saves and is one file for all of them. Little endian. It begins
with the statistics of every save together: a byte with the length, then the value, for each
statistic that is written, in the order of their numbers. The length is 4 but for "unique vehicles
owned" at `0x64`, which the program writes empty (`0x1402ed860`).

| Offset | Value | |
|---|---|---|
| `0x01` | `f32` | time played, in seconds |
| `0x75` | `f32` | time played together with somebody else, in seconds |
| `0x8E`, `0x93` | `f32` | time played as a man and as a woman, in seconds |
| `0x9D` | `u32` | testicular assaults |
| `0xA2` | `u32` | gang members taunted or complimented |
| `0xA7` | `u32` | "Dukes" hijacks |

*Confidence: verified: man and woman together are the time played, but for 47 seconds in 26 hours, and the
values agree with what the account has: 381 hijacks with "Bo-Duke-En" unlocked, and "Gender Equality",
"Ow My Balls!", "Love/Hate Relationship" and "Third and 30" locked at 385 seconds, 0, 1 and 95,761
seconds.*

The achievements for these go by the profile and not by a save. The manager reads it and does not
change it, nor put it into a save set: restoring an older one would take the counts of the other saves back.

## What the achievements ask for

`achievements.xtbl` has the figures, and a list at `0x140dcde00` of `SRTTR.exe` the missions: "Titanic Effort" is
`m17`, "My Name Is Cyrus Temple". "Love/Hate Relationship" counts gang members only, so compliments to
others do not help.

The feats of the expansions are not in the save. The scripts of Gangstas in Space and The Trouble with
Clones keep their counts with `dlc_achievement_counter_set`, which writes one of three numbers at
`0x141fcc080`; only it and `dlc_achievement_counter_get` use them, so they carry a count over a checkpoint
and nothing else. The scripts set them to 0 when the mission starts, and give the achievement at the
goal: 15 cameramen, 20 alien ships and so on. For Genki Bowl VII the save has the nine records above and no
counter; of the 149 statistics, "mascots killed" is the only one near, and it counts all over the city.
*Confidence: verified in the scripts and the program.*

"Partners in Crime", "Crew of Two" and "Bromance in the Row" are in `achievements.xtbl` of the original only: 46
of "coop - missions and strongholds completed", 56 activities and 18,000 seconds. The first counts bit 4 of
the status (above) over the missions and strongholds without `does_not_count` in their `mission_flags`
(`0x14027fb42`). In `sr3_city_0.vpp_pc` that is 47 of the 53: `mm_m1_5`, `mm_m16_5`, `mm_p_07`, `mm_a_05`,
`mm_k_06` and `mm_z_05` have it. *Confidence: verified in the tables and the program; no save with such a
mission was at hand.*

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
