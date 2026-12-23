# Save layouts, raw view, completion and world maps

Status: designed 2026-12-14 (owner direction, MM-D23 to MM-D26). M5 to M13
were committed on 2026-12-14. The audit of 2026-12-15 (below) found that their
tests pass but the features fail on the owner's real saves and install; M14 to
M18 correct that. As of the review of 2026-12-16 (below), M14, M15 and M17 are
done and verified on real data; M16 and M18 are not started; GTA IV, GTA V and
Saints Row 3 packages landed without a step. M19 to M24 close the gaps between
what exists and what the owner asked for. Order: M16, M18, M19, M20, M21; M22
and M23 need the owner in game; M24 is research.

Re-checked 2026-12-23: M16, M18, M19, M20 and M21 are implemented; M18 and
M21 still need the owner's real-data/screenshot checks. M22 needs the owner's
save pairs in game. M23 has corrected stat indices and the game-percent field,
but still needs pickup-diff confirmation and the remaining true-100% categories.
M24's research pages are written and await Fable review before codec/package
work. Between
2026-12-19 and 2026-12-22 the codecs moved into sandboxed WebAssembly modules
that packages ship, which resolves OD1 (see "Where things live"). Paths under
`src/adapter_codecs/<game>/` in M5 to M15 record where that work landed at the
time; they are not territory for new work.

Authority:

- **XVPE program README §5c** (`f:/repos/xvpe/docs/plans/programs/mod-manager-adapter/README.md`)
  owns the contract families these features add (MM-D23 to MM-D26). If this
  page and §5c disagree, §5c wins and this page is corrected.
- [`xvpe-migration-plan.md`](xvpe-migration-plan.md) owns phase and gate order;
  its M5 to M24 are the steps below.
- [`../formats/saints-row-2-save.md`](../formats/saints-row-2-save.md) holds the
  Saints Row 2 save facts and their evidence;
  [`../formats/saints-row-2-packfiles.md`](../formats/saints-row-2-packfiles.md)
  holds the archive, texture and CD-file facts the codecs read.

## What the owner asked for (2026-12-14)

- A save **viewer and editor** for every supported game, like the GTA SA one.
- A **raw data view**: the save's bytes with background highlighting on the
  ranges that belong to each field, object, asset or stat, so the raw file can
  be read against its properties.
- A **true 100%** checklist: every unique piece of content and success at it
  (missions, strongholds, every activity and diversion at every level, races,
  collectibles, territories, cribs, …), next to the game's own percentage.
- An **interactive map** like IGN's (category sidebar with counts, pan and zoom,
  marker detail, a deep link per marker), at high resolution, for GTA SA,
  Saints Row 2, GTA IV and GTA V, **synced from save data** so nothing is
  checked off by hand.
- **Modular**: a game is added without a manager update, and a manager update
  needs no game update. Everything game-specific, including launch and
  deployment, lives in the game's adapter package (MM-D19, MM-D20).

## Design

### Where things live (interim, until the XVPE host takes over)

MM-D12 keeps this binary shipping, so the features are built here first, in the
shape the XVPE split will move unchanged (MM-D18):

| Path | Holds | Rule |
|---|---|---|
| `packages/<package-id>/` | one adapter package per game (`gta-sa`, `saints-row-2`, later `gta-iv`, `gta-v`): `package.toml`, capability data files, `fixtures/` | data only; a game package never refers to another game's package |
| `src/capabilities/` | the **generic** engines: package loading, the save-layout interpreter and checksum family, the raw view, the progress engine, the world-map model, tile cache and save watcher | never names a game or an adapter id; reads only package data and calls codecs through the registry |
| `crates/sa-mod-manager-wasm-codec-guest/` | the source of the **code families** data cannot express (archive, texture and encrypted save formats), compiled to one WebAssembly module (MM-D19) | Rust built for `wasm32-unknown-unknown`; reads only through the host's contained, read-only file imports; never holds a key (OD4) |
| `packages/<id>/codecs.toml` + `packages/<id>/codecs.wasm` | the codec ids a package declares (`[[builtin]]`: id, module, contract `1.0`, capabilities) and the module it ships | the package's own module is what runs; an external declaration overrides a built-in with the same id |
| `src/adapter_codecs.rs` | the host side only: builds the codec registry from package declarations and runs modules in the `wasmi` sandbox (fuel and memory limits) | no game code; each codec is reached by its string id |
| `src/ui/…` | Saves panel (field view, raw view), Completion panel, Map view | calls `src/capabilities/` only |

`tests/architecture.rs` enforces the two boundary rules (M5), and that official
codecs stay sandboxed WebAssembly.

A codec change is done only when the module is rebuilt (the guest crate's
`README.md` has the commands) and copied into every package that declares it,
and the real-data rule passes against that rebuilt module. Three facts measured
on 2026-12-23 that a codec change must respect:

- Every package ships the same `codecs.wasm` (1.7 MB), holding every game's
  codecs. A fix to one game's codec ships a new module in every game package.
- The guest README copies its build to
  `crates/sa-mod-manager-builtin-codecs/modules/*.wasm`, which the binary
  embeds, and to every package module that ships the same guest build. The
  builtin modules and the packages now carry one identical build; the README
  gives the one-build copy commands.
- The Saints Row codecs are now shared: the guest calls
  `sa-mod-manager-volition-codecs`'s GEKV/DXT1 reader, VPP_PC v4 archive index
  and effective-file resolver (through its `FileSource` port, implemented over
  the host filesystem on the host and host imports in the guest), VPP_PC v6
  archive index and CTS navpoint parser instead of keeping second copies. The
  rebuilt module is installed in both embedded modules and package copies.

The rule "no global or static lookup" (XVPE §5b, A1) partly holds still: the
codec registry and strategy catalog are host-built values
(`PackageCatalogs`, built from the loaded packages or platform roots):
`CodecSet::from_catalogs` takes the codecs, and save-strategy resolution takes
the catalog. The plugin operation catalog is memoized on the host-loaded
`PackageSet` value rather than a separate static in
`src/capabilities/package_store.rs`. The game-discovery package registry
(`src/game/discovery.rs`) still keeps a process-wide `static` cache; M19
changed its invalidation to cover every file under a package root through the
shared `package_roots_signature`, so a running app sees edits inside a
package. Moving that registry cache to a host-built value remains a follow-up.

