# Save layouts, raw view, completion and world maps

The manager reads a game's saves and shows four things from them: every known
field (some can be edited), the raw bytes coloured by field, a checklist of what
is left for a true 100%, and a map of the items still missing. The engines
know no game. Each game describes itself in data files in its package.

This page says what works, how the data files are written, what was decided and
what is left. The work was done in steps M5 to M24 between 2026-12-14 and
2026-12-25; their text and the audits are in this file's git history.

Authority: [`xvpe-migration-plan.md`](xvpe-migration-plan.md) owns the order of
phases, and the XVPE program README §5c owns the contract families (MM-D23 to
MM-D26). If this page disagrees with §5c about a family, §5c wins. The facts about
each format, with their evidence, are in [`docs/formats/`](../formats/).

## What the owner asked for (2026-12-14)

- A save viewer and editor for every supported game.
- A raw view of the save with the bytes of each field highlighted.
- A true 100% checklist: every unique piece of content, and success at it, beside
  the game's own percentage.
- An interactive map in the style of IGN's, at high resolution, for GTA San
  Andreas, Saints Row 2, GTA IV and GTA V, synced from the save so that nothing is
  ticked off by hand.
- All of it modular: a game can be added or updated without the manager, and the
  manager without the games.

## What works

| Game | Fields that can be edited | Checklist | Map |
|---|---|---|---|
| GTA San Andreas | money, and everything in the built-in editor | 25 categories, 600 items; the 187 points of the game's own percentage are all listed, and the 33 gold medals of the schools and the triathlon besides | 1536 × 1536, 590 of the 600 items; the rest have no place of their own |
| Saints Row 2 | cash, respect, style, clock, weapons and ammunition, abilities, stores, homies, unlocks, and the records of tags, stunts, races, hitman lists, chop shops and cribs | 16 categories, 706 items; diversion levels come from `profile.dat` beside the save | 2048 × 2048, 630 items; the 76 diversion levels have no place, and 7 items of Gentlemen of the Row have one only while its files are in the game folder |
| GTA IV | money, displayed money, health, armor and their maximums, the rounds of each weapon the player has, the hour of the day, how much each friend likes the player and thinks of him, vigilante levels | 15 categories, 504 items for the base game; 11 and 188 for The Lost and Damned; 11 and 219 for The Ballad of Gay Tony; the items that count for the game are complete exactly when it says 100% | 6144 × 6144; 481, 186 and 218 of those items |
| GTA V (Legacy and Enhanced) | for each of the three characters: cash, special ability, the seven skills, armour; and the records of missions, strangers, medals, collectibles, hobbies and random events | 30 categories, 859 items in the Enhanced save and 852 in the Legacy one, gold medals and extra content included | 2048 × 3072; the places come from the user's own `map.toml` (OD3), which can hold all but about 40 items |
| Saints Row: The Third | cash | 3 categories, 168 items | 2048 × 2048, no transform and no markers |

Except for GTA V, the marker counts are items whose place the installed game's files give.
Work to do is placed where it starts, a territory in its middle.

In the app these are the Saves, Completion and Map tabs. The checklist can be listed by
category, by district, or from where the player saved outwards, and shows what changed
since the save before. A tick on an item, or "Mark done in the save" on a marker's card,
is collected in a bar at the top; "Write to the save" writes all of them at once. Without
a file, `saves patch` and `saves mark` change the save the active profile goes on from. A field that holds a checklist
item is listed by the item's name (`Races: Motorcycle race`), which the search finds, in
the app and in `saves layout`. A right-click on an item in the checklist, or "Find in
save" on a marker's card, opens the save editor on that item's record. On the command line:

| Command | Does |
|---|---|
| `packages` | lists the loaded packages, where each came from and what it holds |
| `packages validate`, `install`, `remove` | checks a package, installs it for this user, takes it away again |
| `saves layout <save>` | prints every field, region, checksum and unmapped range |
| `saves raw <save> [--diff <other>] [--html <file>]` | raw view, comparison of two saves, self-contained HTML |
| `saves mark [<save>] --done <category>[:<item>] --not-done …` | makes checklist items done or not done in the save |
| `saves inspect`, `saves get`, `saves patch` | summary, one field, edit with a verified backup; see `route` below for the games they serve |
| `progress [<save>]` | the checklist; `--json` also names the items that cannot be marked, and why |
| `map [<save>] [--marker <package>:<category>:<item>] [--open]` | markers and their states; `--open` shows the save and the marker in the app |
| `ui [game-root] --screenshot <file.png> --tab <name>` | draws a tab off the screen, to check the interface |

