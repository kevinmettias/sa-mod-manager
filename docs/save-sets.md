# Save sets and managed save sessions

Save progression is managed independently of mod profiles. A **save set** is a
named progression with an immutable revision history; a **profile** may bind a
default save set, but neither entity owns the other. Several compatible profiles
can share a set, and one profile can switch between sets or branch a progression
for experimentation.

This is the initial implementation. It covers save-set storage, revisioning,
branching, transactional materialize/capture/restore, external-change detection,
cloud-path consent and crash recovery, plus derived (never in-place) semantic
GTA SA save edits and format-validated external evidence. It does not yet cover
runtime instrumentation, deterministic replay, or a full mission-attempt model;
attempts are represented by labelled revisions and carried into the experiment
record. Emulator save states are imported and identified, not interpreted or
restored. Native launches are shared by default; selecting a set for the next
launch runs the native launch inside a managed session. Managed launches from the
UI run in a background worker, so the interface stays responsive while the game
runs and the session is captured and restored when it exits.

## State layout

| Path | Contents |
|---|---|
| `save-sets/<name>/set.json` | Name, description, origin and timestamps. |
| `save-sets/<name>/index.json` | Revisions, the active revision, and the last live manifest. |
| `save-sets/<name>/revisions/<id>/` | `revision.json`; content lives in the shared object store. Older revisions may also have `roots/<n>/` copies (read as a fallback). |
| `save-sets/objects/<sha256>` | Content-addressed save files shared by every set and revision. |
| `sessions/<id>.json` | The save-session journal (written before live files change). |
| `sessions/<id>/pre/<n>/` | The pre-session live snapshot for each root. |
| `sessions/<id>/left/<n>/` | Saves that could not keep their place in the folder; the session's notes say why. |
| `save.lock` | Exclusive advisory lock for managed save sessions. |

Each revision records per-root manifests (relative path, SHA-256, bytes) and may
carry a user milestone `label` and `tags` (`saves set label`). File content is
stored once by SHA-256 in the shared object store, so identical saves across
revisions and sets are deduplicated; a revision written by an older build keeps
its `roots/` copies and is still materialized. When a captured/imported root
contains a checksum-valid GTA SA save, the revision also stores its semantic
metadata (slot, name, money, mission count) and both `saves set show` and the
Health revision list display it; invalid/edited saves are never guessed at.
`saves set gc [--dry-run]` moves
unreferenced objects to the manager trash, and also moves revision directories
that have no index entry (an interrupted capture) once their files are older
than a day; fresh ones may belong to a live writer. Materializing a revision verifies
every source object against its manifest hash *before* deleting or writing
anything in the target root, so a corrupt or missing object refuses the restore
with the live saves untouched. Labels are user-authored metadata for
future mission-attempt history, not inferred semantics, and they do not follow a
branch. `saves set diff <set> <rev-a> [rev-b]` compares two revisions from
their manifests (no save files are read): added, removed and changed paths per
root, paired by label when both sides are labelled, otherwise by position. With
no second revision it compares against the active one. When both revisions carry
GTA SA metadata, the CLI and Health diff also show money and mission-count
changes. Health → **Save sets and
sessions** offers the same comparison: **Revisions** lists a set’s revisions,
two are selected (From/To) and **Diff selected** shows the manifest changes. A mission attempt is representable today as a revision with a label and
tag (for example `label "Attempt 1"`, `tag mission`) plus `source=import` when it
comes from an external checkpoint or emulator state; a session's
`result_revision` links the progress it captured back to the session and its
provenance. Inferred attempt identity, runtime instrumentation, deterministic
replay and semantic editing are not implemented.

## Commands

Binding refuses a set whose active revision is machine state (emulator, XVPE
or input-lab): such a revision cannot be materialized into a save root, so it
stays history-only. Make a save-file/runtime revision active first.