Packages are loaded at run time from, in order of precedence, the folders the
`package_roots` config key lists (configured; a local build points it at the
repository's `packages/`), `%APPDATA%\sa-mod-manager\packages\<id>\`
(installed) and `<executable folder>\packages\<id>\` (bundled; the release zip
ships the repository's `packages/` there). M17 adds the configured root and the
shipping. A package's `contract` is checked as MM-D20 says: older loads, newer
is refused as `Skew`, an unknown key under the host's own version is refused.

### `package.toml` (interim envelope; S6 replaces the envelope, S5 the payload)

```toml
id = "saints-row-2"
version = "0.1.0"
contract = "1.0-draft"
adapter = "saints-row-2"          # the open game id (GameAdapterId was removed 2026-12-20)
capabilities = ["save-layout", "progress", "world-map", "codecs", "launch", "deployment", "saves"]   # exactly the capability files present (M17); trimmed here
depends = ["volition-vpp >= 0.1.0"]   # shared, non-game packages only, by version range (MM-D18)
```

The real manifests also declare discovery, placement, load order, conflicts,
hazards, bootstrap and the other families each package ships; launch and
deployment are package data now, as the owner asked.

### Save-layout data (`save-layout.toml`, contract family G3b, MM-D24)

One file per package, one or more formats:

```toml
[[format]]
id = "bbsave"
match = { name_glob = "*.bbsave", size = 240472 }
struct_size = 0x3AC00            # optional; bytes past the end of the file read as zero
endian = "little"

[[format.anchor]]                # optional; for formats framed by markers (GTA SA)
id = "block"
marker = "BLOCK"                 # ASCII bytes searched in order
position = "after"               # the anchor is the byte after the marker

[format.checksum]
algorithm = "crc32"              # "crc32" or "sum32" (u32 sum of the covered bytes)
reflected = true
polynomial = 0xEDB88320
init = 0
xor_out = 0
store = { at = 0x0, type = "u32" }
covers = { from = 0x4, to = "struct_end" }   # to: number, "file_end", "struct_end", or "store"

[[format.field]]
path = "player.cash"
at = 0xB4                        # or { anchor = "block", index = 16, plus = 0x148 } or { from_end = 4 }
type = "i32"                     # u8 u16 u32 i8 i16 i32 f32 bool8 bits ascii utf16le bytes
scale = 0.01
unit = "USD"
category = "player"
description = "Cash, stored in cents and clamped to ±2,000,000,000 cents."
confidence = "documented"        # verified | documented | inferred | unknown
source = "SR2-Decomp docs/analysis/55; owner saves 2026-12-14"
edit = { min = -2000000000, max = 2000000000 }   # absent: read-only
in_file_name = false             # true: an edit must also rename the file

[[format.array]]                  # illustrative: GTA SA's real block and offset come from the Rust reader (M7)
path = "collectibles.tags"
at = { anchor = "block", index = 13, plus = 0x0 }
count = 100                      # or { field = "<path of a count field>" }
stride = 1
element = { type = "bool8", category = "collectible" }

[[format.region]]                # named but not yet mapped field-by-field
path = "section.16.world_objects"
from = 0x39B88
to = 0x39C75
category = "collectible"
description = "Persistent world object bits (one per persistent chunk object)."
source = "SR2-Decomp 13"
```

Two additions, both from the 2026-12-15 audit:

- **`add` on an anchor-relative location** (M15). A block whose size varies
  places later fields after variable data, as GTA SA's script block does after
  its global variables:
  `at = { anchor = "block", index = 1, plus = 0x90a, add = [ { field = "script.globals_bytes", mul = 1 } ] }`.
  Each term adds `mul` (default 1) times the value of an integer field resolved
  before it. A term naming a field that is unknown, not an integer, not yet
  resolved, or that depends back on this location is refused when the layout
  loads.
- **`route` on a format** (M16). `route = true` sends the `saves inspect`,
  `get` and `patch` commands for that format through the interpreter. Without it
  (the default) only `saves layout`, `saves raw`, progress and the map read the
  layout, and the game's built-in reader keeps the saves commands (MM-D12).

Three more keys landed with M15 and the GTA V work; they are recorded here as
built (review of 2026-12-16):

- **`decode` on a format**: `decode = "gta-v.save"` names a codec that turns
  the stored file into the bytes the layout describes (GTA V's AES-256 body)
  before interpretation; the raw view shows the decoded bytes. The codec runs
  as sandboxed WebAssembly (OD1); the key is found at run time in the owner's
  own executable (OD4).
- **`count = { field = "<path>", divisor = N }`**: a field-driven count divided
  by `N` (a stored byte length turned into an element count).
- **`count = { until_next = true, trailing = N, divisor = M }`**: the elements
  run from the array's start to the next occurrence of its anchor, less `N`
  trailing bytes, divided by `M`. Only for anchored arrays (GTA SA's ENEX
  records).

The interpreter produces an **annotated layout**: every field with its path,
byte range, type, raw bytes, decoded value, unit, category, description,
confidence and source; every region; the checksum's covered range, stored
value and recomputed value; and the unmapped ranges. The raw view, the field
editor, the checklist and the map all read this one structure.

### Progress data (`progress.toml`, family G8, MM-D25)

```toml
[game_percent]
field = "progress.percent_complete"   # the game's own figure, shown beside the true %

[[category]]
id = "cds"
name = "CDs"
items = { from = "codec", codec = "saints-row-2.cts-navpoints", file = "cds_sr2_city.cts", prefix = "cds_sr2_city_" }
state = { array = "collectibles.cds" }   # one element per item, in item order

[[category]]
id = "tags"
name = "Tags"
items = { count = 100, id_format = "tag-{:03}" }
state = { array = "collectibles.tags" }
```

Forms as built (review of 2026-12-16):

- `game_percent = { field = "<path>" }` reads a number;
  `{ field = "header.title", extract = "percent" }` takes the `(33.7%)` out of a
  text field (GTA V's save title).
- `state = { array = "<path>" }` (an element per item, truthy),
  `{ array, field = "<element field>" }`, and either `equals = <value>` or
  `at_least = <value>` (never both) for the done test.
- `state = { count_field = "<path>" }`: the game stores only how many are done
  (GTA SA's collectible stats, GTA IV's pigeons). As built, the engine marks
  the first `count` items done, which puts false done and missing marks on
  specific map markers. M19 changes this: the category reports `count / total`,
  and each item is `unknown`. A per-item source is preferred whenever the save
  has one.

Totals come from the package data or from a codec reading the **effective**
game files (mods included; GOTR's files count). The engine reports, per
category, `done / total` with the missing item ids and names; overall true %
with every item weighted equally, and again with every category weighted
equally; and the game's own percentage.

### World-map data (`world-map.toml`, family G9, MM-D26)

```toml
[image]
source = { codec = "gta-sa.radar-tiles", grid = [12, 12] }   # or { codec = "…", name = "<texture>" } or { owner_file = true }
[transform]
world_min = [-3000.0, -3000.0]
world_max = [3000.0, 3000.0]
image_y_down = true
calibration = []                 # optional { world = [x, y], pixel = [u, v] } pairs; two or more fit an affine transform
[[layer]]
category = "tags"                # a progress category; markers carry its items' positions
position = { codec = "gta-sa.tag-positions" }
```

A transform needs either sourced `world_min`/`world_max` (with the source in a
comment) or two or more `calibration` pairs. Without either, the map is
**uncalibrated**: it shows the image and lists every marker with its state, but
draws none and says why. Placeholder bounds are not allowed (M14, OD6).

The host renders a tile pyramid cached under
`<game>\.sa-mod-manager\cache\map\<source identity>\`, never shipped or
committed; draws markers by category with done/missing state from the progress
engine; offers search, "only missing", per-category counts, and a deep link
`sa-mod-manager map --marker <package>:<category>:<item>`.

### Save sync

- The default save is the newest save of the active profile: the live save
  folder while a managed session runs, otherwise the active revision of the
  profile's save set (its vault).
- A watcher on the game's save roots (G3 save locations) and on the save-set
  object store re-reads the save and refreshes the checklist and map after a
  write settles (debounced about one second). No manual check-offs.
- An item a game does not record shows as `unknown` with the reason; only those
  can be marked by hand, and hand marks are stored apart from save-derived state.

### Raw view

Hex and text columns (ASCII or UTF-16) with offsets; background colour per
category, deeper for nested fields; unmapped bytes neutral; the checksum and
its covered range marked; a field tree beside it (select a field to outline its
bytes, select a byte to select its field); hover with path, type, value,
description and confidence; a numeric inspector for the bytes under the cursor.
**Diff mode** between two saves or vault revisions highlights changed bytes,
lists the fields they belong to, and flags changed **unmapped** ranges (the way
to discover new fields: save, change one thing in game, save, diff). Search by
value (in its stored form, e.g. cents), field path or byte pattern.

## Owner decisions (DeepSeek stops at these; Fable or the owner decides)

- **OD1, module runtime (MM-D19, XVPE §11). Resolved:** the architecture
  review of 2026-12-18 (P4, `docs/plans/architecture-review-2026-12-18.md`)
  chose sandboxed WebAssembly under `wasmi`; every official codec runs that way
  since 2026-12-21. Still open for the owner: whether each game package should
  ship only its own codecs instead of the shared all-games module.
- **OD2, high-resolution map imagery for GTA SA.** The stock radar tiles are
  about 1536 px wide. Until decided, M11 ships with them as the image source.
- **OD3, game-derived data in the repository.** This repository is public.
  Default: positions and totals are read from the user's install at run time;
  only hand-written names, how-to text and checklist structure are committed.
  Never commit a map image, a texture, a save or a game file.
- **OD4, GTA V encryption.** Any key is derived at run time from the user's own
  game files and never committed; only a fingerprint to find it may be (as the
  `gta-v.save` codec does). The same rule covers archive keys a GTA V map image
  would need (M24).
- **OD5, editing completion %.** `+0x78` in a Saints Row 2 save stays read-only
  until the owner confirms in game, on a copy, what loading restores.
- **OD6, the Saints Row 2 map transform.** The world-to-pause-map transform is
  in engine code (packfiles page, open question 1). Until it is found in
  SR2-Decomp and cited, or the owner supplies two or more calibration pairs
  (landmarks read in game), the Saints Row 2 map is uncalibrated. Never fit the
  bounds to the extent of the CD positions.
- **OD7, routing GTA SA saves through the interpreter.** GTA SA's `.b` saves
  keep the Rust reader for the saves commands until M15's real-save parity
  passes and the owner agrees to switch (setting `route = true`).
- **OD8, packages that landed without a step.** GTA IV, GTA V and Saints Row 3
  packages were committed on 2026-12-15 without a step on this page; each
  commit records a real-data check. GTA IV and GTA V are games the owner named,
  and M24 continues them. Saints Row 3 is not; it is kept and tested but gets
  no further work until the owner asks for it.

## Audit 2026-12-15 (Fable)

All tests passed (1,507 library tests plus every integration suite), and the
boundary rules held: no game names in `src/capabilities/`, no global lookups,
synthetic fixtures only, the GTA SA Rust reader unchanged. Saints Row 2 save
reading is right on real saves (tonight's save: 46%, $61,791, CRC ok; the
M8 real-save check passes), and the raw HTML is self-contained. Measured on the
owner's real data, these failed:

1. **M12's codecs read invented formats.** The archive reader expects a `VPPC`
   magic and a `packfiles\pc` folder. Real archives start `CE 0A 89 51`
   (version 4) and sit in the game folder. The texture reader expects `PEGC`;
   real textures are `GEKV` version 10, split into `.peg_pc` and `.g_peg_pc`.
   The CD reader takes the name token after `$Navpoint` as `:`, and fails on
   `$Pos: <x y z>`, so it finds no CDs even in a loose file. `progress` and
   `map` fail for Saints Row 2 with a misleading "unknown item codec" error.
   M12's predicate ("on synthetic archives") allowed this: the fixtures were
   written in the same invented formats. Inventing a format should have stopped
   the step.
2. **M7's parity fails on real saves.** The GTA SA layout anchors the script
   block's later fields at fixed offsets, but they follow the variable-size
   global variables. On the owner's `GTASAsf1.b` it reads a thread count of
   1,508,917,726. M7 required an opt-in real-save run; it fails, so it was not
   run.
3. **M8 routed GTA SA saves through the interpreter.** M8 asked for `.bbsave`
   only, and MM-D12 keeps the GTA SA reader. With the packages loaded,
   `saves inspect` and `saves get` fail on the owner's real GTA SA save.
4. **Nothing ships the packages.** No root holds them on the owner's machine,
   so `packages` prints nothing; the release zip leaves them out. With no
   package, a `.bbsave` falls through to the GTA SA reader and prints
   "checksum: mismatch" and zeroed values. (A plan gap: no step covered it.)
5. Minor: both `package.toml` files declare only `save-layout` although both
   ship progress and map data; the Saints Row 2 map uses placeholder ±1 bounds;
   a `scale = 0.01` value prints as `61791.0`.

No step authorizes packages for GTA IV, GTA V or any other game yet; such a
package needs a step on this page first.

## Review 2026-12-16 (Fable)

Tests: 1,666 pass; clippy has warnings only. Measured on the owner's saves and
installs:

- **Done and verified:** M14 (Saints Row 2: 50 CDs from `common.vpp_pc` in the
  Steam folder and from the loose original-locations file in the `full`
  environment; the 2048 × 2048 pause map decodes; the map reports itself
  uncalibrated), M15 (GTA SA parity on both real saves), M17 (packages ship and
  are found through `package_roots`). Each commit names its real-data check.
- **Not started:** M16 (with packages loaded, `saves inspect` on a GTA SA save
  prints the layout instead of name, money and missions; without them a
  `.bbsave` still falls through to the GTA SA reader) and M18.
- **Landed without a step** (OD8): GTA IV (89 fields; stunt jumps, pigeons,
  most wanted), GTA V (AES body decoded with a run-time key; title and its
  percentage only), Saints Row 3 (layout, checklist, pause map), and decoded
  map images in the map model and panel.
- **Not usable by the owner yet:** the Steam launcher's build
  (`target\release`) predates M5, and the owner's `package_roots` is empty, so
  the app shows none of this. M18 ends with both fixed, with the owner's OK.

Against what the owner asked for (top of this page):

1. **Viewer and editor for every game:** only on the command line. The app's
   Save Editor opens every file with the GTA SA reader. Editable: GTA SA (its
   built-in editor), Saints Row 2 cash, GTA IV money, health and armor (M20).
2. **Raw view:** `saves raw --html` works for every package; in the app it is
   reachable only through the GTA SA editor (M20).
3. **True 100%:** collectibles only. GTA SA counts tags (95/100) and unique
   stunt jumps (2/70), which agree with the Rust reader. Snapshots, horseshoes
   and oysters read stat indices with no cited source and show 0/50, while
   nearby stats on the owner's save read 50 and 11 (M23). Saints Row 2 lists 50
   CDs, all `unknown`, because their save state is unmapped (M22). Missions,
   activities, diversions, strongholds, races, territories and cribs are not
   counted for any game (M22, M23).
4. **IGN-style map:** the Map panel is a fixed 420 × 300 canvas with no pan or
   zoom, the square image stretched to it, and markers as a text list. The tile
   cache is built but unused, the deep link is command line only, and GTA IV
   and GTA V have no map (M21, M24).
5. **Synced from saves:** no. The save watcher is built but unused; the panels
   need a typed path. The default save is wrong for Saints Row 2 (the stale
   pre-session save in the live folder, 36%, not the vault's newest, 48%) and
   for GTA V Enhanced (a legacy-profile save from March, not today's Enhanced
   save) (M19).

## Steps

Each step is one commit (explicit paths). The predicate must pass, plus the
repository gates: `cargo test`, `cargo clippy --all-targets`, and no new
finding from the Rust gate checks (`gates/rust.json`) in the changed files.
Never run `cargo fmt`. MM-D12 holds throughout: existing commands and the
existing GTA SA save reader keep their behaviour; new behaviour is new commands
and new panels.

**Done means it works on the owner's real data** (added after the 2026-12-15
audit):

- Every step that reads saves or game files has an opt-in real-data check: an
  environment variable naming a folder of save copies or an install. Before the
  commit, run it on the owner's machine, read-only. Copy saves to
  `F:\build\<step>-real-data\` first (never read the live save folder for a
  test, never copy into the repository), and delete the copies afterwards.
- The commit message names each real-data check, how many files it covered
  and its result. A skipped or failing check means the step is not done:
  stop and report.
- Synthetic test files use the real format's framing (magic, version, header
  and section layout) with made-up content, built by a test helper from
  literals. A second, invented format kept for tests is forbidden.
- A format detail no page under `docs/formats/` documents is a stop, not a
  guess. Measure it read-only, add it to the format page with its confidence
  and evidence, then use it.

### M5 - package loading and the boundary guard

- *Territory:* `src/capabilities.rs` (new facade) and `src/capabilities/package_store.rs`;
  `packages/gta-sa/package.toml`, `packages/saints-row-2/package.toml` (new);
  `tests/architecture.rs`; `src/lib.rs` (module declaration only).
- *Required:*
  - Load `package.toml` from the two roots above, listing directories in
    sorted order; installed overrides bundled by `id`; check `contract` as
    MM-D20 says (`Loaded`, `Rejected` with the reason, `Skew` naming both
    versions); find a package by the typed `GameAdapterId`, never by a name
    assembled from strings.
  - Compute each loaded package's content identity with
    `sa-mod-manager-content-identity`'s tree digest. Every later output (the
    annotated layout, progress report, map) records the id, version and
    identity of each package it used (MM-D19, determinism).
  - The loaded set is a value returned to the caller and passed on; no global
    or static package registry (XVPE §5b, A1).
  - `sa-mod-manager packages [--json]` lists each package with its source
    root, version, contract and capabilities.
  - `tests/architecture.rs`: no file under `src/capabilities/` contains an
    adapter id or a game name (gta, san andreas, saints row, sr2, rage,
    liberty, …) or refers to `adapter_codecs` except through the registry
    type; no `packages/<a>/` file names another game's package id.
- *Forbidden:* reading package data from anywhere but these roots; a default
  package when none matches; embedding package files in the binary.
- *Predicate:* `cargo test package_store`; `cargo test --test architecture`.

### M6 - the save-layout interpreter and checksum family

- *Territory:* `src/capabilities/save_layout.rs` and its folder (schema types,
  interpreter, checksum, annotated layout); `src/cli/` (new subcommand only).
- *Required:*
  - Parse `save-layout.toml` exactly as specified above; refuse unknown keys
    (MM-D20); refuse overlapping fields inside one array element.
  - Resolve `at` (absolute, `{ anchor, index, plus }`, `{ from_end }`),
    arrays (fixed or field-driven count, stride, element fields), every listed
    type, bits, scale and unit.
  - Checksums: `crc32` (polynomial, reflected, init, xor_out, `struct_end`
    zero padding) and `sum32`; verify on read, recompute on write.
  - `sa-mod-manager saves layout <file> [--json]` prints the annotated layout.
  - Unit tests on synthetic byte buffers built in the test (inputs may be
    constructed; **expected values are literals**).
- *Forbidden:* any game knowledge in this module; computing an expected value
  at test time.
- *Predicate:* `cargo test save_layout` (nonzero count).

### M7 - GTA SA's save layout as data, at parity with the Rust reader

- *Territory:* `packages/gta-sa/save-layout.toml`, `packages/gta-sa/fixtures/`;
  a new test file beside `src/workspace/sa_save/tests.rs`.
- *Required:*
  - Express the fields the existing reader (`src/workspace/sa_save/`) resolves
    as data: the `BLOCK` anchor, the block-relative family tables, count-indexed
    arrays, and the `sum32` checksum stored in the last 4 bytes.
  - A parity test: for every address the Rust reader resolves on the synthetic
    sample save (`save_inspect/sample_save.rs`), the data interpreter yields the
    same byte offset, kind and decoded value.
  - An opt-in check against real saves: when `SA_MOD_MANAGER_REAL_SA_SAVES`
    names a folder, the same comparison runs over every save in it; otherwise
    the test reports that it was skipped.
- *Forbidden:* changing or removing the Rust reader (it is the oracle); copying
  real saves into the repository.
- *Predicate:* `cargo test sa_layout_parity`.
- *Reopened 2026-12-15:* the real-save run fails; M15 completes this step.

### M8 - Saints Row 2 save layout, view and safe edits

- *Territory:* `packages/saints-row-2/save-layout.toml`,
  `packages/saints-row-2/fixtures/`; `src/cli/` (saves routing by adapter).
- *Required:*
  - The fields and regions in `docs/formats/saints-row-2-save.md` with their
    confidence and source; `player.cash` editable; `progress.percent_complete`
    read-only (OD5); the CRC32 declaration exactly as documented.
  - Synthetic fixtures: a zero struct with a few fields set and the CRC stored;
    expected CRCs, cash and dates written as literals.
  - `saves inspect|get` on a `.bbsave` go through the layout interpreter;
    `saves patch <file> --set player.cash=<dollars>` writes to `--output` or in
    place after a verified backup (the GTA SA editor's rules), recomputes the
    CRC, and renames the file when an `in_file_name` field changed.
  - An opt-in check over real saves (`SA_MOD_MANAGER_REAL_SR2_SAVES`) that
    every stored CRC verifies.
- *Forbidden:* editing an `inferred` field; committing a real save.
- *Predicate:* `cargo test sr2_save_layout`; `cargo test --test smoke_saves`
  if a smoke test is added.
- *Reopened 2026-12-15:* GTA SA saves were routed too, against MM-D12; M16
  corrects the routing.

### M9 - the raw view

- *Territory:* `src/capabilities/raw_view.rs` and folder; `src/cli/`;
  `src/ui/` (a Raw tab in the Saves panel).
- *Required:* everything in "Raw view" above. CLI: `sa-mod-manager saves raw
  <file> [--diff <file>] [--html <out.html>]`; the HTML is a self-contained
  page (no network) with the colours, the field list and the diff. UI: the
  same view in the Saves panel.
- *Forbidden:* raw byte editing (edits go through the field editor).
- *Predicate:* `cargo test raw_view`; the HTML for a fixture contains one
  highlighted span per field (asserted by count).

### M10 - the progress engine and GTA SA's checklist

- *Territory:* `src/capabilities/progress.rs` and folder; `packages/gta-sa/progress.toml`;
  `src/cli/`; `src/ui/` (a Completion panel).
- *Required:* the engine as specified; GTA SA categories for tags (100),
  snapshots (50), horseshoes (50), oysters (50) and unique stunt jumps (70),
  state from the M7 layout (the save fields the existing `saves preset`
  tags-complete and stunt-jumps-complete edits touch); `sa-mod-manager
  progress [<save>] [--json]`.
- *Forbidden:* manual marks for items the save records.
- *Predicate:* `cargo test progress`; a fixture save with known sprayed tags
  reports the literal counts.

### M11 - the world map and save sync

- *Territory:* `src/capabilities/world_map.rs` and folder (model, transform,
  tile cache, save watcher); `src/adapter_codecs.rs`, `src/adapter_codecs/gta_sa/`
  (radar tiles from `models/gta3.img`; tag/snapshot/horseshoe/oyster/jump
  positions from the game files); `packages/gta-sa/world-map.toml`; `src/ui/`
  (a Map view); `src/cli/` (`map --marker`).
- *Required:* everything in "World-map data" and "Save sync" above, with the
  radar tiles as GTA SA's image until OD2.
- *Forbidden:* committing extracted images or positions (OD3); polling faster
  than the debounce.
- *Predicate:* `cargo test world_map` (transform round-trips at literal points;
  the cache key changes when a source file changes).

### M12 - Saints Row 2 codecs, checklist and map

- *Territory:* `src/adapter_codecs/saints_row_2/` (`.vpp_pc` packfile, `.cts`
  navpoints, `.peg_pc` texture); `packages/saints-row-2/progress.toml`,
  `packages/saints-row-2/world-map.toml`.
- *Required:* read the effective files (patch archive, loose files) as the game
  would; CDs first; the other categories as their save state is mapped (open
  question 2 in the format page). The transform from the game's pause-map
  bounds, or calibration.
- *Forbidden:* guessing a field the format page does not document; it waits.
- *Predicate:* `cargo test sr2_codecs` on synthetic archives.
- *Reopened 2026-12-15:* the codecs read invented formats; M14 replaces them.

### M13 - GTA IV and GTA V research (documents only)

- *Territory:* `docs/formats/gta-iv-save.md`, `docs/formats/gta-v-save.md` (new).
- *Required:* for each: save location and naming, framing, checksum,
  encryption (V), where each collectible and progress item's state lives, the
  map image and world bounds; every fact with its source and confidence.
- *Forbidden:* code; committing keys or saves (OD4).
- *Predicate:* the documents exist and cite a source for every fact.

M14 to M18 correct the 2026-12-15 audit's findings. M14 (`1b681c32`), M15
(`9787caf7`) and M17 (`746012c4`) are done and verified (review of
2026-12-16); M16 and M18 are open. M19 to M24 follow.

### M14 - Saints Row 2 codecs on the real formats (replaces M12's codecs)

- *Territory:* `src/adapter_codecs/saints_row_2/`; `src/adapter_codecs.rs`
  (passing the effective root and image name only);
  `packages/saints-row-2/progress.toml` and `world-map.toml`;
  `src/cli/progress.rs`, `src/cli/map.rs`,
  `src/ui/san_andreas_mod_ui/completion_panel.rs` and `map_panel.rs` (choice
  of game root only); `src/capabilities/world_map/` (the image source's
  `name` key and the uncalibrated state only);
  `docs/formats/saints-row-2-packfiles.md` (corrections with evidence only).
- *Required:*
  - Read `.vpp_pc` version 4 exactly as the packfiles page documents. Refuse
    anything else with an error that names the file and the reason: a wrong
    magic or version, or a compressed entry (`0x16C` not `0xFFFFFFFF`, or an
    entry whose compressed size is set).
  - Archives are found in the game folder. Effective-file precedence: loose
    under `Mods\`, then `patch.vpp_pc`, then the base archives, as the page
    records.
  - The game root the codecs read is the active profile's environment root
    (`environment_root`, `src/workspace/cow/deployment_paths.rs`) when that
    environment exists, otherwise the install. `--install` selects the
    install. The CLI and both panels choose the root the same way.
  - CTS: `$Navpoint:` with a quoted name; `$Pos: <x y z>`; the map plane is
    x/z.
  - Texture: the image is named in `world-map.toml`
    (`source = { codec = "saints-row-2.peg-pc", name = "ui_map_world_city" }`),
    read from the `GEKV` version 10 header in `<name>.peg_pc` and the pixel
    data in `<name>.g_peg_pc`, and DXT1 (format `400`) decoded. Any other
    pixel format is refused with an error until the page documents it.
  - A codec failure reports its cause (file not found in loose files or
    archives, not a version 4 packfile, unsupported pixel format). "Unknown
    codec" is reported only for a codec id the set does not register.
  - Remove the placeholder `world_min`/`world_max`; the Saints Row 2 map is
    uncalibrated until OD6 is decided.
- *Real-data check:* `SA_MOD_MANAGER_REAL_SR2_ROOTS` lists game roots. For
  each, print the effective source of `cds_sr2_city.cts`, the CD count, and
  the decoded map size; assert 50 CDs and a 2048 × 2048 image. On the owner's
  machine the expected sources are:
  - the Steam folder: `common.vpp_pc`;
  - the `full` environment: the loose `Mods\cds_sr2_city.cts`, sha256 starting
    `fd321f9e`.
- *Forbidden:* the `VPPC` and `PEGC` layouts anywhere, product or test code;
  finding the map texture by searching names for "map"; bounds fitted to
  marker positions; committing any extracted file, texture or image (OD3).
- *Predicate:* `cargo test sr2_codecs`, and the real-data check.

### M15 - GTA SA's layout at parity on real saves (completes M7)

- *Territory:* `packages/gta-sa/save-layout.toml`;
  `src/capabilities/save_layout/` (the `add` location term only);
  `src/workspace/sa_save/layout_parity.rs`.
- *Required:*
  - The `add` term exactly as the save-layout section specifies, with its
    refusals tested.
  - Every script-block location after the global variables adds the globals
    size; any other variable-size block found by the real-save run gets the
    same treatment.
  - On a mismatch the parity test names the save, the address, and both
    values; it does not panic on an `expect`.
- *Real-data check:* `SA_MOD_MANAGER_REAL_SA_SAVES` names a folder holding
  copies of the owner's `GTASAsf1.b` and `GTASAsf2.b`; every address the Rust
  reader resolves matches in offset, kind and value.
- *Forbidden:* changing the Rust reader (the oracle); skipping addresses or
  loosening value equality to pass.
- *Predicate:* `cargo test sa_layout_parity`, and the real-data check.

### M16 - saves routing by format (corrects M8)

- *Territory:* `src/cli/saves.rs`, `src/cli/saves/` (routing, inspect, fields,
  value display); `src/capabilities/save_layout/` (the `route` key only);
  `packages/saints-row-2/save-layout.toml` (`route = true`).
- *Required:*
  - The saves commands (`inspect`, `get`, `patch`) go through the
    interpreter only for a format with `route = true`. GTA SA's `.b` keeps the
    Rust reader for every saves command, with or without packages loaded
    (MM-D12, OD7).
  - A `.bbsave` with no loaded package that matches it is refused with an
    error naming the package id and the roots searched. It never falls through
    to the GTA SA reader.
  - A value with `scale = 0.01` prints with two decimals (`61791.00`).
- *Real-data check:* with packages loaded, `saves inspect` on copies of the
  owner's GTA SA saves prints the same name, money and mission count as with no
  packages; with no packages, a `.bbsave` gets the refusal; with packages, the
  owner's `.bbsave` copies print a verified CRC.
- *Forbidden:* choosing a reader from the file name or size outside the
  package `match` rules; setting `route = true` for GTA SA (OD7).
- *Predicate:* `cargo test sr2_save_layout`, `cargo test --test smoke_saves`,
  and the real-data check.

### M17 - shipping and finding the packages

- *Territory:* `.github/workflows/ci.yml` (the release zip);
  `src/capabilities/package_store.rs`; `src/cli/packages.rs`; `src/settings/`
  (the `package_roots` key); `packages/*/package.toml`; `README.md` (one
  paragraph on package roots).
- *Required:*
  - The release zip holds `packages\<id>\` beside `sa-mod-manager.exe`, without
    the `fixtures\` folders.
  - A `package_roots` config key (a list of folders) is searched before the
    installed and bundled roots, so a local build can point at the
    repository's `packages/` and a package edit needs no rebuild. `packages`
    shows each package's source (configured, installed, bundled) and any
    package it shadows.
  - With nothing loaded, `packages` prints the roots it searched and how to
    add one, instead of empty output.
  - A `package.toml`'s `capabilities` must name exactly the capability files
    present. A file without its capability, or a capability without its file,
    is refused like an unknown key (MM-D20). Both packages declare
    `save-layout`, `progress` and `world-map`.
- *Real-data check:* with a scratch config (`--config`, so the owner's config
  is unchanged) whose `package_roots` names the repository's `packages/`,
  `packages` lists `gta-sa` and `saints-row-2` with three capabilities each.
  Running the release step's `Compress-Archive` into `F:\build\` gives a zip
  holding `packages\gta-sa\package.toml` and no `fixtures\`.
- *Forbidden:* embedding package data in the binary (`include_str!`,
  `include_bytes!`, `build.rs`), which would make a game update need a host
  rebuild; copying packages anywhere at run time.
- *Predicate:* `cargo test package_store`, `cargo test --test architecture`,
  and the real-data check.

### M18 - end-to-end acceptance on the owner's data

- *Territory:* `tests/real_data.rs` (new, opt-in), plus any fix the run exposes
  that lies inside M14 to M17's territory. Anything else is a stop.
- *Required:* with the M14 to M17 environment variables set and a scratch
  config pointing `package_roots` at the repository's `packages/`, run the
  built binary on copies of the owner's saves and check:
  - Saints Row 2: `saves layout` verifies every CRC. `progress` reports 50 CDs,
    each `unknown` because their save state is unmapped (format page, open
    question 2), and a game percentage equal to the save's `+0x78` value.
    `map --json` lists 50 CD markers and says uncalibrated.
  - GTA SA: `progress` evaluates every category in `progress.toml` with
    totals from the package. `map --json` places markers with done or missing
    state from the save.
  - GTA IV, GTA V and Saints Row 3 (OD8): `saves layout` verifies each
    checksum; GTA V decrypts with the key from the owner's own executable and
    reports the title's percentage; `progress` evaluates without error.
  - The Completion and Map panels show the same numbers as the CLI for the
    same save; check them with a screenshot of each panel.
  - Last, report to the owner the two actions that make this visible in the
    app: rebuilding `target\release` (the Steam launcher's build) and setting
    `package_roots` to the repository's `packages\`. Do neither without the
    owner's OK.
- *Forbidden:* committing a save, a screenshot or a game-derived image.
- *Predicate:* `cargo test --test real_data`, run with the variables set and
  with them unset (it then reports each check as skipped).

### M19 - default save, live sync and honest counts

- *Territory:* the default-save resolution used by `src/cli/progress.rs`,
  `src/cli/map.rs` and both panels (one shared function in
  `src/capabilities/` or `src/workspace/saves/`);
  `src/capabilities/world_map/watcher.rs`;
  `src/ui/san_andreas_mod_ui/completion_panel.rs` and `map_panel.rs`;
  `src/capabilities/progress/report.rs` (count states only);
  `src/adapter_codecs.rs` and `src/capabilities/package_store.rs` (the three
  `static` caches only).
- *Required:*
  - One default-save rule everywhere, as "Save sync" says: the newest save in
    the live folder while a managed session runs; otherwise the newest save of
    the profile's save set (its vault revision, read from the object store);
    otherwise the newest in the live save root. The save root follows the
    install's variant (GTA V Enhanced reads
    `Documents\Rockstar Games\GTAV Enhanced\Profiles\<id>\`).
  - The Completion and Map panels load the default save when opened, show
    which save they read, and keep a field to pick another.
  - The watcher (save roots and the save-set object store) refreshes both
    panels after a write settles (about one second). A write in progress is
    never read half-written: re-read only after the size and time stay
    unchanged across the debounce.
  - Count states (`count_field`): the category reports `count / total`; each
    item is `unknown` with the reason "the save stores only a count"; markers
    are drawn in a neutral colour.
  - Replace the three process-wide `static` caches (codec registry, plugin
    catalog, strategy catalog) with values the host builds and passes, as A1
    requires. They are rebuilt when any file in a package changes, not only
    when a root folder's own timestamp does.
- *Real-data check:* on the owner's machine, with no session running:
  - Saints Row 2's default is a save from the newest `vault-full` revision, not
    the live folder's pre-session save;
  - GTA V Enhanced's default is the newest `SGTA5*` under the Enhanced
    profile;
  - GTA SA's default is the newest `GTASAsf*.b`.

  Then copy a save into a scratch save root and confirm the panel refreshes
  without a click. With the app open on a configured package root, edit a
  package's `progress.toml` and confirm the next load uses the edit.
- *Forbidden:* writing to the vault, the object store or the live folder
  while reading; materializing a vault revision into the live folder in order
  to read it.
- *Predicate:* `cargo test default_save`, `cargo test save_watcher`, and the
  real-data check.

### M20 - the Saves panel for every package game

- *Territory:* `src/ui/views/save_editor.rs` and `src/ui/views/save_editor/`;
  `src/ui/san_andreas_mod_ui/save_editor.rs` and `save_panel.rs`; the shared
  edit path in `src/cli/saves/` (moved out of the CLI only if both need it,
  without changing its rules).
- *Required:*
  - A save whose package format matches opens in a package view: a field tree
    from the annotated layout (path, value, unit, confidence, source, byte
    range), the regions, the checksum state, and the raw tab.
  - Editable fields (`edit` bounds; never `inferred` or `unknown`) are staged
    and applied through the same code as `saves patch`: write a copy or the
    original after a verified backup, recompute the checksum, rename the file
    when an `in_file_name` field changed, re-read and verify.
  - GTA SA keeps the built-in editor (OD7), with the package raw tab beside it
    as now. A file no package matches gets M16's refusal, never the GTA SA
    reader.
- *Real-data check:* on copies, open the owner's Saints Row 2, GTA IV, GTA V
  and Saints Row 3 saves in the panel. Change Saints Row 2 cash on a copy and
  confirm the CRC verifies and `saves layout` reads the new value. Screenshot
  each view; do not commit the screenshots.
- *Forbidden:* an edit without a verified backup or a separate output; any
  edit of a field whose confidence is `inferred` or `unknown`.
- *Predicate:* `cargo test save_editor`, and the real-data check.

### M21 - the Map view (IGN-style)

- *Territory:* `src/ui/views/map_view.rs`, `src/ui/san_andreas_mod_ui/map_panel.rs`;
  `src/capabilities/world_map/` (transform, tile cache use, calibration
  store); `src/cli/map.rs` (the deep link only).
- *Required:*
  - The map fills the panel at the image's own aspect ratio. Drag pans; the
    wheel zooms about the cursor. Tiles come from the tile cache for the zoom
    level, built on first use under
    `<game>\.sa-mod-manager\cache\map\<source identity>\`.
  - A category sidebar: each category with `done / total` and a show/hide
    toggle; search; "only missing". Clicking a marker or a list row selects it
    and shows its name, state, world position and how-to text when the package
    has it. Markers are coloured done, missing or unknown.
  - The transform uses calibration pairs when present (two pairs fit scale and
    offset, three or more a full affine fit), otherwise sourced bounds. An
    uncalibrated map shows the image and the list but draws no markers.
  - A calibration mode for OD6: pick a marker with a known world position,
    click where it belongs on the image, repeat. Pairs are stored per user
    under `<game>\.sa-mod-manager\cache\map\calibration.toml`, never in the
    package or the repository, and can be cleared.
  - Deep link: `sa-mod-manager map --marker <package>:<category>:<item> --open`
    opens the app's Map tab centred on that marker.
- *Real-data check:* on the owner's GTA SA save, the Grove Street tags land in
  Ganton on the radar image, and two more markers at places you name in the
  commit land where those places are. On Saints Row 2, the map stays
  uncalibrated until pairs exist, then draws all 50 CDs. Screenshot each; do
  not commit them.
- *Forbidden:* fitting bounds to the extent of the markers; writing
  calibration into a package; committing any map image or tile.
- *Predicate:* `cargo test world_map`, and the real-data check.

### M22 - Saints Row 2 progress state, mapped with the owner

- *Territory:* `docs/formats/saints-row-2-save.md`;
  `packages/saints-row-2/save-layout.toml` and `progress.toml`. No engine code.
- *Required:*
  - Map, in this order, where the save records: each CD; each activity and
    diversion and its level; strongholds and story missions; cribs;
    territories (format page, open question 2). SR2-Decomp's save analysis is
    the starting point.
  - Each mapping comes from save pairs the owner makes around one in-game
    change: save, collect one CD, save. Use `saves raw --diff` on copies, and
    confirm with a second, different change before recording it.
  - For each category, a total read from the effective game files where they
    hold it, otherwise a hand-written total with its source (OD3).
  - Before playing, write the owner a short list of the exact save pairs
    needed, one line each, and wait for them.
- *Forbidden:* recording a mapping from a single diff; guessing a total.
- *Predicate:* the format page records each mapping with its two diffs;
  `progress` on the owner's newest save shows CDs as done or missing, not
  `unknown`.

### M23 - GTA SA's true 100%

- *Territory:* `packages/gta-sa/progress.toml`, `packages/gta-sa/save-layout.toml`;
  `docs/formats/` (a new `gta-sa-progress.md` for sources).
- *Required:*
  - Confirm or correct the stat indices for snapshots, horseshoes and oysters.
    Use a cited source (the stat list, or the increments in the owner's own
    `main.scm`) or the owner's save pair around one pickup. On the owner's
    save of 2026-12-16 those indices (`stats.int[149]`, `[159]`, `[161]`) read
    0, while `stats.int[109]`, `[110]`, `[112]`, `[122]` and `[124]` read 50
    and `stats.int[123]` reads 11.
  - Prefer per-item pickup state where the save has it, so markers are exact
    (M19's count rule applies otherwise).
  - Add the rest of a true 100%, each with its source: story and side
    missions, races, schools, territories, assets, and the game's own
    completion figure as `game_percent`.
- *Forbidden:* an index without a source or a measured diff.
- *Predicate:* `progress` on the owner's save agrees with the Rust reader for
  every category the reader also counts; every new category has its source in
  the page.

### M24 - GTA IV and GTA V maps and GTA V's checklist (research first)

- *Territory:* `docs/formats/gta-iv-save.md`, `docs/formats/gta-v-save.md`;
  then, after Fable reviews the pages, `packages/gta-iv/` and `packages/gta-v/`
  (including `codecs.toml` and the rebuilt `codecs.wasm`), and the codec source
  in `crates/sa-mod-manager-wasm-codec-guest/` and the game crates it links
  (`sa-mod-manager-gta-iv-save`, `sa-mod-manager-gta-v-codec`). Rebuild and copy
  the module as "Where things live" says.
- *Required:*
  - Document, with sources and confidence:
    - the map image in each install (archive, texture format, size) and its
      world bounds;
    - marker positions for each category (from game data files where
      possible);
    - for GTA V, where the decoded save body records each collectible and
      100% item.
  - Then the codecs and package data, following the real-data rule.
- *Forbidden:* committing a key (OD4), a texture or an extracted file (OD3);
  code before the pages are reviewed.
- *Predicate:* the pages cite a source for every fact; after review, each map
  decodes from the owner's install and `progress` reports per-item state for
  at least one GTA V category.

Launch and deployment are package data since the architecture review of
2026-12-18 (P2 and P3 in `docs/plans/architecture-review-2026-12-18.md`): each
game package ships `launch.toml`, `deployment.toml`, `discovery.toml` and the
rest, and shared, non-game packages carry what several games use.