## How it is built

### Where things live

| Path | Holds |
|---|---|
| `packages/<id>/` | one game: `package.toml`, its data files, codec modules and synthetic fixtures |
| `src/capabilities/package_store*` | finds, checks and loads packages |
| `src/capabilities/save_layout*` | interprets a save with its layout data and produces the **annotated layout** that everything else reads |
| `src/capabilities/raw_view*` | rows, colours, search, comparison and HTML |
| `src/capabilities/progress*` | the checklist engine |
| `src/capabilities/world_map*` | map data, transform, markers, calibration, save watcher |
| `src/workspace/saves/default_save.rs` | the one rule for which save is read when none is named |
| `src/adapter_codecs.rs`, `crates/sa-mod-manager-plugin-host` | run codec modules in a WebAssembly sandbox with fuel and memory limits |
| `crates/package-modules/<package>`, with the format crates it links | the source of a package's codecs: archives, textures, encrypted saves, positions |
| `src/ui/san_andreas_mod_ui/`, `src/ui/views/` | the three tabs; they call `src/capabilities` |

`tests/architecture.rs` enforces the boundaries: the engines name no game and reach
codecs only through the registry, every official codec is sandboxed WebAssembly,
each package's module is built from its own source and names no other package, and
no module contains a home folder path.

All packages ship the same codec module, so a change to one game's codec changes
the module of every game. The guest crate's `README.md` has the build and copy
commands.

### Packages

```toml
id = "saints-row-2"
version = "0.1.0"
contract = "1.0-draft"
adapter = "saints-row-2"
capabilities = ["save-layout", "progress", "world-map", "codecs", "launch"]   # shortened
compiled_adapter = true
depends = ["volition-vpp >= 0.1.0"]
```

- `capabilities` names exactly the data files present. A file without its name
  here, or a name without its file, is refused.
- `depends` names shared packages. A game package never refers to another game's.
- A package written for a newer contract than the program's is refused as skew. An
  unknown key in the three files described below is refused.
- Packages are searched in this order, and the first one with an id wins: the
  folders in the `package_roots` setting (or `SA_MOD_MANAGER_PACKAGE_ROOTS`),
  `%APPDATA%\sa-mod-manager\packages`, then `packages` beside the executable. A
  build that runs from `target/<profile>/` with no root configured uses the
  repository's `packages/`.

`codecs.toml` declares the package's modules. A `[[builtin]]` entry has `module`,
`contract`, `capabilities` and either one `id` or a family, `namespace` and
`suffix`, such as every `gta-sa.…-positions`. The capabilities are `item_names`,
`source_identity`, `map_image`, `marker_positions`, `decrypt_save` and `encrypt_save`.

### Save layouts (`save-layout.toml`)

```toml
[[format]]
id = "bbsave"
match = { name_glob = "*.bbsave", size = 240472 }   # either or both
endian = "little"
struct_size = 0x3AC00            # optional: bytes past the end of the file read as zero
route = true                     # optional, see below
decode = "gta-v.save"            # optional: a codec that decodes the file first
encode = "gta-v.save"            # optional: and one that encodes it again, so that fields can take `edit`

[[format.anchor]]                # optional: for formats framed by markers
id = "block"
marker = "BLOCK"
position = "after"               # or "before"

[format.checksum]                # optional
algorithm = "crc32"              # with the four keys below; or "sum32" without them
polynomial = 0xEDB88320
reflected = true
init = 0
xor_out = 0
store = { at = 0x0, type = "u32" }
covers = { from = 0x4, to = "struct_end" }   # or an offset, "file_end" or "store"

[[format.field]]
path = "player.cash"
at = 0xB4
type = "i32"
scale = 0.01
unit = "USD"
category = "player"
description = "Cash, stored in cents."
confidence = "verified"          # verified, documented, inferred or unknown
source = "docs/formats/saints-row-2-save.md"
edit = { min = -2000000000, max = 2000000000 }   # leave out for read-only
in_file_name = false             # true: an edit also renames the file

[[format.array]]
path = "collectibles.cds"
at = 0x1DC
count = { field = "collectibles.cds_found" }
stride = 4
element = { type = "u32", category = "collectible" }

[[format.region]]                # a named range whose fields are not mapped yet
path = "section.16.world_objects"
from = 0x39B88
to = 0x39C75
```

