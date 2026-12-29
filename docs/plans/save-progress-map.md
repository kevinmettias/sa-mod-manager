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
| GTA San Andreas | money, and everything in the built-in editor | 37 categories, 1,174 items; the 187 points of the game's own percentage are all listed, and the 33 gold medals of the schools, the triathlon, feats, trophies, arcade records, outfits and everything the shops sell besides | 1536 × 1536, 590 of the 600 items; the rest have no place of their own |
| Saints Row 2 | cash, respect, style, clock, weapons and ammunition, abilities, stores, homies, unlocks, and the records of tags, stunts, races, hitman lists, chop shops and cribs | 34 categories, 2,110 items for the stock game and 2,314 with Gentlemen of the Row, the 90 stores for sale among them, and all that its stores sell, its 120 rewards, the crib upgrades and what two players did together; diversion levels, the best rating of each trick and the counts of the console trophies come from `profile.dat` beside the save | 2048 × 2048, 720 items; the 76 diversion levels, the tricks and the trophies have no place, and 7 items of Gentlemen of the Row have one only while its files are in the game folder |
| GTA IV | money, displayed money, health, armor and their maximums, the rounds of each weapon the player has, the hour of the day, how much each friend likes the player and thinks of him, vigilante levels | 24 categories, 666 items for the base game; 18 and 253 for The Lost and Damned; 20 and 404 for The Ballad of Gay Tony; the items that count for the game are complete exactly when it says 100%, and helicopter tours, bridges, feats and booty calls are extra | 6144 × 6144; 536, 208 and 254 of those items |
| GTA V (Legacy and Enhanced) | for each of the three characters: cash, special ability, the seven skills, armour; and the records of missions, strangers, medals, collectibles, hobbies and random events | 45 categories, 1,359 items in the Enhanced save and 1,353 in the Legacy one, gold medals and each of their objectives, extra content and what the Director Mode unlocked included | 2048 × 3072; the places come from the user's own `map.toml` (OD3), which can hold all but about 40 items |
| Saints Row: The Third, Remastered | cash | 25 categories, 1,272 items: missions in story order, rewards and clothes, the 154 places of the city takeover, stunt jumps, barnstorming, collectibles by hood and the three expansions among them | 2048 × 2048, no transform and no markers |

