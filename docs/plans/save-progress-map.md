# Save layouts, raw view, completion and world maps

Status: designed 2026-12-14 (owner direction, MM-D23 to MM-D26); not started.

Authority:

- **XVPE program README §5c** (`f:/repos/xvpe/docs/plans/programs/mod-manager-adapter/README.md`)
  owns the contract families these features add (MM-D23 to MM-D26). If this
  page and §5c disagree, §5c wins and this page is corrected.
- [`xvpe-migration-plan.md`](xvpe-migration-plan.md) owns phase and gate order;
  its M5 to M13 are the steps below.
- [`../formats/saints-row-2-save.md`](../formats/saints-row-2-save.md) holds the
  Saints Row 2 save facts and their evidence.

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
| `src/adapter_codecs.rs` + `src/adapter_codecs/<game>/` | **code families** data cannot express (archive, texture and encrypted save formats): the interim stand-in for MM-D19's sandboxed modules | each codec has a string id; package data names the id; `adapter_codecs.rs` builds one `CodecSet` value at startup that the CLI and UI pass to the engines — no global or static lookup (XVPE §5b, A1) |
| `src/ui/…` | Saves panel (field view, raw view), Completion panel, Map view | calls `src/capabilities/` only |

`tests/architecture.rs` enforces the two boundary rules (M5).

Packages are loaded at run time from, in order of precedence,
`%APPDATA%\sa-mod-manager\packages\<id>\` (installed, overrides) and
`<executable folder>\packages\<id>\` (bundled). A package's `contract` is
checked as MM-D20 says: older loads, newer is refused as `Skew`, an unknown key
under the host's own version is refused.

### `package.toml` (interim envelope; S6 replaces the envelope, S5 the payload)

```toml
id = "saints-row-2"
version = "0.1.0"
contract = "1.0-draft"
adapter = "saints-row-2"          # the existing GameAdapterId string
capabilities = ["save-layout"]    # later "progress", "world-map"
depends = []                      # engine/developer packages by version range (MM-D18)
```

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

Totals come from the package data or from a codec reading the **effective**
game files (mods included; GOTR's files count). The engine reports, per
category, `done / total` with the missing item ids and names; overall true %
with every item weighted equally, and again with every category weighted
equally; and the game's own percentage.

### World-map data (`world-map.toml`, family G9, MM-D26)

```toml
[image]
source = { codec = "gta-sa.radar-tiles", grid = [12, 12] }   # or { owner_file = true }
[transform]
world_min = [-3000.0, -3000.0]
world_max = [3000.0, 3000.0]
image_y_down = true
calibration = []                 # optional { world = [x, y], pixel = [u, v] } pairs; two or more fit an affine transform
[[layer]]
category = "tags"                # a progress category; markers carry its items' positions
position = { codec = "gta-sa.tag-positions" }
```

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

- **OD1, module runtime (MM-D19, XVPE §11).** Until decided, code families are
  Rust codecs in `src/adapter_codecs/`. Moving them into sandboxed modules waits
  for the owner.
- **OD2, high-resolution map imagery for GTA SA.** The stock radar tiles are
  about 1536 px wide. Until decided, M11 ships with them as the image source.
- **OD3, game-derived data in the repository.** This repository is public.
  Default: positions and totals are read from the user's install at run time;
  only hand-written names, how-to text and checklist structure are committed.
  Never commit a map image, a texture, a save or a game file.
- **OD4, GTA V save encryption.** Any key is derived at run time from the
  user's own game files and never committed. Research (M13) first.
- **OD5, editing completion %.** `+0x78` in a Saints Row 2 save stays read-only
  until the owner confirms in game, on a copy, what loading restores.

## Steps

Each step is one commit (explicit paths). The predicate must pass, plus the
repository gates: `cargo test`, `cargo clippy --all-targets`, and no new
finding from the Rust gate checks (`gates/rust.json`) in the changed files.
Never run `cargo fmt`. MM-D12 holds throughout: existing commands and the
existing GTA SA save reader keep their behaviour; new behaviour is new commands
and new panels.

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

### M13 - GTA IV and GTA V research (documents only)

- *Territory:* `docs/formats/gta-iv-save.md`, `docs/formats/gta-v-save.md` (new).
- *Required:* for each: save location and naming, framing, checksum,
  encryption (V), where each collectible and progress item's state lives, the
  map image and world bounds; every fact with its source and confidence.
- *Forbidden:* code; committing keys or saves (OD4).
- *Predicate:* the documents exist and cite a source for every fact.

Launch and deployment move into the adapter packages through the existing M3
and M4 (GTA SA adapter package; engine and developer packages), unchanged by
this page.