- **Types:** `u8 u16 u32 i8 i16 i32 f32 bool8 bits ascii utf16le bytes`. `bytes`
  and `bits` need `length`; `bits` takes `bit_offset` and `bit_count`. Text without
  a `length` ends at its first zero.
- **`at`:** an offset, `{ from_end = N }`, or
  `{ anchor = "block", index = 1, plus = 0x90a, add = [ { field = "…", mul = 1 } ] }`.
  `index` picks an occurrence of the marker. Each `add` term adds the value of an
  earlier integer field, for data that follows a block of varying size.
- **`count`:** a number, `{ field = "…", divisor = N }`, or
  `{ until_next = true, trailing = N, divisor = M }` for an array that runs to the
  next marker.
- **`element`:** one scalar with the same keys as a field, or
  `{ fields = [ … ] }` for a record; the offsets inside it count from its start.
- **`when = { field, equals }`:** the field or array is only in saves whose earlier
  integer field holds the value, such as a game and its episodes that share one
  format. Other saves are read without it.
- **`route`:** `true` sends `saves inspect`, `get` and `patch` through this layout.
  Without it those commands use the package's save plugin, which only GTA San
  Andreas has. Every other package sets it. `saves layout`, `saves raw`, the
  checklist, the map and the app work without it.
- **`decode`, `encode`:** the codecs that turn the file into the bytes the layout
  describes, and back. `encode` gets those bytes with the values changed in place and
  returns the finished file, with any checksum inside it made new. Without `encode` a
  decoded format is read-only, and a layout that puts `edit` on a field is refused.
- **`edit`** takes the bounds of the stored number. A `bits` field can take it too; the
  other bits of its bytes stay as they are.
- An edit that finishes or undoes checklist items also moves the save's own total of
  them, the category's `verify_count`, by as many, unless the edit sets the total too.
- An edit is refused for a field whose confidence is `inferred` or `unknown`. An
  accepted one is backed up, written with a new checksum, read again and verified.

### Checklists (`progress.toml`)

```toml
[game_percent]
field = "progress.percent_complete"

[[category]]
id = "cds"
name = "CDs"
state = { verify_count = "collectibles.cds_found" }
item = [
    { id = "cds_sr2_city_01", name = "CD 01", state = { array = "collectibles.cds", contains = 0xF0E66C41 } },
]

[[category]]
id = "tags"
name = "Tags"
items = { count = 100, id_format = "tag-{:03}", name_format = "Tag {}" }
state = { array = "collectibles.tags" }
```

**`game_percent`** is one table, or an array of tables told apart by `when`; the
first that fits the save is used.

| Key | Meaning |
|---|---|
| `field` | where the game keeps its own figure |
| `total_field` | the figure is points out of this field's value, capped at 100% |
| `extract = "percent"` | takes the number before the `%` out of a text field; not with `total_field` |
| `when` | as for a category |

**Category keys**

| Key | Meaning |
|---|---|
| `id`, `name` | required; ids are unique |
| `item` | items listed by hand, each with `id`, `name`, and optionally `state` and `optional` |
| `items` | instead of `item`: `{ count, id_format, name_format }` with `{}`, `{:03}` or `{:3}` for the number, counted from 0, or `{n}` for the number counted from 1; or `{ from = "codec", codec, file, prefix }` to read the names from the installed game |
| `state` | the state of every item that has none of its own; each item needs one or the other |
| `weight` | weight in the percentage by category; 1 when left out |
| `when = { field, equals }` | the category is only for saves whose field holds the value, such as an episode that shares the base game's format |
| `companion = "profile.dat"` | the state is in this file beside the save, which needs a format of its own in the package's layout |
| `counts_toward_game_percent` | the done items of all such categories must add up to `game_percent.field`. If they cannot, those items are reported unknown |