Except for GTA V, the marker counts are items whose place the installed game's files give.
Work to do is placed where it starts, a territory in its middle. The map also plans a route
through what is missing and keeps the user's own pins and notes; see
[Maps](#maps-world-maptoml).

The markers and the categories carry the game's own icons where it has one. A package names them
in `[icons]` of its `world-map.toml`, a codec reads them from the installed game, and the window
draws them sharp at every size; "Icons of the game" under the eye of the map switches to the
manager's symbols. The Steam page holds the achievements of a game against the open save
(`achievements.toml`), and leads from each to what is left of it on the checklist and the map.

In the app these are the Saves, Completion, Map and Steam tabs. The checklist can be listed by
category, by part of the story, by district, or from where the player saved outwards, and
shows what changed since the save before, what is further along (every item with an `amount` or `steps`), and what has opened since. A card at the top says
where the save stands in the story, which missions come next and what should be done before
the story moves on ([the story](#the-story-storytoml)). "Only what the game counts" leaves out the extra content.
Where the package says what each category adds to the game's own percentage, that figure is a
bar of parts, one for each category, and the cards can stand by what is left to gain.
The Overview has the same bar. The player's goals, categories marked with a star, are kept with the view of the
game in the preferences and not in the save.
"Your sessions" puts the same saves to the times the game was played (`progress_by_session`
in the engine): Steam's record of the game, or the runs of the manager for a game that is not
from Steam. Saves of a time nobody recorded stand together by when they were written, and an
edit in the manager counts for no session.
"Progress over the saves" draws the game's percentage and the checklist over the saves the
profile had; a click on a point compares the shown save with that one. "Export…" writes
the list as it is shown; its web page keeps ticks of its own for each game until "Clear my
ticks" is clicked. A tick on an item, or "Mark done in the save" on a marker's card,
is collected in a bar at the top; "Apply to save…" shows all of them once more and writes them together. Without
a file, `saves patch` and `saves mark` change the save the active profile goes on from. A field that holds a checklist
item is listed by the item's name (`Races: Motorcycle race`), which the search finds, in
the app and in `saves layout`. A right-click on an item in the checklist, or "Find in
save" on a marker's card, opens the save editor on that item's record.

The save editor collects edits before it writes them. Undo and Redo (Ctrl+Z, Ctrl+Y) take back
one step at a time, a preset or a field typed into; "Changed only" lists what is not saved yet,
and each of these fields has a button back to the value the save has. A value the field does not
take is shown in red, and nothing can be saved until it fits. "Compare" says what differs in
another save of the profile, or a file: the values that the package names first, such as money, skills and
ammunition, and with "Every field" all of them. A weapon that both saves carry is compared with itself,
wherever each save keeps it. "Take" stages the other save's value. It is offered
only where the value means the same in both saves: not for a record that is about another weapon or
person there, and not for counts, handles and running scripts. `saves diff` says the same on the command line.
A save that does not match its own checksum or length is still shown, and "Completion" and "Map" say beside its name
that it is damaged or was changed by another program. The save of a running session is not
written, as on the command line.

A save is protected until the user says "Start changing this save", the first time an edit, a preset or
a tick would change it; the chip "Protected" or "Changing" beside the save goes back and forth. The answer
holds for that save until the manager is closed when the box is ticked, and only until the changes are
written when it is not. Every way of changing a save goes through one check, `workspace/save_editing/change_plan.rs` in the
engine: it makes the edited save in memory, compares it byte by byte with what was asked for, reads the checklist
before and after, and holds each item that changed against the story as it is after all changes. What it finds stops the
change, is risky, or is a note; `early`, `by_hand` and `[[field_rule]]` in a package's `progress.toml` say what only the
package can know. The window shows it in the dialog "Apply to save", the commands print it with `--dry-run`, and
a risky change goes through only after its own tick, or `--accept-risk` with its name. After the write the file is read again; one
that is not what was meant is replaced by the backup at once. While the game runs, nothing is written in place, however
it was started.

On the command line:

| Command | Does |
|---|---|
| `packages` | lists the loaded packages, where each came from and what it holds |
| `packages validate`, `install`, `remove` | checks a package, installs it for this user, takes it away again |
| `saves layout <save>` | prints every field, region, checksum and unmapped range |
| `saves raw <save> [--diff <other>] [--html <file>]` | raw view, comparison of two saves, self-contained HTML |
| `saves mark [<save>] --done <category>[:<item>] --not-done …` | makes checklist items done or not done in the save |
| `saves patch`, `mark`, `preset`, `edit`, `copy` with `--dry-run` | shows what would change and what stands against it, and writes nothing |
| the same with `--accept-risk <name>` | writes a risky change; the name is the one the dry run shows in brackets, and can be a pattern such as `races/*` |
| `saves undo [<save>]` | takes the last edit of the save back |
| `saves preset --list [<save>]` | the presets of every loaded package, or those that fit this save, with how many fields each would change |
| `saves patch <save> --preset <id>… [--set <field>=<value>]…` | writes presets, and single fields on top of them; `saves preset <save> <id>` does the same for one |
| `saves inspect`, `saves get`, `saves patch` | summary, one field, edit with a verified backup; see `route` below for the games they serve |
| `progress [<save>]` | the checklist; `--json` also names the items that cannot be marked, and why |
| `progress [<save>] --counted` | only what the game's own 100% needs, with the figures of that part |
| `progress [<save>] --now` | only what is left and can be done at this point of the story |
| `progress [<save>] --story [--json]` | the part of the story the save is in, the missions that come next, what ends with which mission or choice and how far off that is, what is missed, and what comes later |
| `progress --games [--roots <a;b>] [--json]` | every installed game, the one played last first: its save, how much is done, the missions that come next, how much can be done now and what ends next. Games are looked for beside the known ones and in Steam's libraries |
| `progress --history [--json]` | the game's percentage and the checklist in every save the profile had, and what was done between them |
| `progress [<save>] --export <file.md, .csv or .html> [--counted] [--now]` | the checklist as a file; the page has boxes to tick on a phone, which it keeps itself |
| `map [<save>] [--category <id>]… [--region <name>] [--now] [--marker <package>:<category>:<item>] [--open]` | markers and their states; `--open` shows the save and the marker in the app |
| `map [<save>] --regions [--json]` | how much of each category is done in each region of the map |
| `map [<save>] --places [--search <text>] [--region <name>] [--json]` | the places that are no items: shops, things to do, doors and pickups that come back |
| `map [<save>] --route [--by fastest\|shortest\|air] [--order mixed\|by-kind] [--through-closed] [--from X,Y] [--category <id>]… [--region <name>] [--json]` | a way through the missing markers, stop by stop |
| `ui [game-root] --screenshot <file.png> --tab <name> [--view <key>=<value>]…` | draws a tab without a window, to check the interface; `--view route=true` plans a route on the map first, and `--view unexplained=true` writes a list beside the picture of what has no explanation yet |

## How it is built

### Where things live

| Path | Holds |
|---|---|
| `packages/<id>/` | one game: `package.toml`, its data files, codec modules and synthetic fixtures |
| `crates/sa-mod-manager-packages/src/package_store*` | finds, checks and loads packages |
| `crates/sa-mod-manager-packages/src/save_layout*` | interprets a save with its layout data and produces the **annotated layout** that everything else reads |
| `crates/sa-mod-manager-packages/src/raw_view*` | rows, colours, search, comparison and HTML |
| `crates/sa-mod-manager-packages/src/progress*` | the checklist engine |
| `crates/sa-mod-manager-packages/src/world_map*` | map data, transform, markers, routes, the user's pins and notes, calibration, save watcher |
| `crates/sa-mod-manager-engine/src/workspace/saves/default_save.rs` | the one rule for which save is read when none is named |
| `crates/sa-mod-manager-engine/src/workspace/saves/set_history.rs`, `set_progress.rs` | the saves of a save set in their order, and the checklist in each of them |
| `crates/sa-mod-manager-packages/src/adapter_codecs.rs`, `crates/sa-mod-manager-plugin-host` | run codec modules in a WebAssembly sandbox with fuel and memory limits |
| `crates/package-modules/<package>`, with the format crates it links | the source of a package's codecs: archives, textures, encrypted saves, positions |
| `crates/sa-mod-manager-desktop/src/window/`, `crates/sa-mod-manager-desktop/src/views/` | the three tabs; they call `crates/sa-mod-manager-packages/src` |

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
- A package written for a later minor contract than the program's loads without the
  fields that contract added; one for another major contract is refused as skew. An
  unknown key in the three files described below is always refused.
- Packages are searched in this order, and the first one with an id wins: the
  folders in the `package_roots` setting (or `SA_MOD_MANAGER_PACKAGE_ROOTS`),
  `%APPDATA%\sa-mod-manager\packages`, then `packages` beside the executable. A
  build that runs from `target/<profile>/` with no root configured uses the
  repository's `packages/`.

`codecs.toml` declares the package's modules. A `[[codec]]` entry has `module`,
`contract`, `operations` and either one `id` or a family, `namespace` and
`suffix`, such as every `gta-sa.…-positions`. The operations are `item_names`,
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
  What a `mark` writes along with an item, such as the entry that is counted and its
  share of the game's percentage, goes with an edit of the item's own field as well.
- The limits and the totals hold for the edits of a save plugin too: the bytes it
  returns are read with the layout before they are written.
- Nothing is written into a save folder while a session of any game plays in it, by
  whichever command and whichever game that command is about.
- A file of nothing but zeros is damaged, also where the checksum of zeros is 0.
- An edit is refused for a field whose confidence is `inferred` or `unknown`. An
  accepted one is backed up, written with a new checksum, read again and verified.

**Presets** are edits with a name, such as "Full ammunition". They stand in the package, and the
editor and `saves patch --preset` offer those that fit the opened save. A preset counts what is staged
already: a higher number that was typed in stays where a preset only asks for at least so much, a later
preset wins over an earlier one, and where the save itself has what a preset wants, an edit against it is
taken back.

```toml
[[format.preset]]
id = "stores"
name = "All stores owned"
description = "The player owns every store of the city, and has $100,000 for the start."
when = { field = "header.episode", equals = 0 }          # optional, as on a field
set = [
    { field = "stores.owned[*].*", to = true },
    { field = "player.cash", at_least = 100000 },
]
```

| Key | Meaning |
|---|---|
| `id`, `name`, `description` | the name for the command line, the one the app shows, and one line that also says what the preset does not do |
| `when` | only a save whose field holds the value is offered the preset |
| `set[].field` | a field's path; `*` stands for one part of it, as in `stores.owned[*].*` or `skills.*` |
| `set[].to` | a value as the editor shows it, `true`, `false`, or `"max"` for the highest one the field's `edit` allows. `"max"` never lowers a value |
| `set[].at_least` | raises a lower value and leaves a higher one alone |

A preset may only name fields that take `edit`; one that names a read-only field, or a value out of
bounds, is refused when the package loads. Of two entries for the same field the later one counts.
Fields a save does not have are passed over, and so is a field that holds a number outside its own bounds:
that stands for something else, such as "not recorded" or "without end". A field whose confidence is `documented` is named as
"documented, not yet checked in the game" before anything is written.

**Transfer rules** (`[[format.transfer]]`) say which values mean the same in another save, for "Compare".
[Writing a package](../package-authors.md#values-of-another-save) has them in full.

### Values by name (`save-editor.toml`)

A save has hundreds of fields, in San Andreas tens of thousands, and a player looks for a few dozen of them. The
file names these: money, health, skills, weapons with their ammunition, friends, the clock. The save editor opens
on them as "Main", in groups, with a slider where the game has limits, a list where a number stands for a weapon
or a weather, and the three characters of GTA V beside each other. Fields the game keeps equal, such as the money
and the money on the screen, are written together. "All fields" is the list there was before, and a right click on
a name leads to its field there. `saves values` prints the same with the address of each, for `saves patch --set`.
[Writing a package](../package-authors.md#save-editortoml) has every field.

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
| `needed_for_game_percent` | what the game's own 100% needs of the category: `true` for all of it, a number when that many of its items are enough, `false` for extra content. Items of a category with `counts_toward_game_percent` are needed without it. An item can have the key too, with `true` or `false` |

`optional = true` on an item says that some installs do not have it, for example a
mission that a mod adds. It is left out of every total when the save has no record
of it. It needs a `where` state without `gone`.

**State forms.** A form gives each item done, missing or unknown.

| Form | An item is done when |
|---|---|
| `{ field = "path" }` | the value is not zero, false or empty |
| `{ array = "path", first = N, field = "sub" }` | the same for the array element in the item's place; `first` shifts the start and `field` reads inside a record |
| `{ field, exceeds = ["a", "b"] }` | the field is greater than the sum of the others |
| `{ sum = ["a", "b"], at_least = N }` | the fields come to so much together |
| `{ any_of = [ { … }, { … } ] }` | one of the states in the list holds |
| `{ array, where = { field = "key", equals = V }, field }` | the one element whose key holds `V` meets the condition. For the state of a whole category use `where.first = N`: its items hold consecutive numbers. No match, or several, is unknown |
| the same with `gone = true` | no element with that key meets the condition any more |
| `{ array, where = { field = "key", any = [V, W] }, field }` | any element whose key holds one of the values meets the condition; missing when none does. For an item that one of two records finishes, and for records the game writes only later |
| `{ array, where = { array = "keys", … } }` | as above, but the keys are in a second array, place for place; `where.field` and `field` can then be left out |
| `{ array, contains = V }` | the array holds `V` |
| `{ handles, first, into, generation, removed = { field, … } }` | the stored handle no longer names a live element of `into` |
| `{ count_field = "path" }` | the save holds only a number (see below) |

- One condition can replace "not zero": `equals`, `at_least`, `at_most`, both of them for a value in between, or
  `bit` (0 to 63).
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

**What counts yet.** A save can hold things the player had no part in: Grove Street has eleven
districts in a new game, long before gang wars open with Doberman. `counts_while` names the field
that says when a category counts. Until then nothing of it is done and nothing can be marked, and
the checklist tells how many the save holds and why they wait.

**What it adds.** With `adds_to_game_percent` the checklist says what the next step in a
category adds to the game's own percentage, and names the steps that add the most for each
item. Their sum is the figure in the save on every real save tried. Where it is another one,
as in a save edited by a tool that left the figure as it was, `progress` tells both.

**What the game counts.** A package that uses `needed_for_game_percent` (or
`counts_toward_game_percent`) says which part of its checklist the game's own 100% needs.
The report then has a figure for that part, and the window and the command line can leave
out the rest. A package that says nothing has no such filter. Once enough items of a
category are done, those still open are extra content. The part is counted in items, while
a game gives its items different weights, so its figure is not the game's percentage; both
reach 100% together. What the four games need, and how it is known:

| Game | Needed | Shown by |
|---|---|---|
| GTA San Andreas | the 187 points, and every tag, snapshot, horseshoe and oyster: each complete set is one of the points | [progress page](../formats/gta-sa-progress.md) |
| Saints Row 2 | CDs, missions, strongholds, activity levels and tags; not the two missions of Gentlemen of the Row | the formula on the [format page](../formats/saints-row-2-save.md), which gives the stored percentage of 24 real saves |
| GTA IV and its episodes | every category with a weight above 0 | the scripts' own table on the [format page](../formats/gta-iv-save.md) |
| GTA V | missions, hobbies, strangers, the miscellaneous list, friends, letter scraps and spaceship parts; any 14 random events, 25 stunt jumps, 25 flights under a bridge and 8 knife flights | the counted groups on the [format page](../formats/gta-v-save.md) |

**Progress over the saves.** A save set keeps every save, so its history is the player's.
For a profile without one the history is read from the save folder and the backups of it,
which hold the saves the game wrote over; it goes back as far as the backups that are kept.
Each save counts once, the oldest first; saves of the same second are in the game's own
order. A save made by an edit in the manager is marked as edited. Left out, and listed
with the reason, are saves of another game or episode, saves that cannot be read, and
saves of another playthrough. A save belongs to another playthrough when most of what
one of the two had done is open again in the later one; where the package says what the
game needs, only that counts, because districts and other extra content can be lost. A
game that was just begun could lead to nearly every later save. It is passed over when
another save is further on, leads to the same later one and does not lead to the new game.
One case stays open: an early save shown right before a finished save of somebody else's.
A shown save that is in none of these places gets the story of the newest save of the history
that leads up to it, and a sentence that says so when there is none.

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

### The story (`story.toml`)

A checklist says what is left; `story.toml` says when it can be done. It names the parts of the
story, the choices a save can tell, and for every item what opens it (`after`, `after_any`,
`in_order`) and what closes it (`until`). [Writing a package](../package-authors.md#storytoml) has
every field. From it and the save the engine works out for each item that is left:

| State | Means | Shown |
|---|---|---|
| now | it can be done | as before; with an ending in yellow, orange when it is near and red when the next mission ends it, and with a ring on the map |
| later | what it waits for, and how many missions that is away | faded; brown on the map |
| missed | what ended it | red, in a list of its own |

- **How far away** something is counts the shortest way there: what must be done and is not yet.
- **An ending** is for good. When a later mission opens the item again, it is a pause: it is told apart,
  with both missions, once it is at most three missions away. What is lost for good after a pause counts as
  ending all the same, so the list "Ending" and the lines of the story card give the same figure.
- **A choice** ends something only when it falls that way, so its items are listed under it, with the
  mission in which it is decided. What nothing decides, such as a girlfriend who leaves, can happen "at
  any time".
- **Closed areas** open with the mission after which the game lets the player be there.

The checklist shows it as the card "Where you are in the story", the filters "Can do now", "Ending" and
"Missed" and the order "By story part"; the map with "Can do now", and its routes leave out what cannot be
done yet. None of the four games takes away anything that its own 100% needs.

Evidence for the rules is on the format pages:
[San Andreas](../formats/gta-sa-progress.md#what-opens-when-and-what-ends),
[GTA IV](../formats/gta-iv-save.md#what-opens-when-and-what-ends),
[GTA V](../formats/gta-v-save.md#what-opens-when-and-what-ends) and
[Saints Row 2](../formats/saints-row-2-save.md#what-opens-when). A test plays every shipped story from an
empty checklist to a full one, so no item can be left without a rule or be locked for ever, and
`tests/real_data.rs` checks that whatever a real save has done could be done by then.

| Game | Parts | What can be lost for good |
|---|---|---|
| GTA San Andreas | 6 | the two girlfriends Denise and Millie |
| GTA IV | 5, and one for each episode | the random characters Ivan, Cherise and Clarence |
| GTA V | 8 | Simeon's random event; with two of the three endings, everything only Trevor or only Michael can do |
| Saints Row 2 | 6 | nothing |

### Skills (`skills.toml`)

What the player's character can train is on the checklist too: 18 skills in San Andreas, eight for each of the
three in GTA V. A skill is an item that is done at its highest level; `skills.toml` adds the ways to train it,
what opens and closes each, and how fast it is. [Writing a package](../package-authors.md#skillstoml) has every
field. From it, the save and the story the engine works out for each skill

- the level, and its name where the game has one, such as Gangster;
- the way that is quickest at this level and at this point of the story, with the time and the number of hits,
  laps or visits that are left;
- a way that is still closed when it is worth waiting for, and after which mission it opens;
- the levels that something on the checklist asks for, such as 200 of cycling for the BMX challenge.

"Train next" on the Completion page and `progress --skills` begin with what something waits for that could be
done now. The gains are the games' own; how many hits or laps a minute brings is an estimate, so every time is
told as "about". Saints Row 2 and GTA IV have nothing to train this way.

### Prices (`prices.toml`)

A house that is for sale can be bought now, but only with the money for it. `prices.toml` has what the 32
properties of San Andreas, 15 of the 16 in GTA V and 11 cribs of Saints Row 2 cost, who can buy them, and the
field with the money. So each says "Costs: $30,000, and you have $5,860", and "$24,140 short" stands beside its
name; the category says what the rest costs in all. Gentlemen of the Row sells four cribs at another price,
which counts in a save that has its records. The figures are from the games' own files and scripts; those of the
six San Andreas houses that are for sale at the start were also compared with the signs in a save. GTA IV sells
nothing that is on its checklist. [Writing a package](../package-authors.md#pricestoml) has every field.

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

[symbols]                        # optional: one character for a category
cds = "C"
```

- `[symbols]` gives a category the character that is drawn in its markers once the map
  is zoomed in far enough, and beside its name in the sidebar. Without one a category
  has only its plain mark. A program that does not know the table refuses the whole
  file, so build the program first and add the table after.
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
  `<game>\.sa-mod-manager\map\calibration.toml`, beside the pins, and replace the
  package's once there are two. A marker placed again moves; pairs that cannot place
  the map are refused. A pixel is another place on another picture, so each pair names
  the size of its own: with another picture it is not used, and it comes back with the
  first one. A file that is damaged is not written over, and the map says why its pairs
  are not used. A file from before, in `cache\map`, moves to this place when it is read.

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
checklist, on the map and in what `map` prints.

Its region is the one its district names: the borough in GTA IV, the district of the city
that a hood of Saints Row 2 is in, the city around a neighbourhood of San Andreas. For GTA V,
whose zones come from the user's own map file, the package lists them in `[[region]]`. A
district that names none is in the largest area around it, such as Bone County. What lies in
none is "Elsewhere", and an item without a place counts in no region. In a game whose areas
are not grouped at all, the regions are the districts, and the Completion page then offers
only "District". Elsewhere it counts by region in a table, up to 14 of them, and as cards above that; its box beside
the search and the one on the map show a single region. `map --regions` prints the figures,
and `map --region <name>` the markers of one.

A click on a name draws the boundary of that place. It is worked out from the outlines
(`world_map/boundary.rs`): the sides of all of them are cut where they meet, and what is kept
is what has the place on one side only. Sides that miss each other by less than a ten
thousandth of the area are brought together first, since the games' boxes often do. A
neighbourhood ends where a smaller one begins; a region that is named by its districts is
all of them together, so a city ends at its shore and not at a box in the sea.
`Ctrl` with a click outlines several places at once (`window/outlined_area.rs`): the ground
under the pointer counts, not only a name, and `Ctrl+Shift` takes the region it lies in. The
tint of a region and that of a district in it add up. The boundaries of all places are worked
out once for each map, on a thread of their own, since a map with many districts takes a
while.

`inside` is for a save made in
a building, whose coordinates lie outside the world: the field names the door the player
came through, and the player is shown at that door. Several `[[player]]` tables are
several characters, each with a `name`. `played = { field, equals }` says when one of
them is the one being played; that one comes first, and `map --route` starts there.

**What is open.** `MapMarker::restate` takes over an item's state from the checklist, for the
map, routes and the command line alike. An item that this save leaves out has a marker
with `is_left_out`, which is neither shown nor counted. Where the save only counts a
category, such as the exports of GTA IV, no item is known to be missing; as long as some
are, all of them have `is_perhaps_missing`, and "Only missing" and routes keep them.
`is_needed` says whether the game's own 100% still needs the item, for a package that says
what that needs. "Next up" names what it needs first, then what lacks money or skill, and
the extra content last (`first_of_kind.rs`).

**How much is done.** `world_map/tally.rs` counts for the whole map, a region, a place and
a bubble, so that they agree. Where the save only counts a category, that count is the
figure wherever all of its items are together. Of a part of them only some is certain:
with 6 of 10 done, "at least 5 of 9 done", and of three "nobody can tell which of these 3
are done". `map --regions --json` gives what is not certain as `unsure`.

**Who holds what.** `[territories]` names the checklist category with an item for each
territory, the codec that gives their outlines by the items' ids, and the gangs with their
colors. An item's record in the save says who has it: by the number of its `owner`, or, without
one, by the gang with the greatest `strength`. An item that is done is the player's, whatever
the numbers say, because the game has its own rule for that. While the category does not count
(`counts_while`), the numbers alone decide, and the window says why none counts yet.

```toml
[territories]
category = "territories"
outlines = { codec = "gta-sa.territory-areas" }
gang = [
    { name = "Grove Street Families", color = "#46C800", strength = "gang_1", yours = true },
    { name = "Ballas", color = "#C800C8", strength = "gang_0" },
]

[explored]                       # the squares the player has been to
array = "zone.fog"               # column by column from the west, each from the north down
field = "value"
grid = [10, 10]
```

The grid lies over `world_min` and `world_max` of the package, and stays there under a
picture of the user's that shows another area.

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
why. It also names a layer whose category none of the package's checklists has.

**Routes.** "Plan a route" in the sidebar starts where the player saved; with several
characters it asks from which one. "Start a route here" starts at a marker, at a pin or, in
the menu of a right-click, at any place on the map, which also serves a save that does not
say where the player is. The route goes through every marker that is shown, missing and has
a place, so hide categories or search first to leave others out. Items at one place are one
stop. "Take me there" on the card of a marker puts that place first in the route that is
open, or starts one there from where the player saved.

A route goes "By land" or "By air", for the package that names a codec for the roads. By air
and without roads it is made of straight lines. By land each stop is joined to the nearest
roads, and the way runs over them: "Fastest" weighs each road by the speed the package
assumes for its kind, "Shortest" by its length alone. One-way roads are driven one way. The
ways keep out of closed areas where a road goes around them. What lies in one is left out,
which the sidebar says, unless "Into closed areas" is on.

"Mixed" orders the stops for the least travel. "One kind at a time" does every stop of a
category before the first of the next: more travel, and fewer changes of activity. Where a
route has several categories, both orders are worked out, and the bar shows the time of
each, with the length and the number of changes in its hint. Changing any of this orders
the stops that are left anew.

The bar at the lower edge of the map names the next stop, how far it is and how long it
takes. Its arrows go one stop on or back, "Skip" leaves the stop out and "Remove route",
which the sidebar has too, takes the route off the map. When a save
is read in which nothing is missing at a stop any more, the stop is passed over; the others
keep their numbers, and a save in which something is still missing there opens it again. If
that stop's card was open, the map goes on to the next one. A route is not stored: it ends
with the window, or when another game or profile is opened.

The way always goes to the place that is reached next soonest. Then parts of it are turned around and up to
three stops at a time are moved, as long as that makes it better. After that two parts are swapped at random and
the way is improved again around the places where it was cut, up to 600 times, and the best is kept; the same stops always give the
same way. For one kind at a time the same is done with a price on every change of category that no detour is
worth, and the stops of a category are also moved together. A stop that the story
shuts is passed over too, and not told as done. A save of another episode, whose map lacks
the route's items, leaves the route as it is.

On the command line `map --route` starts where the player saved, with several characters
at the one that is played, or at `--from X,Y`. `--category` can be repeated, and `--search`
works too. `--by` says how to travel, `--order by-kind` finishes one category before the next, and `--through-closed` goes into closed areas as well.
It also says how many missing items have no place on the map or lie in a closed area. `--json` prints
`package`, `save`, `start`, `by`, `length`, `seconds`, `in_closed_areas`, `in_vain` (how many are left out because the story takes them back again), `beyond_reach` (how many
it leaves out because they need more money or skill than the save has) and `stops`. A stop has its place in
`world`, the `distance` from the stop before it, and its missing items in `markers`,
written as `map --json` writes them.

**Closed areas.** The package names parts of the world that the player had better keep out of,
with the mission that opens each. As long as the save has not done that mission the map
draws the area over the picture: red where the roads are barred, orange where three wanted
stars or more wait, yellow for fewer. The places where roads are barred have a sign. The
pointer's note, an item's card and the options of the map say what happens there and until
when, and the options take the overlay off.

**Who gives a mission.** The package's story names the givers. A mission's marker has the name
under it once the map is close enough, the card and the lists show it, the search finds it,
and the box beside "Can do now" shows the missions of one person alone. The checklist can be
grouped by them.

**Hidden items.** The card of an item and the menu of a right-click on its marker fade it or
make it invisible, alone or with everything at the same place; `H` and `Shift+H` do so for the
item whose card is open. A faded marker can be seen through and clicked, but is not counted in
bubbles and not on routes. "Hidden" in the sidebar lists all of these and brings them back.
They are kept in `pins.json` like the pins.

**Several items at one place.** A mark with a figure stands for all items there, and for places
that lie more than half under each other. Once the pointer has rested on it, a ring opens with
an icon for each item (`views/map_view/item_ring.rs`): up to 14 with their names beside them, up
to 24 in two rings without. The ring stays while the pointer is on it or on a name, moves
inwards where it would leave the map, and closes shortly after the pointer has left. A click on
an icon opens the card of that item alone, with a link to the others; a click on the mark opens
the card of the whole place. More than 24 make no ring, and a click on them goes closer.

**Pins and notes.** "Set a pin here" in the menu of a right-click marks a place. The pin's
card takes its name, a note and whether it is done, and removes it; the sidebar lists all
pins. "Add a note" on a marker's card keeps a note on that item. The marker then has a
small dot, shows the note under the pointer, and is found by the note's text in the map's
search, where Enter brings all hits into view. Pins and notes belong to the game, whatever the save, and change neither the save
nor the checklist. They are kept in `<game>\.sa-mod-manager\map\pins.json`. The file is read
again before each write, so two windows on one game keep each other's pins; what is typed
is written when the typing rests. A file that cannot be read is left as it is: the sidebar
says why, and pins can be set again once it is repaired.

**Keys.** The arrow keys move the map, `+` and `-` zoom, `0` shows the whole map, `N` and
`P` go to the next and the previous stop of a route, `L` folds the list away or brings it
back, as the button in the corner of the map does, `B` draws all boundaries, and `Escape` closes the card. They rest
while a text field has the keyboard or another window of the app lies over the map.
`Ctrl+F` goes to the search.

**The view of each game.** A game opens the way it was left: the hidden categories, "Only
missing", "Nearest first", how routes are travelled, whether the list is folded away, the zoom and place of the map, and the filters, the grouping and
the opened categories of the checklist. The window keeps this for each game folder in
`ui-state.json`, beside its `config.json`.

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
pick another save. `progress`, `map` and `progress --games` print where their save is; one
that is in a save set is named with the set, because the game's folder need not have it.
It watches the save folders, the vault and a picked save, and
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
| OD8 | Saints Row: The Third | Kept and tested. Checklist and achievements extended when the owner asked for "each game" on 2026-12-27; the rest waits until the owner asks |
| OD9 | SteamDB and Steam Hunters | Links only: SteamDB forbids programs to read it, and Steam Hunters offers programs nothing. Everything else comes from the files of the Steam client and, when asked for, from Steam's open pages, which are told the number of the game and nothing else |
| OD10 | The games' icons | Read from the installed game each time and never committed |
| OD11 | Changing a save | Never by accident: a save is protected until the user says otherwise, and only "Apply to save" writes, after a review and with a backup |

## What is left

- **GTA IV:** the checklist covers everything the base game and both episodes count
  toward 100%, mission by mission. Not told apart: which Exotic Exports are left. The
  game draws their order each time and saves only how many are delivered.
- **GTA V:** the save does not prove the private taxi fares or the seven secret peyote
  plants, so the checklist leaves them out
  ([format page](../formats/gta-v-save.md#results-medals-and-extra-content)).
- **Edited saves in the games:** every editable field was checked on copies of real saves
  against what the games' own code reads. No edited save has been loaded in a game yet.
- **Marking what a story leads to:** missions of the four games, properties, assets and
  export lists cannot be marked where the game's own scripts keep the rest of it in places
  the editor does not know. The reason is shown on each item.
- **When things open, San Andreas and Saints Row 2:** the rules for parts of the story that none of the
  checked saves is in rest on the games' scripts alone.
- **Saints Row 2:** the 76 diversion levels, the 26 ratings of tricks and the counts of the seven console trophies are kept in `profile.dat`, which all saves
  share and the game writes again at every save. They are read and not marked.
- **Saints Row 2, in the game:** crack one safe between two saves, and save after
  the last story mission. The [format page](../formats/saints-row-2-save.md) says
  what each would settle.