```powershell
# Create a set from the current live saves (default), empty, or another revision
sa-mod-manager saves set create main-campaign --from-live --description "Main campaign"
sa-mod-manager saves set create experimental --from-set main-campaign --revision <id>

# Inspect and extend
sa-mod-manager saves set list
sa-mod-manager saves set show main-campaign --json
sa-mod-manager saves set capture main-campaign --reason "after mission 12"
sa-mod-manager saves set label main-campaign <revision> --label "Before Mission 12" --tag mission
sa-mod-manager saves inspect "C:\Users\me\OneDrive\Documents\GTA San Andreas User Files\GTASAsf2.b"
sa-mod-manager saves set diff main-campaign <rev-a> [rev-b] --json
sa-mod-manager saves set link main-campaign <revision> --provider input-lab --artifact D:\labs\run-12.json --format events
sa-mod-manager saves set import main-campaign D:\snapshots\mission-12 --label "Attempt 1"
sa-mod-manager saves set gc --dry-run

# Branch a progression independently of any mod profile
sa-mod-manager saves set branch main-campaign <revision> before-mission-12
sa-mod-manager saves set activate main-campaign <revision>   # the set's next session begins from it

# Bind a default set to a profile (optional; not ownership)
sa-mod-manager saves set bind vanilla-plus main-campaign
sa-mod-manager saves set unbind vanilla-plus

# Explicit managed sessions
sa-mod-manager saves session begin --set main-campaign --backend native --save-root "C:\...\saves" --save-root "C:\...\episodes"
sa-mod-manager saves session end            # capture; keep the saves where the folder held the set's line
sa-mod-manager saves session end --keep-live     # always keep the session's saves in place
sa-mod-manager saves session end --restore-live  # always put the pre-session saves back
sa-mod-manager saves session recover
sa-mod-manager saves session list
```

`environment launch` is vaulted by default. A profile's bound set wins;
otherwise the manager creates the profile's default vault (`vault-<profile>`)
from the current live saves exactly once and binds it, so later launches reuse
the vault instead of re-inheriting whatever happens to be live. The choices
mirror first use:

- `--save-set <name>` runs one launch in an existing set without changing the
  binding.
- `--new-save-set <name>` creates and binds a set: from live saves by default,
  `--from-empty` for an empty progression, or `--from-set <set> [--revision <id>]`
  to start from a historical snapshot.
- `--shared` launches without a managed save session (saves stay as they are).
- `vfs launch` accepts the same `--save-set`/`--shared` choice; it also defaults
  to the first-use vault when a save root resolves.

In the UI's Play tab, the **Saves** picker chooses the set for the next
environment, VFS or native launch: **Default vault**, **Shared (no managed
saves)**, or any existing set. It never rewrites the profile binding. Native
Play is shared unless a set is selected; environment launches use the bound set
or the first-use vault.

Managed sessions require waiting for the game to exit (the default); detached
launches are refused. A configured profile launcher is refused for a managed
session unless it names the same executable the game variant launches directly,
because a launcher can exit before the game and the session would capture too
early. The game executable itself can hand off too (GTA V started directly, a
game Steam restarts): when the launched process exits, the session also waits
for every game of the install to close, giving one that ended quickly a grace
period to reappear, and ending or recovering a session is refused while one
runs. `--save-root` is repeatable when a game keeps several save roots (for
example episodes); roots are positional and labeled `saves`, `saves-2`, … in
evidence.

Native Play is shared by default. Selecting a set in the Play tab's **Saves**
picker runs the next native launch inside a managed session: the profile is
materialized, the game runs, the journal is cleaned up when it exits, and the
save session captures progress and restores the pre-session live saves. The same
selection can be made explicitly from the CLI by wrapping the launch:

```powershell
sa-mod-manager saves session begin --set main-campaign --save-root "C:\...\saves"
sa-mod-manager ui        # launch the profile natively; the session is active
sa-mod-manager saves session end
```

An interrupted native session is recovered the same way as an environment or VFS
session (`saves session recover`), which captures progress before it leaves the
session's saves in place or puts the earlier ones back, as the end of a session
does.

An unfinished session is surfaced at manager start, as a `doctor` warning
(`saves.interrupted`), and in the Health tab's **Save sets and sessions**
section, which also lists revisions and recent sessions and offers **Recover
interrupted session** behind a confirmation. `saves session recover` is the CLI
equivalent. A session begun by hand is only recovered when somebody asks for it.

