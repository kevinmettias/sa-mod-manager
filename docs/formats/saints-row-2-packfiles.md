# Saints Row 2 PC packfiles, the pause-map texture and the CD file

The facts the Saints Row 2 codecs (`crates/sa-mod-manager-volition-codecs`) rely on.
Every fact carries its confidence and source. **Observed** means measured
read-only on the owner's Steam install on 2026-12-15, across all 18 `.vpp_pc`
archives in the game folder and the `full` environment. Nothing from the game is
committed (OD3); tests build synthetic files in these real layouts.

Companion page: [saints-row-2-save.md](saints-row-2-save.md) (the save file).

## Where the files are

- The 18 archives (`anims`, `audio`, `chunks1`–`chunks4`, `city_load`, `common`,
  `cutscenes`, `hmaps`, `meshes`, `music1`–`music4`, `patch`, `pegs`,
  `textures`) are in the game folder itself. There is no `packfiles\pc`
  folder. *Observed.*
- In a managed profile the game runs from the profile's environment,
  `<game>\.sa-mod-manager\deployments\<profile>\root`; that tree, not the Steam
  folder, holds the effective files. *Manager layout.*
- Effective-file precedence, highest first:
  1. a loose file under `Mods\`, which Juiced loads when `loose.txt` is
     present. *Documented (Juiced 9.3 loose-file loading); in-game effect of a
     file at the `Mods\` top level not yet confirmed.*
  2. `patch.vpp_pc`. *Documented (Gentlemen of the Row installs by replacing
     it).*
  3. the base archives. *Observed.*
- `cds_sr2_city.cts` on this install. *Observed.*
  - Steam folder (vanilla): only in `common.vpp_pc`, 12,437 bytes.
  - `full` environment: in `common.vpp_pc` (12,437 bytes), in Gentlemen of the
    Row's `patch.vpp_pc` (12,436 bytes, the moved CDs), and loose as
    `Mods\cds_sr2_city.cts` (sha256 `fd321f9e…`, GotR's `cd_locations_original`
    file). The effective file there is the loose one.

## `.vpp_pc` version 4

All values are little-endian `u32`.

| Offset | Meaning | Confidence |
|---|---|---|
| `0x000` | magic `0x51890ACE` (bytes `CE 0A 89 51`) | observed, all 18 |
| `0x004` | version, `4` | observed, all 18 |
| `0x14C` | flags; `0` and `2` seen | values observed; meaning inferred (`2` = condensed) |
| `0x154` | entry count | observed: index size = count × 28 in all 18 |
| `0x158` | archive size | observed: equals the file size in all 18 |
| `0x15C` | index size in bytes | observed |
| `0x160` | names size in bytes | observed |
| `0x164` | extensions size in bytes | observed |
| `0x168` | data size in bytes | observed |
| `0x16C` | compressed data size; `0xFFFFFFFF` when not compressed | `0xFFFFFFFF` in all 18 observed; meaning inferred |

Sections: the index starts at `0x800`. Names, extensions and data follow, and
each starts at the next multiple of `0x800` after the section before it. The
data start plus the data size, or that size rounded up to `0x800`, equals the
file size in all 18. *Observed.*

An index entry is 28 bytes, seven `u32`s:

1. name offset into the names section;
2. extension offset into the extensions section;
3. `0`;
4. data offset from the data start;
5. size;
6. compressed size (`0xFFFFFFFF`);
7. `0`.

*Observed on the `ui_map_world_city` and `pause_map` entries. Fields 3 and 7
are inferred to be runtime-only.*

Names and extensions are NUL-terminated ASCII, stored apart: an entry is
`ui_map_world_city` plus `peg_pc`. *Observed.*

No compressed archive was seen. Compressed entries are undocumented here.

## The pause-map texture

- The world pause map is `ui_map_world_city`, in two parts. *Observed.*
  - header `ui_map_world_city.peg_pc`, 94 bytes, in `pegs.vpp_pc`;
  - pixel data `ui_map_world_city.g_peg_pc`, 2,097,152 bytes, in
    `chunks4.vpp_pc`.
- The header (`.peg_pc`):

  | Offset | Value | Meaning | Confidence |
  |---|---|---|---|
  | `0x00` | `GEKV` | magic | observed |
  | `0x04` | `10` (`u32`) | version | observed |
  | `0x08` | `0x5E` | header size | observed (= 94) |
  | `0x0C` | `0x200000` | data size | observed (= the `.g_peg_pc` size) |
  | `0x10` | `1` (`u16`) | bitmap count | inferred |
  | `0x18` | `0` (`u32`) | this bitmap's offset in the data | inferred |
  | `0x1C` | `2048` (`u16`) | width | inferred |
  | `0x1E` | `2048` (`u16`) | height | inferred |
  | `0x20` | `400` (`u16`) | pixel format, DXT1 | inferred |
  | `0x48` | `ui_map_world_city.tga` | source name, NUL-terminated | observed |

  The inferred rows agree with each other: 2048 × 2048 pixels at DXT1's half a
  byte per pixel is exactly 2,097,152 bytes, and the data starts with 8-byte
  colour-endpoint blocks. Confirm the field layout against a second source
  (Gibbed's Saints Row 2 tools or SR2-Decomp) before relying on it beyond this
  texture.
- The world-to-map transform is not in `pause_map.lua`, which only sets UI
  properties. *Observed (script read).* The engine holds it:

## The marks of the map

The marks are pictures on the sheets of the game's menus. *Observed on 2026-12-27.*

- `bitmap_sheets.xtbl` says where each picture is. A `<BitmapSheets>` has the
  `<Name>` of its sheet and a list of `<Properties>`, each with `<Name>`,
  `<StartX>`, `<StartY>`, `<ImageWidth>` and `<ImageHeight>` in pixels.
- `interface-backend.peg_pc` and `interface-backend.g_peg_pc` hold the sheets. The
  header is that of the pause-map texture with a count above 1:

  | Offset | Type | Meaning |
  |---|---|---|
  | `0x10` | `u16` | number of textures |
  | `0x18` | `0x30` bytes each | the records: `u32` offset of the pixels, `u16` width, `u16` height, `u16` pixel format |
  | after the records | NUL-terminated | the source names, in the order of the records |

- Pixel formats: 400 DXT1, 401 DXT3, 402 DXT5, 407 four plain bytes, blue first.
  *Observed: with them the pictures are clean.*
- 145 pictures begin with `map_`, from 8 to 46 pixels a side. `map_start_*` is where
  something begins: a mission with the sign of its gang, an activity with its own.
  `map_store_*` is a shop, `map_other_*` another place and `map_blip` the player. A
  name with `_glow` is only the light around a mark. The larger `ui_hud_act_ico_*`
  show the activities without the frame of the mark, 52 to 100 pixels wide.
- The gang of a mission is the `<Team>` of its entry in `sr2_city_missions.xtbl`.
- The map marks no CDs, stunt jumps, secret areas or barnstorming spots.

## The world-to-map transform

*Verified: read from the executable, then checked against the texture.*

1. The world bounds are six floats at `0x88` of `sr2_city.city_pc`
   (`chunks3.vpp_pc`), minimum x y z then maximum x y z: x −2100 to 3420,
   z −2995 to 2405. The loader keeps the file's header at `[0xF7894C]`.
2. The map setup (`0x7706E0`) widens them by 144 in x (`0xE5CBB0`) and 121 in z
   (`0xE5CBA8`) on each side. It skips this only when `[0x2528B48]` is 1 and
   `[0x2528B49]` is 0, a multiplayer match: the first flag is set where
   `ui_multiplayer.peg` is loaded (`0x7F7702`) and cleared where it is unloaded
   (`0x7F78EC`). SR2-Decomp calls the same test "single player" in places; the
   code that writes the flag, and the check below, say otherwise.
3. The pause map draws the whole texture over the widened area, about its centre
   (`0x76FDE3`), and places a world point at (centre x − x, z − centre z)
   (`0x771490`). So x grows to the left and z grows downward.

With the 2048 × 2048 texture:

```text
column = (3564 − x) × 2048 / 5808
row    = (z + 3116) × 2048 / 5642
```

Check against the texture: 49 of the 50 CDs, all 50 tagging spots and 78 of the
80 stunt jumps land on a land pixel, while land is 26 % of the picture. Leaving
out step 2, or not mirroring x, or mirroring z, drops the CDs to 33, 28 and 29.
The one CD off the drawn land is `cds_sr2_city_47`, ten pixels from the docks at
height −5.2. The game's "docks wood creaks" sound points stand at the same spot,
so it lies on a jetty the picture leaves out.

## The city as a map

The pause-map texture has 2048 pixels for 5.8 kilometres, so a street is three
pixels wide on it. The codec `saints-row-2.city-shapes` draws the same map from the
model of the city, seen from above.

- The city is in 137 pairs of files, `sr2_chunkNNN.chunk_pc` and
  `sr2_chunkNNN.g_chunk_pc`, in `chunks1`–`chunks4`. Files with a longer name are
  variants of a part: what a mission changes in it, or rooms behind doors. They are
  not drawn. *Observed.*
- What the bytes mean is known from the
  [description of the format](https://gist.github.com/sevonj/250006853487afada89aff6b6ae574a3)
  by Moeyh Maeyhem (MIT licence), also in the
  [Volition documentation](https://saintsrowmods2.github.io/volition-docs/SR2/formats/chunks/g_chunk_pc).
  In short: a `.chunk_pc` begins with `0xBBCACA12`; it names its textures, says where
  each model stands and how it is turned, which textures a material has, which strips of
  triangles a model is made of, and how each object is called. The corners and their
  numbers are in the `.g_chunk_pc`. *All 137 pairs of the owner's install are read to
  their end that way, 2026-12-27.*
- The coordinates are those of the save and of the markers; the second one is the
  height. The sea lies at −6.5. *Measured: there the coast of the shapes meets that of
  the texture.*

What a triangle is on a map follows from words in the names of its texture and of its
object (`city/surface.rs`), and its colour from the texture of the pause map: streets
are black there, highways grey, the elevated railway yellow. Roofs take the colour that
the texture has at their place. A mod that brings another texture changes the colours
with it, and what it writes into the sea is not drawn. Where the model has nothing, the
texture shows.

Drawing it takes about four seconds, because close to a gigabyte is read. The result is
kept, as `keep` in
[`world-map.toml`](../package-authors.md) asks for. `source_identity` covers where each
file is, and the bytes only of those that lie loose over the archives.

### The city as it stands

The codec `saints-row-2.world` hands over the same files for the view from above, with
their textures. *Found by looking at the owner's files, 2026-12-28, and by whether the
picture is right.*

- A list of corners in a `.chunk_pc` begins with two bytes: how many directions a corner
  has, two bytes each, and how many places on textures, four bytes each. A corner is then
  its place (12 bytes), the directions, and the places on textures as two `i16`, 1,024 to a
  whole texture. *All eight kinds of corners of `sr2_chunk042` are exactly as long.*
- A material begins with the number of the program that draws it (`u32`). `0x78F63991` and
  `0x42FDA394` draw stones, tiles and shingles: there the fourth number of a pixel says how
  much it shines. In all others it says how solid it is. DXT1 can have holes too, but means
  them only with `0x928F190B` (leaves), `0x599F1C05` (stains), `0x1EFD0A0B` (stickers) and
  `0xEDFAB65B` (glass), and on fences, wires and litter.
- The textures of a part are in `sr2_chunkNNN.peg_pc`, with the pixels in `.g_peg_pc`, or
  in `sr2_alwaysload_user` and `always_loaded`, which all parts share. A record there has
  the number of its bytes at 28, in all its sizes together.
- Ponds have the picture of ripples as their first texture. The codec gives them the colour
  of water.
- The trees of the streets are not in these files, so they are not shown.

It holds 224,000 objects. Their numbers are turned around for the map: its first one grows
to the right, the second to the top.

## The roads

`saints-row-2.roads` reads the lanes that the game's traffic drives by. They are in
`sr2_city.city_pc` as one block that starts with its size (u32); every place in the block
counts from after that number. *Found by looking for lists that hold together, 2026-12-27;
no published description was found.*

| Part | Size | What is read |
|---|---|---|
| header | 0x88 bytes | pairs of a number and a place (u32 each) after a first u32: lanes, points, bends towards a point, bends away from a point, next lanes, and lists that are not read |
| points | 12 bytes each | x, height and z (f32) |
| bends | 12 bytes each, two lists | the same, for the two places that bend a piece of a curve |
| lanes | 60 bytes each | below |
| next lanes | 2 bytes each | the number of a lane |

A lane has

| At | What |
|---|---|
| 0, 4, 8 | u32, i32, i32: where its points, its bends towards and its bends away start in their lists, in bytes. The second is one bend early, so that it has the number of the point |
| 12 | u32: how many points it has, two to five |
| 16 | u32: flags |
| 20 | f32: its length |
| 44, 48 | u8, u16: how many lanes go on where it ends, and the first of them in the list |
| 56 | u16: the lane beside it, 0xFFFF for none |

Between two points a lane is a cubic Bézier curve: point, bend away from it, bend towards
the next, next point. It is driven from its first point to its last.

| Flag | What it is | On the map |
|---|---|---|
| 0x10 | highways and bridges | highway |
| 0x400 | streets with traffic | street |
| 0x8, 0x100, 0x1000, 0x8000 | small streets, small ways, driveways, alleys | lane |
| none | the way out of a driveway | lane |
| 0x2000 | the pit lane of the race track | left out |
| 0x20000, 0x200000 | circles of aircraft, the runway | left out |
| 0x40000 | boats | left out |
| 0x400000 | inside of buildings and caves | left out |

Some ways with 0x100 are for boats too: through the canal and the flooded tunnels, and to
the landing stages. They lie 1.5 above the sea, at −5, and are left out when one of their
points does.

A map wants one line for a street and not one for each lane. Lanes that follow each other
meet at a crossing. So do the ends of lanes beside each other that are less than 10 metres
apart, except for opposite lanes of a highway: nobody turns from one carriageway to the
other. All lanes between the same two crossings then make one road along their middle, unless
they are more than 25 metres apart there.

*Measured on the owner's install:* of 14,038 lanes, 17,546 of 17,726 next lanes start
within a metre of the end of the lane before; the curves are as long as the file says, half
of them to 0.003 %, all to 7 %; drawn over the map, the roads lie in the streets of the
model. *Inferred from where the lanes lie:* what each flag means.

The files say nothing about speed. `[routes] speeds` in `world-map.toml` is assumed.

## The CD navpoints, `cds_sr2_city.cts`

Text with CRLF line ends. Each entry looks like this. *Observed.*

```text
$Navpoint:	"cds_sr2_city_01"
$Type:		"ground"
$Pos:			<1552.621948 27.145729 -981.173645>
$Orient:		[I]
```

- The original-locations file has 50 navpoints, `cds_sr2_city_01` …
  `cds_sr2_city_50`. *Observed.*
- `$Pos` is `<x y z>`, and `y` is height. Across the 50 CDs, `y` runs from −9.8
  to 113.2, while `x` runs from −1648 to 2219 and `z` from −2262 to 1752. The map
  plane is x/z. *Inferred from those ranges.*

## Where the other checklist items stand

The same `.cts` text form, all in `common.vpp_pc`. The entry name is the
checklist id. *Observed.*

| Items | Codec | File | Entry line | Entries |
|---|---|---|---|---|
| CDs | `saints-row-2.cds-positions` | `cds_sr2_city.cts` | `$Navpoint:` | 50 |
| Tagging spots | `saints-row-2.tag-positions` | `tagging_spots.cts` | `$Tagging Spot:` | 50 |
| Stunt jumps | `saints-row-2.stunt-jump-positions` | `stunt_jumps.cts` | `$Navpoint:` | 80 |
| Secret areas | `saints-row-2.secret-area-positions` | `exploration.cts` | `$Navpoint:` | 32 |
| Barnstorming | `saints-row-2.barnstorming-positions` | `barnstorming.cts` | `$Navpoint:` | 35 |
| Items that come back | `saints-row-2.pickup-positions` | `ultor_base.cts` | `$Navpoint:` | 3 |

An `$Item:` in these files has an `$Item type:`, and `$Respawn: true` with a delay in milliseconds when it comes back.
Of the files that `sr2_city.cts` includes only `ultor_base.cts` has such items: three pimp canes, with delays of
211,800 to 243,900. The others with items belong to missions, strongholds and the zombie game. *Observed: all 168
items of the owner's `common.vpp_pc`.*

The codecs answer with the entry names, and the map matches them to the checklist
ids. An entry a mod adds or leaves out therefore does not move the others.

Things to do are marked where they start. A table names the start point of each
entry, which is a `$Navpoint` in a `.cts` file. All of it is in `common.vpp_pc`.
*Observed; every stock entry resolves.*

| Items | Codec | Table: row, start point | Navpoints |
|---|---|---|---|
| Missions, strongholds | `saints-row-2.mission-positions` | `sr2_city_missions.xtbl`: `Mission`, `StartNav` | `mission_start_sr2_city.cts`, `sr2_city.cts` |
| Activities | `saints-row-2.activity-positions` | none: `activity_start_sr2_city_` and the activity's name | `activity_start_sr2_city.cts` |
| Hitman lists | `saints-row-2.hitman-positions` | `hitman_sr2_city.xtbl`: `Hitman`, `Start_Location` | `hitman_sr2_city.cts` |
| Chop shops | `saints-row-2.chop-shop-positions` | `sr2_city_chop_diversion.xtbl`: `Chop_Shop`, `Start_Location` | `sr2_city.cts` |
| Races | `saints-row-2.race-positions` | `racing_sr2_city.xtbl`: `Racing`, `Start_Location` | `diversion_start_sr2_city.cts` |
| Cribs | `saints-row-2.crib-positions` | `cribs.xtbl`: `Cribs`, `CribIcon` | `cribs_sr2_city.cts` |
| Stores | `saints-row-2.store-positions` | `shops_sr2_city.xtbl`: `Shop`, `Ownership_Trigger` | `shops_sr2_city.cts` |

A store goes by its start point, not by its `Name`, which has spaces: `shops_sr2_city_$AP_liq_own`
is `AP_liq_own`.

A stunt jump has no landing in the files: its trigger is a box around the ramp, and
`stunt_jumping_diversion.xtbl` holds only what distance, height and turns pay.

**Places in the city** (`saints-row-2.city-place-positions`) are what no checklist has. A `$Trigger` says with
`$Trigger action` what it does and with `$Start nav` where. *Observed in all 69 files that `sr2_city.cts` includes:*

| Kind | How it is told | File | Stock |
|---|---|---|---|
| `forgive-and-forget` | action `forgive and forget` | `apartments`, `docks`, `museum`, `saintsrow`, `suburbs` | 5 |
| `train-station` | action `train station` | `train_stations` | 7, none with GOTR |
| `audio-kiosk` | action `audio kiosk` | `julius_kiosk` | 7 |
| `way-in` | action `warp` with a `+UseMessage` that ends with `_ENTER`; the other end has `_EXIT` | `airport`, `highend`, `hotels`, `redlight`, `saintsrow`, `university` | 8 |
| `hospital`, `police-station` | a `$Respawn` with `+Death` or `+Busted`; the one at the nuclear plant is no hospital | `player_respawns` | 3, 3 |
| `casino` | the sound of its lobby, `amb_hotels_casino_lobby_muzak` | `amb_hotels` | 1 |

The names and what they are for are those of the game's texts: `USE_TRIGGER_UGMALL_ENTER` is "enter the Ultor Depot shopping
mall", `USE_TRIGGER_ULTORBASE_ENTER` "enter The Pyramid", `USE_TRIGGER_HE_CRIB_ENTER` "take the elevator up". The points
`sr2_city_blackjack`, `_roulette_01`, `_slots_01` and `_video_poker_01` in Encanto and `diversion_start_sr2_city_blackjack_02`
belong to no trigger, and GOTR leaves the last one out while it changes the bets of blackjack; they are not used.

**Diversions** (`saints-row-2.diversion-positions`) can be begun anywhere, so they are
marked where the game itself puts what they need. An id comes once for each place, the
best first.

| Diversion | Places | Files | Stock | With GOTR |
|---|---|---|---|---|
| `ambulance`, `fire-truck`, `taxi`, `tow-truck` | parked vehicles of that kind | `parking_spots.cts` | 0, 2, 2, 0 | 1, 5, 2, 0 |
| `ho-ing` | every `Start_Navpoint` of a `Location` | `whoring.xtbl`, `hoing.cts` | 11 | 4 |
| `flashing` | `Front_Door_Trigger` of the shops whose `Chain` is a `Store` that sells `flasher coat` | `customization_stores.xtbl`, `shops_sr2_city.xtbl`, `shops_sr2_city.cts` | 1 | 1 |
| `drive-by`, `streaking` | none: they need nothing that has a place | | 0 | 0 |

A parking spot looks like this, and a `$Navpoint` of the same name has its `$Pos`:

```
$Parking:       "parking_spots_$parking_1"
$Dimensions:    6.00 2.50
$Spawn Chance:  78
+Force vehicle: "truck_2dr_fire01"
```

- 297 of the 1,479 spots have `+Force vehicle`; the others get any car. *Observed.*
- The game parks a car when a random number modulo 100 is below `$Spawn Chance`. It does
  that near the player only, and parks about six cars at a time. *Read in the program.*
- Spots of one vehicle up to 50 m apart count as one place. A place is kept when the
  chance that at least one car is there is 90% or more, and is marked at the spot nearest
  to its middle. In the stock game this leaves out the only two spots for an ambulance (8%
  each) and three single ones for a fire truck (51, 73 and 84%). *The limits are ours.*
- GOTR sets every chance to 100. Because of the six cars, one of its places with many
  other spots around may still be empty now and then.
- No spot has a tow truck: it only comes by in the traffic (`spawn_info_categories.xtbl`).

What Gentlemen of the Row adds (`dlc04`, `dlc05`, `atv_mall`, three cribs) has a
place only while the mod's files are in the game folder.

**Territories** (`saints-row-2.territory-positions`). `sr2_city.city_pc` in
`chunks3.vpp_pc` holds the border of every hood of `neighborhoods.xtbl`:

| Type | Meaning |
|---|---|
| u32 | length of the name with the zero that ends it |
| text | the hood's name, then a zero and zeros up to a multiple of 4 bytes in the file |
| u32 | number of corners |
| 3 × f32 each | x, a height that is the same for the whole border, z |

*Verified: the 45 territories of the checklist all have such a record, and their
middles lie inside the city.* The map marks the middle of the area or, for a hood that
bends around its own middle (Stoughton), the middle of its widest stretch on the line
along x through it.

### Hoods as areas

The game cuts the city into hoods and finds the one a point is in with
`district_index_at_point` (`0x4B19F0`), which tests the volume of each hood. The
pause map shows the hood under the cursor by its `DisplayName` in
`neighborhoods.xtbl`, looked up in `static_US.le_strings`, and the larger district
beside it (`pause_map_cursor_update` in `pause_map.lua`). The codec
`saints-row-2.areas` answers with those hood names and the borders above.

- **Each hood names its district** in `<District>`, by the name of a row of `districts.xtbl`,
  whose `DisplayName` is looked up in the same way: "Downtown", "Red Light", "Hotels &
  Marina". 22 of them have a hood on the map. The four hoods under the streets are in one of
  their own, "Underground". A mod that changes the table changes the map.
- 53 borders belong to 52 hoods that have a name; the one more is the sea, whose
  `DisplayName`, `HOOD_NONE`, is an empty text. The rows of the table without a
  border are left over from the first game and from cut hoods.
- **The height of a border is the floor of the volume.** After the corners the file
  has as many normals (3 × f32), a u32 count and that many u32 corner numbers of
  triangles, a u32 number of planes, a u32 number of nodes, two u32 zeros, the planes
  (4 × f32: normal and distance) and the nodes (3 × u16) of the tree that
  `bsp_point_in_volume` (`0xBFD510`) walks. Two planes of each tree are level: the
  floor, at the height of the border, and the ceiling, 200 above it or, for the four
  under the streets, 100 to 104.
- **Four parts lie under the streets**, with floors between -122 and -101: Stilwater
  Caverns, Rounds Square Shopping Center, Old Stilwater, and the lower part of The
  Pyramid. Every other floor is at -50 or above. Where one hood lies above another,
  the lower volume ends within 0.2 m of the upper floor, except in thin slivers at a
  few edges.
- The map is flat, so the codec leaves those four outlines out and puts a box of
  2 × 2 metres with the hood's name around each checklist item that is in one of
  them, and around the marker of the hood's own territory. A place is in the hood with
  the highest floor that is not above it.

*Verified against the game's own trees, on the stock files and on Gentlemen of the
Row's:* for every start point and collectible of the checklist the rule gives the same
hood. Three places are the exception, where the game's volume ends and the rule still
names the hood above or below: the top of the Phillips tower, one barnstorming stunt
high in the air (both Mission Beach) and one CD just under a floor.
The items outside every hood have no area: the six races on the water, seven secret
areas, four barnstorming stunts and a few CDs, two with the stock files and eight with
Gentlemen of the Row's, which also has a crib on a yacht.

### Hoods as gang territory

`saints-row-2.territory-areas` gives the same borders by the hoods' own names, which are the ids of the checklist's
territories. The four parts under the streets are left out. `owner` in the hood's record of the save is the number of
the team that has it.

## The string tables, `.le_strings`

*Verified on `static_US.le_strings` in `patch.vpp_pc`: all 12,309 entries sit in
the bucket their hash selects, and every mission, stronghold and hood name
resolves.*

| Offset | Type | Meaning |
|---|---|---|
| `0x0` | u32 | magic `0xA84C7F73` |
| `0x4` | u16 | version, `1` |
| `0x6` | u16 | bucket count |
| `0x8` | u32 | string count |
| `0xC` | 8 bytes per bucket | u32 entry count, u32 offset of its list of u32 string offsets |

A string is its key hash as a **big-endian** u32, then UTF-16 **big-endian** text
ended by a zero character. The key hash is the CRC-32 of the lower-case string
id described in [saints-row-2-save.md](saints-row-2-save.md#progress); the bucket
is that hash modulo the bucket count.

## Open questions

1. The meaning of flag `2` and of index fields 3 and 7.
2. Whether any shipped or mod archive is compressed, and its layout if so.