`optional = true` on an item says that some installs do not have it, for example a
mission that a mod adds. It is left out of every total when the save has no record
of it. It needs a `where` state without `gone`.

**State forms.** A form gives each item done, missing or unknown.

| Form | An item is done when |
|---|---|
| `{ field = "path" }` | the value is not zero, false or empty |
| `{ array = "path", first = N, field = "sub" }` | the same for the array element in the item's place; `first` shifts the start and `field` reads inside a record |
| `{ field, exceeds = ["a", "b"] }` | the field is greater than the sum of the others |
| `{ array, where = { field = "key", equals = V }, field }` | the one element whose key holds `V` meets the condition. For the state of a whole category use `where.first = N`: its items hold consecutive numbers. No match, or several, is unknown |
| the same with `gone = true` | no element with that key meets the condition any more |
| `{ array, where = { field = "key", any = [V, W] }, field }` | any element whose key holds one of the values meets the condition; missing when none does. For an item that one of two records finishes, and for records the game writes only later |
| `{ array, where = { array = "keys", … } }` | as above, but the keys are in a second array, place for place; `where.field` and `field` can then be left out |
| `{ array, contains = V }` | the array holds `V` |
| `{ handles, first, into, generation, removed = { field, … } }` | the stored handle no longer names a live element of `into` |
| `{ count_field = "path" }` | the save holds only a number (see below) |

- One condition can replace "not zero": `equals`, `at_least`, or `bit` (0 to 63).
- `where.equals`, `where.any` and `contains` name one item, so they belong to an
  item's own state. `count_field`, `verify_count` and `where.first` belong to the
  category's.
- **`count_field`:** the save has only a number. With `in_order = true` the items have
  no more identity than their number ("Drug delivery 4"), so the first ones are done
  and the rest missing. Without it they are particular things that can be had in any
  order, such as seagulls: the category reports how many are done and how many
  missing, and says that it cannot tell which. A count of 0, or of every item,
  settles them all.
- **`verify_count`:** the save's own total for the category. If the states cannot
  add up to it, they are all reported unknown. If only one reading fits, it settles
  the items the save does not name.

The report gives done, missing and unknown per category, which always add up to its
total, a reason for what is unknown, the true percentage by item and by category, and
the game's own figure. A category that the game does not count says so in its name.
Where the weights are the game's own (GTA IV), such a category weighs 0: the
percentage by category then follows the game's, and the one by item covers everything.
In the app an item can be marked by hand only when the save leaves it unknown. A
category that has only a count ignores such marks. The app keeps them for each game in
`<game>/.sa-mod-manager/checklist-marks.json`; the command line does not read them.

**Marking items in the save.** `mark` says which fields the game would have written, so
that an item can be made done or not done. It stands on a category, or on an item, whose
own table then replaces the category's:

```toml
[[category]]
id = "races"
state = { array = "races.records", field = "won" }
mark = { with = [
    { sibling = "best_place", done = 1, undone = 0 },   # a field of the same record
    { field = "stats.races_won", add = 1 },             # goes up and down with the item, never below 0
    { field = "rewards.all_races", done = 1, undone = 0, all = true },   # once every item of the group is done
] }
```

| Key | Meaning |
|---|---|
| `done`, `undone` | the values of the item's own field, where they do not follow from its state |
| `with` | fields to write besides. Each names its target as `field`, as `sibling`, or as `array` with `where = { field, equals }` and `field`; and its value as `done` and `undone`, or as `add` |
| `all = true` | on a `with` entry: written when the last item of its group is done, taken back when one no longer is. A group is the items whose lists of such entries are the same |
| `list = { slots, count }` | the item is a value in a list: it is put in the first free slot, or taken out, and `count` follows |
| `needs = { field, equals, reason }` | the item can only be marked while the condition holds (`at_least` and `bit` work too); `reason` is shown |
| `never`, `never_undone` | why it cannot be marked, or not be taken back |