A session whose launch was killed before it could end it is different: every
journal records the manager process that began the session (`owner_pid`, with
its creation time) and the game process it ran. When neither still runs (Steam's
Stop, or the launch prompt closed while the run was cleaning up), nothing is
left to end the session, so the next managed launch recovers it automatically
before it begins, with the same steps, and records the
recovery in the shared log (see [Steam launch prompt](steam-launch-prompt.md)).
The window does the same when it opens on that game or sees the game end, so that
the saves can be edited again without a launch: once no program of the game runs
and no launch holds the run lock. `save_auto_recover: false` in the user config
leaves it to the next launch.
A session whose game or owner is still running is never recovered this way;
the launch is refused with the process that holds it. Journals written before
owners were recorded are judged by the process id in their session id.

`saves set import <set> <directory>` brings in a snapshot produced elsewhere —
a runtime checkpoint, an emulator save state or a manual export — as a new
revision with source `import` and an optional label/tags. `--provider
runtime|emulator|input-lab|xvpe` (default `save-file`) and `--format NAME` record
what produced the snapshot and its layout, so imported history stays
distinguishable from file captures without a schema change. A single file is
accepted only for a machine-state provider with no file-state claim (`emulator`,
`xvpe`): the format is validated, the file is copied into a manager-owned
staging directory, its bytes enter the object store, and the staging copy is
removed. A corrupt state is refused before storage; an input recording or a
save-file root must be a directory or a linked artifact instead. Unknown
provider names are refused rather than stored as free text.

A revision can also **link** an external experiment artifact (for example an
Input Lab recording) without copying it: `saves set link <set> <revision>
--provider <kind> --artifact <path> [--format NAME]` validates the artifact,
hashes the file or tree and records the provider, format, path and SHA-256. A
declared format that fails validation is refused: an `input-lab`/`xvpe` trace is
read as the canonical `xvpe-trainer-capture::InputTrace` shape (TOML or JSON,
device-free profile, chronological arrivals and bounded analog samples), and a
PCSX2 `.p2s` state is validated as a ZIP container with the core's
`PCSX2 Savestate Version.id` entry. Other emulator states are checked for
size/extension/declared format and recorded as opaque machine state. Opaque
artifacts remain linkable but are marked as uninterpreted. The owning tool keeps the path; doctor warns if a linked path
disappears, and the experiment record carries the artifact hashes (not paths) in
its digest. `saves set unlink <set> <revision> --provider <kind> --artifact
<path>` detaches a link, leaving the artifact untouched. The Health revision
list shows linked provider names. The same provider/format fields drive **Import
snapshot…**, which imports a directory as a new revision
(runtime/emulator/input-lab/xvpe) from the UI and makes it active.

Semantic save editing is derived-only. `saves edit <save> --output <new-file>
[--name TEXT] [--money N]` first validates the fixed block framing (block 0 has
a fixed size, so block 1's marker must be at its exact position; the player-info
block must be the unique candidate starting with its size dword), then requires
an exact checksum and byte-identical untouched round trip, validates the bounded
fields, recalculates the additive checksum, writes a new file atomically, and
reopens it and confirms the edited values and the source's unchanged hash. It
refuses to overwrite an existing output or the source. `saves artifact inspect`
exposes the same format validation without linking. Archives work
the same way, for every game whose package reads its archives: `asset extract`
writes one entry to a new file, `asset replace` and `asset remove` write a
changed copy, check that every other entry has the bytes it had, and never open
the source for writing. `asset verify` reports every problem the game's package
finds in an archive, such as entries outside the file, empty or duplicate names
and overlapping data, rather than stopping at the first. A package refuses an
archive it cannot take apart: most archives that Grand Theft Auto IV and V and
the Saints Row games ship are encrypted or packed as one block.

Every provider declares a contract (`crates/sa-mod-manager-engine/src/workspace/capture_bridge.rs`) for what
the artifact actually represents: `save-file` is persistent file state and
restorable; `runtime` adds transient state but still carries save files;
`emulator` and `xvpe` add guest machine state and are import-only, not save-file
restores; `input-lab` records inputs and timing. `saves set providers` lists the
contracts with their capabilities (`--json` for machine use). Materializing a
revision whose provider does not represent file state (`emulator`, `input-lab`,
`xvpe`) is refused before the save root is touched, so an emulator state can be
kept in history without being mistaken for a save. This is the ingestion path
future runtime integrations use; no game-specific event source is built in.

## Runtime bridge

A game runtime hook can integrate through `.sa-mod-manager/runtime/bridge.json`
without the manager sharing its process:

