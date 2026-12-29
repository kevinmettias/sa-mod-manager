# Saints Row: The Third: the city, for the map

Where everything the save counts is in Steelport, and what the parts of the city are
called. The codecs `saints-row-3-saves.city-places`, `.city-things`, `.phone-places`, `.areas` and
`.outlines` rely on these facts. **Observed** means measured read-only on the owner's Steam install of Saints
Row: The Third Remastered on 2026-12-28. Nothing from the game is committed: the places
are read from the installed game, and tests build synthetic files in these layouts.

Companion pages: [saints-row-3-packfiles.md](saints-row-3-packfiles.md) (the archives and
the picture of the map) and [saints-row-3-save.md](saints-row-3-save.md) (the save).

## Where the city is

| Archive in `cache\` | What is taken from it |
|---|---|
| `sr3_city_0.vpp_pc` | the zone files (`.czn_pc`) in its 44 containers (`.str2_pc`), 1,326 of them |
| `dlc1.vpp_pc`, `dlc2.vpp_pc`, `dlc3.vpp_pc` | the same of the three expansions, 46, 31 and 16 |
| `misc.vpp_pc` | `hud_us.le_strings`, the English texts with the names of the hoods |

The other archives of the city (`sr3_city_1`, `sr3_city_missions`) hold no zone with an
object that the save counts. *Observed.*

The original game has its archives in `packfiles\pc\cache\`. They hold the same containers with the same objects:
all 69 activities, 65 starts of missions, 64 shops, 33 hoods, 32 gang operations, 26 survivals, 10 cribs, 20 photo
places, 90 script items, 606 trigger volumes and 154 blocks of the Remastered are there with the same handles.
*Observed on the owner's Steam install on 2026-12-29.*

## The objects of a zone

A zone file is a row of sections, each with a head of `0x20` bytes: `u32` id, `u32` size
without the head. The one with the id `0x2234` holds the objects. 306 of the 1,419 files
have it. *Observed.*

| Offset in the section | Meaning |
|---|---|
| `0x00` | `FBOW` |
| `0x04` | `u32` version, `5` |
| `0x08`, `0x0C` | `u32` number of objects, twice |
| `0x30` | the handle of every object, `u64` each |
| next multiple of 16 | the objects, each at a multiple of 16 |

An object:

| Offset | Meaning |
|---|---|
| `0x00` | `u64` handle. It is in the table above in all 31,121 objects |
| `0x08` | `u64` handle of the object it is a part of, or 0 |
| `0x10` | `u32` hash of what it is |
| `0x14` | `u16` number of properties |
| `0x16` | `u16` size of the properties in bytes |
| `0x18` | `u32`, mostly 0, not understood |
| `0x1C` | the properties, each at a multiple of 4 from here |

A property is a `u16` type (0 is a text), a `u16` size, the `u32` hash of its name and the
value.

A hash is the CRC-32 of the name in lower case, from 0 and without a last inversion. The
names stand as text in the game's program: 41 of the 43 kinds of objects and 329 of the 347
properties have theirs there. *Observed*, by hashing every word in `SRTTR.exe`. This page
and the codec use those names.

The zones of the original game say the same in less room. A section has a head of 12 bytes (id, size, 0) and starts at a
multiple of 4, and its id has the highest bit as well: `0x80002234`. Counts and places in the file have
`u32` in place of `u64`, so a row of the list of lanes has 8 bytes. The handles are at `0x20` of the section, and each
object is at the next multiple of 4. The tree of a hood has its planes at `0x10`. *Observed: all 667 zones with objects
read to their end, and each of their 167,357 objects is in the table of its zone.*

`object_smart_transform` is where an object stands: `f32` x, height and z, in some followed
by a rotation. A hood and a block are at 0, 0, 0 and have a border instead.

## The numbers of the save

The save keeps its records by the same handles, so nothing has to be matched by hand:

| Record of the save | Kind of object | Found |
|---|---|---|
| missions | `scripted_mission_start`, and `activity_start` for those that are activities | 113 of 113 |
| survivals | `survival` | 26 of 26 |
| gang operations | `flashpoint` | 32 of 32 |
| cribs | `crib` | 10 of 10 |
| collectibles | `script_item` (60) and `photo_op` (20) | 80 of 80 |
| stunts | `trigger_volume` | 113 of 113 |
| hoods | `hood` | 33 of 33 |
| blocks | `city_takeover_region` | 154 of 154 |
| missions of the expansions | as above, in the expansions | 21 of 21 |

The save has an activity by the hash of its name instead, which is the hash of
`ctg_object_name` of the `activity_start`: 56 of 56, and 8 of 8 in the first expansion.
*Observed on three saves of the owner.*

The codec gives a place by the low 32 bits of the handle, which is what the checklist
compares (`where` in `progress.toml`), and an activity by the hash of its name as well.
`ids = "records"` in `world-map.toml` joins the two. Four pairs among the 24,701 objects
share these 32 bits; none of them is something the save counts.

The city has no pickup that comes back. Of the 90 `script_item` objects 60 are the collectibles, and the other 30
(ropes, clapboards, a sword, the weapons of an expansion) stand in rooms of missions outside of the city. *Observed*,
in all zones and the expansions.

## Places without a number

`city_things.rs` takes from the zones what no save counts. Containers with a `^` in their name are the city in some
state of the story and are left out.

| Place | Object | Found |
|---|---|---|
| Rooms | the container of `sr3_city_1` that has the room, at its `interior_volume`, or at its first `door` | 10 with a name in the codec |
| Shops with a till | `shop_object` with a `shop_clerk`; `shop_holdup_min_cash` and `_max_cash` are what is in the till | 29 |
| Garages, helipads, a hangar, a boat dock | `garage_info` whose `garage_type` begins with `crib`; those of a mechanic are in his shop | 10 |
| Hospitals | `level_respawn`, where the player wakes up after a death | 4 |
| Dancers, guitar players | `action_node_group` by the hash of its type; the names are in `action_node_groups.xtbl`. Those within 60 m are one place | 35 and 31 |

Both editions have the same 119 places. *Observed.* The bar, the diner, the casino, the strip club and the warehouse have
pool tables, dartboards, jukeboxes, pinball and arcade machines; whether any of them can be used was not found out. That the PR Center can be entered at any time, and that the police then come, is from
[saintsrow.fandom.com](https://saintsrow.fandom.com/wiki/File:Nyte_Blayde_Returns_-_PR_Center_break_room.png).

## What the phone lists

The tables of the wanted vehicles and the targets (`sr3_city_chop_shop.xtbl` and
`sr3_city_hitman.xtbl`) do not go by handles but by names:

| Named by the table | Found in the zones | Used for |
|---|---|---|
| a point (`Navpoint_Name`, `Location_Name`) | a `navpoint` with that `ctg_object_name` | 14 parked vehicles, 15 targets |
| the room of a shop | the `shop_object` with that `shop_interior_zone` | Kirsten, Tony and Dr. Wang |
| a hood | the `hood` with that `hood_display_tag` | 14 vehicles that drive around, 16 targets |

*Observed*: each of the 29 points is there exactly once. What has a hood only is put in the
middle of that hood. For Dr. Wang the table names Loren Square, which has one surgeon. Lt. Gorshin
and Blaize come in a whole district, and the Lockdown and the N-Forcer wherever the player
is hunted, so those four have no place.

## Blocks

A `city_takeover_region` is a block that somebody has. `city_takeover_points` is its
border, pairs of `f32` x and z, and its parent is the hood. `city_takeover_gameplay` is the
handle of what the block is had by doing:

| Kind | Blocks |
|---|---|
| `shop_object`, a store or a property | 64 |
| `activity_start` | 56 |
| `flashpoint`, a gang operation | 32 |
| `crib` | 2 |

Those are all 154. A store of the checklist is a block of the save, and it is marked where
its `shop_object` stands, which is its door. *Inferred* from the property of that name and
from the place: 63 of the 64 are inside their own block.

The save has a record of each block with a `taken`. It is 1 exactly when the thing the block
is had by is done: in all 154 blocks of three saves. Those saves are either at the very
start or complete, so a city that is taken in part has *not been checked*.

Until a block is taken it is counted for the gang of its district, `district_team`:
Morningstar in Downtown and New Colvin, the Luchadores on Carver Island, the Deckers in
Stanfield. The colors are from the game's tables: the clothes of the Deckers are
(25, 157, 229) in `npc_color_palette.xtbl`, those of the Saints purple and those of
Morningstar `red6` in `customization_outfits.xtbl`, and a car of the Luchadores glows green.

## Hoods

`hood_display_tag` and, on its parent, `district_display_tag` are the ids of the names the
game shows. 18 hoods are on the mainland; the other 15 are water.

The border of a hood is that of its blocks together. Of the 220 collectibles, stunts,
survivals and gang operations whose hood the checklist had named before this was read, 218
are in a block of that hood, 2 in none and none in another. *Verified.*

Sierra Point has no blocks (`unconquerable` in its `hood_flags`). Its ground comes from its
tree.

### The tree of a hood

`hood_bsp_tree`, by which the game can ask whether a place is in the hood:

| Offset | Meaning |
|---|---|
| `0x00` | `u32` number of planes |
| `0x04` | `u32` number of nodes |
| `0x20` | the planes, four `f32` each: a normal and a distance |
| after them | the nodes, three `u16` each: the plane, and the next node behind it and before it |

A place `p` is before a plane when `normal · p + distance` is above 0. The next node `0`
is the end: the place is in the hood when it is before the last plane, and not when it is
behind it. *Verified*: this gives the hood of the same 218 of 220 as the blocks, and for the
hood of the airport the same surface to 0.01%.

The codec cuts the tree at a height of 20 m, which is above all streets. From 10 m up the
ground of Sierra Point is the same at every height.

## The roads

`saints-row-3-saves.roads` reads the lanes that the game's traffic drives by, as the codec of
Saints Row 2 does ([saints-row-2-packfiles.md](saints-row-2-packfiles.md), "The roads"). They
are in the section `0x2236` of the zone `sr3_city~fawld`, in the container `awld_compact` of
`sr3_city_0.vpp_pc`. *Found by looking for lists that hold together, 2026-12-29; no published
description was found.*

The section begins with 16 bytes for each of its lists: `u32` count, 0, `u32` where it
begins, 0. The first list is that of the lanes, the second that of the nodes. Two more have
the lanes that go on from a lane and that lead to it; the others are not read.

A node is three `f32`: x, height, z. A lane has 64 bytes:

| Offset | Type | Meaning |
|---|---|---|
| 0x00, 0x02 | `u16` | the node it comes from and the one it leads to |
| 0x04 | 3 × `f32` | where it begins to bend |
| 0x10 | 3 × `f32` | where it is straight again |
| 0x1C | `u32` | flags |
| 0x24 | 6 × `i16` | the box around it, in 16ths of a metre from its beginning |
| 0x34, 0x36 | `u16` | the lane that goes on and the one that leads to it. From the count of lanes on, it is a place in the third or the fourth list instead, with a count and as many lanes |
| 0x3A, 0x3C | `u16` | the lane beside it, on the one side and on the other. `0xFFFF` for none |

It runs straight from its node to where it bends, and straight again to the next one. How it
bends is not read: it is drawn as a curve that leaves and comes in the directions of the
straight parts.

| Flag | What it is | On the map |
|---|---|---|
| 0x10 | highways and bridges | highway |
| 0x400 alone | streets with traffic | street |
| 0x8, 0x100, 0x8000 | taxiways and yards, small ways, alleys | lane |
| 0x1000000 | the power plant of Burns Hill and the island in the south-east | as the others |
| 0x40000, 0x10000 | boats, a circle over the water | left out |

Small ways lead on over the water to boats and rafts, at height 0. Those are left out.

*Verified*: of 12,209 lanes that go on from another one 12,205 begin at the node where that one
ends; 4,542 lanes have one of the other direction beside them, 6 metres away; the lanes lie in
the streets of the map. *Inferred from where the lanes lie:* what each flag means.

## The texts

`.le_strings` is the string table of Saints Row 2 with other widths and another byte order:

| Offset | Meaning |
|---|---|
| `0x0` | `u32` `0xA84C7F73` |
| `0x4` | `u16` version, `1` |
| `0x6` | `u16` number of buckets |
| `0x8` | `u32` number of texts |
| `0xC` | for each bucket the number of its texts and the place of their list, `u64` each |
| after them | the lists: the place of each text, `u64` |

A text is the `u32` hash of its id, then UTF-16 up to a zero, all little-endian. The bucket
is the hash modulo their number. *Observed on the 21 English files of `misc.vpp_pc`.* The
original game has `u32` in the buckets and lists by the layout of Saints Row 2, as *observed* in its
`hud_us.le_strings`. The codec tells the two apart by the first list, which begins where the buckets
end.

## The picture and the world

No file that was read says what the picture of the map lies over, so this is measured. The
borders of the blocks run along the streets. Laid over the picture, they have to follow its
streets, and this fixes the scale and the place:

| Fit | Left, top | Right, bottom |
|---|---|---|
| all blocks, one scale | 2845.2, -2971.8 | -2603.9, 2477.3 |
| one half of the blocks | 2844.1, -2971.5 | -2603.8, 2476.4 |
| the other half | 2847.0, -2972.0 | -2603.0, 2478.0 |

x runs from east to west, as in Saints Row 2. A pixel is 2.66 m, and the fits agree within
3 m. *Verified on what was not used for it*: of the 471 items with a place 467 are on land in
the picture. The other 4 are three stunt jumps and a barnstorming, which can be over water.

## Open questions

1. The game's own numbers for the corners of the picture.
2. The models of the original game, for the city from above: its containers are packed as one stream each, which only the
   map reads so far.