A field an item is read from needs `edit` in the layout, or a declared value here. A
category without `mark` can be marked when its own field says enough. Counts named by
`verify_count`, and the game's own points when the category counts toward them, move by
themselves. Of a whole category, the items that cannot be marked are left as they are and
named, with the reason. A top-level `mark_note = "…"` tells the user what marking does not bring, such
as the reward the game gives. After the write the save is read again, and nothing is stored unless every
marked item reads as asked and nothing known became unknown.

### Maps (`world-map.toml`)

```toml
[image]
source = { codec = "saints-row-2.peg-pc", name = "ui_map_world_city" }

[transform]
image_y_down = true
calibration = [                  # none, or at least two pairs
    { world = [3564.0, -3116.0], pixel = [0.0, 0.0] },
    { world = [-2244.0, 2526.0], pixel = [2048.0, 2048.0] },
]
# or: world_min = [-3000.0, -3000.0] and world_max = [3000.0, 3000.0]

[[layer]]
category = "cds"                 # a checklist category
position = { codec = "saints-row-2.cds-positions" }

[[layer]]
category = "activities"
shared = true                    # the place `crowd_ht` holds the items `crowd_ht-1`, `crowd_ht-2` and so on
position = { codec = "saints-row-2.activity-positions" }
```

- `[areas]` gives the names of the world's districts, and `[[player]]` where the player
  was when the game was saved; see below.
- The image source takes `grid = [columns, rows]` for a picture made of tiles, or
  `name` for a texture, not both. `source = { owner_file = true }` is for a game
  whose files hold no map: the user supplies the picture, as below.
- A map without a layer must say why in a top-level `no_markers = "…"`. A map with
  layers must not have it. The text is shown to the user.
- A transform needs bounds with a cited source, or calibration pairs that are not
  fitted to the markers. Without either the map shows the picture and lists the
  items, but places none.
- Positions join the checklist by item id when the game's files name the items, and
  otherwise by order. If the numbers then differ, no item is placed and the map
  says so.
- Items at the very same position are one place. The map shows one marker there with
  the number still missing, and the marker's card lists them all.
- Pictures and positions are read from the user's install when the map opens. They
  are never shipped or committed (OD3).
- A user can calibrate a map in the app. The pairs are stored in
  `<game>\.sa-mod-manager\cache\map\calibration.toml` and replace the package's
  once there are two. A marker placed again moves; pairs that cannot place the map
  are refused, and pairs placed on a picture of another size are not used.

**Districts and the player's place.**

```toml
[areas]
source = { codec = "gta-sa.areas" }

[[player]]
position = ["player.position.x", "player.position.y"]   # fields of the save
inside = { field = "enex.path[0]", position = { codec = "gta-sa.door-positions" } }

[[player]]                       # or: at the place of a checklist item
name = "The player"
item = { category = "cribs", array = "cribs.records", index = "player.nearest_crib" }
```

The area codec returns each district's name with its outline, from the installed game.
Every item with a place then shows its district (the smallest one around it), in the
checklist, on the map and in what `map` prints. `inside` is for a save made in
a building, whose coordinates lie outside the world: the field names the door the player
came through, and the player is shown at that door. Several `[[player]]` tables are
several characters, each with a `name`.

**A user's own picture and places.** `<game>\.sa-mod-manager\map\map.toml` puts a
sharper picture or places the installed game cannot give in place of the package's.
It works for every game, stays on that PC and is never package data:

```toml
[picture]
file = "map.png"                 # PNG or JPEG in the same folder, at most 8192 pixels a side
world_min = [-3000.0, -3000.0]   # the area it shows; leave both out when it is
world_max = [3000.0, 3000.0]     # the area of the game's own map

[[layer]]
category = "letter-scraps"       # a checklist category
positions = [[100.0, -200.0]]  # one place for each item, in checklist order

[[layer]]
category = "missions"
places = { "prologue" = [300.0, -400.0] }   # or places by the items' ids; `shared` works here too

[[area]]                         # the districts, when the package gives none
name = "Old Town"
outline = [[0.0, 0.0], [500.0, 0.0], [500.0, 400.0], [0.0, 400.0]]
```

A picture given without an area needs a package that states its bounds, or a
calibration in the app. A file that cannot be used changes nothing, and the map says
why.