```json
{"version":1,"adapter":"gta-sa","pid":1234,"pid_start":456789,
 "started_unix":0,"heartbeat_unix":0,"capabilities":["save-capture"],
 "profile":"main","save_roots":["live"]}
```

The manager validates the schema version, the game adapter, the process PID
*and* creation time, and a heartbeat no older than 30 seconds.
`saves runtime status` reports each check; an absent hook is a normal state, not
an error. `saves runtime request <set> --profile <name> --reason <text>` refuses
unless the bridge is active and declares `save-capture`; it creates a
manager-owned staging directory and writes a request naming it. The hook writes
`runtime/responses/<request-id>.json` with `status: "ok"`, the *same* staging
directory, an optional format and SHA-256. `saves runtime ingest <request-id>`
refuses a response that names any other directory, verifies the tree hash (when
supplied), and imports the staging tree as a `runtime` revision; `--active`
makes it the set's active revision.

The bridge contract is implemented and tested with simulated hook files. A
cooperative external companion is available as `runtime-hook`: started beside a
game process with the adapter, PID, profile and one or more save roots, it writes
the heartbeat manifest, processes capture requests into the manager-owned
staging directory, copies the configured persistent save roots, hashes the tree
and writes the response. It does not inject into or alter the game. In-game
instrumentation or guest machine-state capture remains per-game work.

In the UI, Health → **Save sets and sessions** can create a set from the current
live saves, bind a set to the selected profile, capture live saves into the
bound set, and unbind. An isolated launch runs in a background worker: a bound
set is used; otherwise the first launch presents a **First managed launch**
dialog offering **Inherit live saves** (the default vault is created from the
current live saves once and bound) or **Start empty** (a new progression), with
Cancel. Choosing another existing set — for example one branched from a
historical snapshot — is done by binding it in Health (or with
`saves set bind`) before launching. The worker builds or rebuilds the environment when needed,
begins the session, waits for the game process, then captures (see the session
lifecycle for when the saves stay in place). If
live saves changed outside the manager, a modal lists the differences and offers
**Preserve and launch** (the current live saves are kept as an external
revision) or Cancel. Cloud-synced roots are refused in the UI; the explicit
override is `environment launch --allow-cloud`.

## Session lifecycle

1. **Acquire** — refuse if another managed session is active; create `save.lock`.
   Per-root locks under `%APPDATA%\sa-mod-manager\save-root-locks\` (keyed by the
   canonical save-root path) also block a session in a *different* game root
   from using an overlapping save directory. A lock left by a crash is cleared
   once its session is finalized or its journal is gone.
2. **Inspect** — read whose saves the folder holds from its record (below) and
   compare the folder with it. Changes since then
   belong to the set the record names, whichever set is launched:
   - *The launched set holds the folder.* Changed save files are its progress
     made outside a session — a game the store launcher started after the
     session ended, or the game played without the manager — and are captured as
     an `external` revision that becomes active, so the session continues from
     them. Changes to other files only (the launcher and the game rewrite
     profile and settings files on their own), or a folder with no save left in
     it, are kept as an inactive `external` revision, and the launch goes on
     from the set's active revision. Launching a chosen revision over changes is
     refused unless `--accept-live` is passed; they are then preserved as an
     `external` revision first.
   - *Another set holds it.* The changes become that set's newest revision, and
     the launch swaps in its own set.
   - *No set holds it.* The saves are the player's own; they are put back when
     the session ends (step 7).
3. **Preserve** — snapshot every live root under `sessions/<id>/pre/<n>/`.
4. **Materialize** — remove live files the selected revision does not name, copy
   every named file, and verify each hash.
5. **Execute** — the game runs (environment launches with managed saves wait for
   the process to exit).
6. **Capture** — the resulting live roots become a new revision, so intentional
   in-game deletions are reflected in the active set while older revisions keep
   the deleted content.
7. **Keep or restore** — when a set held the folder at the start, the session's
   saves stay in it and its record names the session's set: the next session of
   that set changes nothing, and only a launch of another set swaps the saves. A
   folder no set held (a set created empty or from another set, launched over
   the player's own saves) gets those saves back, verified, after every session,
   and its record stays as it was. `--keep-live` and `--restore-live`
   choose either way. Putting the pre-session saves back every time undid each
   session's progress in the folder a cloud-save client syncs: the Rockstar
   launcher saw the folder flip between two autosaves and reported a conflict
   on every launch.
8. **Finalize** — record the result revision and the live manifest; release the
   lock.

**Whose saves a folder holds.** Each save folder has one record,
`%APPDATA%\sa-mod-manager\save-folders\<key>.json`: the install and the set that
hold it, or none, the revision of that set the saves are, and the files the
folder held then. Two installs of a game that save
in the same folder share the record, so neither takes the other's play for its
own. The record is written when a session leaves its saves in the folder, when
changes made outside a session are kept, and when a set is created from live
saves no set holds. A set created from saves another set holds is a copy, and
the folder stays with that other set. Removing a set leaves its folder to nobody,
also when a copy of the set is still there. Renaming the set's folder by hand
renames the set: the set that has the recorded revision is the one that was
renamed.

When the install that holds the folder is not there (an unplugged drive), its
saves stay its own, also when it was cut off in the middle of a session: the
launched set keeps them as an inactive revision and goes on from its own. `saves set activate` and an import first keep what was played
without the manager, so the next session begins from the revision asked for. A
snapshot records whose saves it has. It is restored into that set, not into the
folder, while the folder holds other saves.

A folder without a record was last used by an earlier version, or was moved. The
first session then works out the holder: the set of the newest session that left
its saves in this folder, unless another set's saves are there now. A set that was
only played in other folders is the holder when its saves left all of those and
either some of them are here, or those folders are gone. A folder that cannot be
reached may still have its saves, so it does not count as gone. An empty folder
no set holds becomes the launched set's.

**Save modification times.** GTA IV chooses the save to load at startup by the
newest file modification time. The Rockstar Games Launcher's cloud-save sync
swaps changed saves into place while the game exits, which can give every save
it syncs the same second; the game then picks the lower slot (for example the
older manual `SGTA404` over the newer autosave `SGTA412`). Every file manifest
therefore records its modification time (nanoseconds since the Unix epoch).
Materializing a revision restores those times, including for files whose bytes
already match, and the session's end waits (bounded, 20 seconds) for the store
launcher started by the launch to finish its cloud-save sync before capturing
or restoring the saves and then puts the ordered times back on the live files.

When GTA IV save files share the newest recorded time (or a legacy manifest
written before times were kept has none), the file newest by its in-game
`game_timer` and game date/time (block 0 simple vars; slot order if the header
cannot be read) is moved one second later than the tie. Only that newest save
moves: the older files keep the time the launcher last synced them at, so the
launcher can upload the newest file again without ever dating an older save
ahead of it. Capturing an unchanged folder remains idempotent because
manifest comparison for capture checks content, not times.

The journal is written before live files are touched. An interrupted session is
reported by `saves session recover`. When the game ran, the folder has the set's
saves: recovery captures them as a `recovered` revision, then keeps or restores
the saves as step 7 does. A swap or a restore that was cut short leaves a
mixture of whole files instead. Recovery puts the pre-session saves back, and
leaves a save that is in neither the snapshot nor the session where it is: it
was written since. The session's set keeps such a save too, as an inactive
revision, and the save it replaced is in `sessions/<id>/left/`. The session's
notes name both. A `recovered` revision of a session that ran the game
becomes the set's active one, as a session's end makes its capture active, so
the next session continues from it: a launch that recovers a crashed session
(a freeze, a sign-out) begins from the progress it kept, not the revision
before it. If that capture
fails, recovery refuses to restore rather than risk losing progress.

A launch that fails before the game starts puts the pre-session saves back at
once. Only when that fails too is the session left for the next launch, which
recovers it. A session whose set was removed meanwhile makes the set again.

A session waits when its save folder cannot be reached, or when a session of
another install uses it. Every launch tries it again, and launches that use
another folder go on. When the set went on from another revision while the
session waited, the recovered revision is kept and is not made active; the
session's notes name it. A launch also recovers the broken-off session of another
install that uses the same folder. An install that comes back after another
played in the folder leaves that play alone.

Ending a session reports what the capture changed relative to the revision it
launched (added/changed/removed/unchanged save files), so a play session's
progress is visible without comparing revisions by hand. The summary is also
stored on the session record, so `saves session list` and the Health session
history show each session's progress after the fact (including recovered
sessions). The launched game's exit code is recorded on the session too, so a
representative play leaves checkable evidence (exit status plus save changes).
When the launched and captured revisions carry GTA SA metadata, the session
progress line also shows money and mission-count changes.

Capture is idempotent: the session records the intended revision id before
writing the revision. If the manager dies between the revision write and the
journal update, recovery adopts that revision when the live saves still match
it, instead of appending a duplicate. If the game saved more after the crash,
the changed content becomes a new revision so no progress is hidden.

## Read-only save inspection (GTA SA)

`saves inspect <file> [--json]` (and Health's **Inspect save file…**) reads a
GTA San Andreas save without writing it: size and additive-checksum validation, slot, version dword, save name,
money (block 15) and the script mission count/on-mission variable address
(block 1). Every value carries a confidence note; an edited file whose checksum
no longer matches is reported rather than trusted.

Each game's package brings its own reader. The commands that take a save file
find the game it belongs to from the folder it lies in, the save names the
loaded packages declare, and the file itself. When several games recognise a
file the command is refused and names them; pass `--game <game folder>` to
choose. The `asset` commands find the owner of an archive the same way.

## Save state editor (GTA SA)

The manager reads the full PC save layout (all 28 blocks), exposes named typed
addresses (`header.*`, `script.global.N`, `player.P.*`, `player_info.*`,
`stats.*`, `tags.count`/`tags.N`, `gang_wars.*`,
`stunt_jump.count`/`stunt_jump.N.*`) plus named families for the other blocks:
`garage.*` / `garage.G.*` / `garage.G.car.C.*` (and linear `stored_car.K.*`),
`pickup.*`, `blip.*`, `zone.info.*` / `zone.pop.*` / `zone.map.*` / `zone.fog.*`,
`gang.*`, `car_generator.*`, `numberplate.*`, `restart.*`, `path.*`,
`set_piece.*`, `ped_relationship.*`, `ipl.*`, `shopping.*`, `enex.*`, `radio.*`,
`game_logic.*`, `marker.*`, and script threads (`script.thread.N.*`). Every
block also has raw views (`block.N.<u8|u16|u32|i32|f32|bool|text.offset[.len]>.offset`),
and the editor edits any of them while preserving untouched bytes and
regenerating the checksum.
Writing `tags.count`, `stunt_jump.count`, `car_generator.count`,
`game_logic.count`, `path.count` or `shopping.size` resizes that variable-length
block and rebuilds the whole file (later blocks move; the echo padding and
checksum are regenerated); other edits in the same batch resolve against the
resized save, so an array can grow and its new entries be filled in one write.
Any other number that says how long its block is, such as `shopping.count` or
`script.thread_count`, is refused when it would no longer be so.

An edit takes along what the game keeps besides: the other fields of a checklist
item, and the totals that count them. What could not follow, and a total that the
items do not add up to, is told as a note. The window shows the notes above the
fields until the next write.

- `saves dump <file> [--block N] [--hex] [--json]` — complete typed state and block table.
- `saves get <file> <address> [--json]` — read one field.
- `saves values [file] [--json]` — what a player looks for, by name and with the address of each. Without a
  file: the save the active profile goes on from.
- `saves patch <file> --set address=value ...` — default writes **in place after
  a verified backup** under the manager's `save-editor-backups` directory;
  `--output <new>` writes a derived file and leaves the source untouched. The
  file must not exist yet: no save is ever replaced by a derived one.
  The backup is a folder of its own with the save under its name and `edit.json`: which
  save it was, what was changed and when, and the hash before and after.
- `saves undo [<file>]` — takes the last edit back, also one that `saves mark`, the checklist or the
  map wrote. The save as the edit left it is kept the same way, and a second `saves undo` takes the
  edit before it back. Refused once the game has saved over the edit.
- `saves diff <a> <b> [--all] [--json]` — how two saves of the same game differ in what a player looks for,
  such as money, skills and ammunition, by name. `--all` lists every field that differs too, with its address;
  a game whose package names no values has only that list.
- `saves copy <source> <target> --output <new> --block N | --address PREFIX` —
  copy whole blocks (rebuilding the layout and echo padding when a variable
  block changes length) or named-field prefixes onto another save.
- `saves preset <file> <name>` — state presets; `saves preset --list [file]` names them, and says for a
  file how many fields each would change in it.
  Other games have theirs in their package. GTA San Andreas has built-in ones (`tags-complete`,
  `tags-clear`, `money-rich`, `wanted-clear`, `health-armor`, `weapons-loadout`,
  `stunt-jumps-complete`, `snapshots-complete`, `horseshoes-complete`, `oysters-complete`), each expanded to explicit field writes.
  `weapons-loadout` puts a weapon in the empty slots from 1 to 8 and fills up the
  ammunition of the weapons already there. It leaves the camera, gift, parachute
  and detonator slots as they are. `health-armor` fills the bars as far as they go in that save, which is
  further after the missions of the paramedic and the vigilante. No preset lowers what the player has, except
  the ones that say they clear something.

Every command that writes a save refuses in four cases, and then writes
nothing: the save does not match its own checksum (writing it would sign the
damage as good), the file changed after it was read (the game saved meanwhile),
the output file already exists, or the save holds all of it already.

The Saves tab's **Save editor** window (or **Edit** on a slot row) loads a save
on a page with the values most people look for, by name, and into a searchable, block-filtered field tree
with typed widgets. It stages edits
that can be undone and redone, takes a written edit back with **Put the save back**, stages presets, compares with another save and takes
its values over, and writes either in place (backup) or to a copy. Writes always re-parse and verify the checksum and every edited value
before reporting success.

A save inside a save set can be edited too, from the Saves tab, the checklist, the
map, or with `saves patch` and `saves mark` without a file. It is stored as a new revision (source `edited`) whose
parent is the revision it was opened from, and the set goes on from it. No file of the
save folder is touched. The edit is refused while a session plays the set, and when
another revision became the active one in the meantime. `saves set activate <set>
<revision>`, or **Go back to it** in the Saves tab, makes an earlier revision the one to
play again.

## Cloud-synced saves

A save root under OneDrive, Dropbox or Google Drive is detected, and cloud
placeholder reparse points anywhere under a save root are also treated as
cloud-synced; managed sessions are refused unless `--allow-cloud` is passed. Managed isolation cannot guarantee correctness
while an external sync client writes the same files; the session record notes
that the path was cloud-synced.

## Compatibility and provenance

Each session records the game root, profile and its manifest hash, a
configuration hash over the profile file and every member's `mod.json` (options,
patches, roots, review), adapter, backend, selected set and revision, the
recorded executable fingerprint/Steam build and canonical game variant (when
`game/version.json` exists), external-change decisions and the result revision.
Preflight compares the set's most recent session with the current
`game/version.json` and warns (without blocking) when the game variant or
executable revision changed, since save layouts can differ between shipped
versions. It also warns when the same profile's mod configuration (profile file
or member `mod.json` bytes) changed since the set was last used there, because
mod-dependent saves may not load as expected. Sharing a set across profiles is
not warned about; both warnings are also written into the new session's notes.

Configuration is captured only as far as it lives in a managed save root. For
GTA San Andreas the user-files folder holds both the `GTASAsf*.b` saves and
`gta_sa.set` (plus `stream.ini`, `adjustable.cfg`), so those settings are part
of each revision manifest; a game whose settings live outside the save root is
not captured. The player's media in that folder, the radio's `User Tracks`,
the camera's `Gallery` and GTA V's Rockstar Editor `videos`, are not part of a
set: they stay in place through a session and are not captured, compared with
a revision or replaced, so a new song, photo or clip is not reported as a save
changed outside the manager. Nor are a cloud-save client's records of its last
sync, which it rewrites while it runs: the Rockstar Games Launcher's
`cloudsavedata.dat` in each GTA IV and GTA V profile folder, and Steam
Auto-Cloud's `steam_autocloud.vdf`. Put back from an older revision under the
running launcher, its record no longer matched the saves and it reported every
save as a conflict with the cloud. A file that already holds the bytes a
session would write is left as it is, so its modification time does not change
either. The session's configuration hash identifies the mod
configuration that produced a result, which makes mod-dependent saves visible
in the session history even though save files themselves do not embed it. Future fields will add a configuration fingerprint,
mission-attempt identity and runtime checkpoints. Exact state restoration is only claimed for the files a
revision captures.