### Which save is read, and live sync

The checklist and the map read the newest live save while a managed session of the
profile runs. Otherwise they read the save the next launch goes on from: the active
revision of the profile's save set, read from the vault without copying it out, or the
live save when the set's folder was played without the manager since. A profile without
a set uses the newest live save. "Newest" is by file time. Saves with the same time, or
with none, are ordered by the package's `save_recency` plugin: the in-game date in GTA
IV, the date in the file name in Saints Row 2. The profile is the one selected in the
window, which opens on the active one, and the active one on the command line. The app says which
save it shows, names the profile when that is not the active one, and lets the user
pick another save. It watches the save folders, the vault and a picked save, and
reads a save again one second after the last change to it. A changed save folder,
save set or active profile is read at once.

**Edits go where the save is played from.** A save of the save folder is written in
place, after a verified backup. A save inside a save set is never written over: the edit
becomes a new revision that the set goes on from, and the one before stays in the Saves
tab, where "Go back to it" makes it the one to play again. An edit is refused while the
set is being played, and when the set went on from another revision since the save was
opened.

### Raw view

Hex and text (ASCII or UTF-16) beside a field tree. Each byte is coloured by the
category of its field, and bytes no field claims stay neutral. Selecting a field
outlines its bytes, and the reverse. Search takes a field path, a value or a byte
pattern. Comparing two saves lists the fields that changed and marks changed bytes
that no field claims, which is how new fields are found: save, change one thing in
the game, save, compare.

## Rules for new data

- A fact goes on the format's page in `docs/formats/` with its source and
  confidence before package data uses it. What is not known is written as unknown.
- Fixtures are synthetic, in the real format's framing. An invented format for
  tests is not allowed: the first Saints Row 2 codecs had one, passed their tests
  and could read no real file.
- Check a change to a layout, a codec or a checklist against copies of real saves:
  `tests/real_data.rs` names its environment variables. Never read or write the live
  save folder in a test.

## Owner decisions

| | Question | State |
|---|---|---|
| OD1 | How codecs run | Decided: sandboxed WebAssembly, one module per package (`crates/package-modules`) |
| OD2 | A sharper map image for GTA San Andreas | Closed: the radar tiles of the install are 1536 pixels wide together; a user's own picture can replace them |
| OD3 | Game data in this public repository | Decided: no saves, images, textures or game files. Positions come from the install; hand-written names and structure are committed. GTA V's marker positions exist only in published decompiled scripts, so they are not committed; a user's own map file can hold them |
| OD4 | GTA V's save key | Decided: found at run time in the user's own executable; only a fingerprint is committed |
| OD5 | Editing the Saints Row 2 percentage | Closed: the game recomputes it and never reads it back, so the field stays read-only |
| OD6 | The Saints Row 2 map transform | Closed: taken from the game's own code ([packfiles page](../formats/saints-row-2-packfiles.md)) |
| OD7 | GTA San Andreas saves commands | Its built-in reader and editor stay; its layout does not set `route` |
| OD8 | Saints Row: The Third | Kept and tested; no further work until the owner asks |

## What is left

- **GTA IV:** the checklist covers everything the base game and both episodes count
  toward 100%, mission by mission. Not told apart: which Exotic Exports are left. The
  game draws their order each time and saves only how many are delivered.
- **GTA V:** the save does not prove gold in the stunt plane time trials or the seven
  secret peyote plants, so the checklist leaves them out
  ([format page](../formats/gta-v-save.md#results-medals-and-extra-content)).
- **Edited saves in the games:** every editable field was checked on copies of real saves
  against what the games' own code reads. No edited save has been loaded in a game yet.
- **Marking what a story leads to:** missions of the four games, properties, assets and
  export lists cannot be marked where the game's own scripts keep the rest of it in places
  the editor does not know. The reason is shown on each item.
- **Saints Row 2:** the 76 diversion levels are kept in `profile.dat`, which all saves
  share and the game writes again at every save. They are read and not marked.
- **Saints Row 2, in the game:** crack one safe between two saves, and save after
  the last story mission. The [format page](../formats/saints-row-2-save.md) says
  what each would settle.
