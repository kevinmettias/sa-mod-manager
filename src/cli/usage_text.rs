//! The command usage table and the usage, per-command help and version screens rendered from it.

use crate::prelude::env;
use super::{default_mod_roots, default_game_root_path};

pub(super) fn print_usage()
{
    println!("sa-mod-manager {}", env!("CARGO_PKG_VERSION"));
    println!();
    print_command_usage();
    print_plan_option_usage();
    print_global_option_usage();
    print_default_usage();
}

pub(super) fn print_global_option_usage()
{
    println!("Global options (any position):");
    println!("  -v, --verbose                    More diagnostics (repeat/-vv for trace)");
    println!("  -q, --quiet                      Fewer diagnostics (-qq for errors only)");
    println!("  -h, --help                       Show this help");
    println!("  -V, --version                    Print the version and exit");
    println!(
        "  --config <path>                  Use this config file (overrides SA_MOD_MANAGER_CONFIG)"
    );
    println!(
        "  --7z <path>                      Use this 7-Zip executable (overrides SA_MOD_MANAGER_7Z)"
    );
    println!(
        "  --mod-roots <a;b>                Scan roots (overrides SA_MOD_MANAGER_MOD_ROOTS); path-separated"
    );
    println!(
        "  --install <id|path>              Operate on a registered game instance, or a direct install path"
    );
    println!(
        "  --variant <id>                   Launch variant inside the install (one of those `games` lists)"
    );
    println!(
        "  --launcher <exe|path>            Preferred launcher under the install root (for a game that has several)"
    );
    println!(
        "  --password-file <path>           Read an archive password from a file (preferred)"
    );
    println!(
        "  --password-env <VAR>             Read an archive password from an environment variable"
    );
    println!(
        "  --password <value>               Archive password (visible in the process list; prefer the file/env forms)"
    );
    println!("  Diagnostics also append to <game-root>/.sa-mod-manager/logs/sa-mod-manager.log");
    println!();
}

pub(super) fn print_version()
{
    println!("sa-mod-manager {}", env!("CARGO_PKG_VERSION"));
}

/// Single source of truth for the command list. Both the full usage screen and
/// per-command help (`help <cmd>`, `<cmd> --help`) render from this, so there is
/// no second table to keep in sync.
pub(super) const COMMAND_USAGE_LINES: &[&str] = &[
    "  ui [game-root]                   Open the desktop manager UI",
    "  ui [game-root] --screenshot <file.png> [--tab name] [--size WIDTHxHEIGHT] [--view key=value]...   For developers: draw one tab without a window, write it to a PNG and exit. View keys: save, marker, place (a district on the map), find (opens the search with this text), group (category, region, district, story, person or nearest), region (a name, on the map and in the checklist), tick and untick (category:item), search, zoom, only-missing, hide, route (true plans one), fit (true zooms to the hits), pin (X,Y, shown and not kept), fade and conceal (category:item, not kept), person, travel (fastest, shortest or air), order (mixed or by-kind), closed (false leaves the closed areas out), turf (false leaves the gang territory out), unexplored (true covers what the player has not seen), dimmed (true dims the picture), options (true opens the map's switches), listing (categories, markers, stops, pins or hidden), calibrating, expand, show, counted (true hides extra content), nearest-first (true sorts the opened lists by distance), card-order (most-now, nearly-done, nearest or name), history (true opens the chart over the saves), editor, editor-search, editor-raw (true, or the address of a field to go to), editor-set (field=value, staged only), editor-preset (id), editor-changed, editor-compare (path of a save), mod (id, opens its details), mod-tab (overview, files, conflicts, roots, versions, steps, readme or notes), light, pointer (X,Y in the window, to see what appears under it), scroll (X,Y, how far the list under the pointer is scrolled), scale (pixels to a point, 2 without it), wait (seconds)",
    "  config-init [--force]           Write an example user config; refuses to replace an existing one without --force",
    "  config show|set <key> <value> [--json]   Show the effective config or persist one top-level key (for example `config set allow_cloud_saves true`)",
    "  game [game-root]                 Inspect the loaders and runtimes installed in the game",
    "  doctor [--json] [--strict] [--show-suppressed] [--fix] [--game]  Diagnose the installed game and manager state; --fix applies safe journaled fixes",
    "  gc [--keep N] [--max-bytes 20gb] [--max-age-days N] [--permanent] [--dry-run] [--json]   Prune old runs; trashed state is restorable",
    "  loader prune [--dry-run]         Journaled cleanup of the profiles the manager left in the settings file of the game's folder loader",
    "  baseline [create|diff] [--json]   Snapshot or verify vanilla game files (exe/data/models/text)",
    "  trash [list|restore <batch>|delete <batch> --yes|empty --yes]   Inspect, restore, permanently delete one batch, or permanently clear trashed state",
    "  wrap export <mod-id> [--output path]   Package an imported mod as a .wrap with its install roots",
    "  mod list [--json]                List imported mods, shapes, reviews and profile membership",
    "  mod info <id> [--json]           Show one imported mod's config, roots and import size",
    "  vortex status|list|import [--game path] [--vortex-game ID] [--match TEXT] [--extensions] [--dry-run] [--no-metadata] [--json]   List Vortex downloads and import their archives, using the filename's name/version/Nexus id",
    "  emulator status|register|launch [--id ID] [--core CORE] [--executable PATH] [--arg ARG]... [--profile ID] [--dry-run] [--json]   Register a validated emulator state launcher and start it for a PCSX2/other state",
    "  mod display show <id>|set <id>|backfill [--network] [--json]   Show, override or backfill hosted/local names, summaries, descriptions and thumbnails",
    "  mod refresh-metadata <id>|--all [--no-network] [--force] [--json]   Refresh presentation metadata from the package/readme and confirmed hosted sources",
    "  mod version <id> [--set VERSION] [--scheme numeric|semver|calver|build-id|manual|unknown] [--json]   Show or set the release version used by update checks",
    "  mod versions <id> [--json]       List captured rollback versions",
    "  mod rollback <id> [--to key] [--yes] [--json]   Restore a captured version (captures the current one first)",
    "  update check [--mod id] [--json]   Check confirmed update sources (or one mod) and report available updates",
    "  update status [--json]           Show the cached update-check results without querying providers",
    "  update providers [--json]        List update providers and their capabilities (direct download, credential, conditional GET)",
    "  update source <id> [--kind manual|nexus|github|page] [--url URL] [--latest VERSION] [--nexus-game DOMAIN] [--nexus-id N] [--github owner/repo] [--tag PATTERN] [--asset PATTERN] [--pattern TEXT] [--policy auto|notify|pinned|manual] [--clear] [--json]   Set a mod's update source",
    "  update detect <id>|--all [--write] [--json]   Find Nexus/GitHub update sources in a mod's readme; --write stores them unconfirmed",
    "  update confirm <id>|--all [--json]   Confirm a stored update source so checks may query it",
    "  update plan [profile] [--mod id] [--exclude id]... [--no-dependencies] [--profile-only] [--json]   Build a reviewable update plan from confirmed sources",
    "  update all [profile] [--scope imported|profile] [--archive id=path]... [--yes] [--dry-run] [--stop-on-error|--continue-on-error] [--json]   Check, plan and apply every available update",
    "  update apply <plan-id> --yes [--operation op-id] [--archive id=path]... [--no-redeploy] [--stop-on-error|--continue-on-error] [--json]   Apply local archives under existing mod ids and record a batch; --operation requires a typed authorization and records execution/verification",
    "  operation propose-update <plan-id> [--json]   Create a typed proposal with an authorization digest over the exact plan",
    "  operation propose-import <package> [--as-id ID] [--all-options] [--json]   Create a typed library-import proposal bound to the package identity and analyzed plan",
    "  operation propose-deploy <package> [--all-options] [--json]   Create a typed permanent-deployment proposal bound to the package identity and analyzed plan",
    "  operation propose-patch <profile> <target> --file <patch.json> [--json]   Propose validated profile line/key patches with a preview and digest",
    "  operation apply-patch <op-id> [--json]   Apply an authorized patch proposal and verify the written profile",
    "  operation list [--json]   List recorded operations, newest first, with states and authorization digests",
    "  operation propose-rollback <batch-id> [--json]   Create a typed rollback proposal bound to the exact batch state",
    "  operation authorize <op-id> --digest <digest> [--json]   Authorize the exact proposed plan or batch; changed state refuses",
    "  operation show <op-id> [--json]   Show the operation's inspection/proposal/preview/validation/authorization/execution/verification phases",
    "  update rollback-batch <batch-id> --yes [--operation op-id] [--no-redeploy] [--json]   Restore every mod in a batch; --operation requires a typed authorization and records execution/verification",
    "  update gc [--keep VERSIONS] [--keep-records N] [--dry-run] [--json]   Prune captured versions and update records into trash",
    "  update auth [status|set|clear] [--json]   Show, store (stdin) or clear the Nexus API key in Windows Credential Manager",
    "  game version [--refresh] [--json]   Detect and record the installed game version/build",
    "  overwrites [profile] [--json]     Per-mod effective overwrite state (overrides / overridden / both, full or partial)",
    "  environment build <profile> [--copy|--clone|--hardlink] [--hash-links] [--force] [--json]   Build an isolated environment (default: block-clone large read-only assets where supported, else hardlink them to the install; copy what the game may write; --copy makes a full independent copy; --hardlink links large assets even where cloning works); the profile's preflight runs first, and --force overrides its blockers as prepare-run --force does",
    "  environment status <profile> [--json]  Show the environment manifest and size",
    "  environment verify <profile> [--recipe <sha256>] [--json]  Check the environment against its manifest; --recipe also requires a matching recipe digest",
    "  environment launch <profile> [--shared|--save-set <set>|--new-save-set <set> [--from-live|--from-empty|--from-set <set> [--revision <id>]]] [--save-root <path>]... [--no-wait] [--accept-live] [--allow-cloud] [--json]   Launch the isolated environment; by default the bound set or the first-use vault is managed transactionally (--shared disables managed saves)",
    "  environment rebuild <profile> [--copy|--clone|--hardlink] [--hash-links] [--force] [--json]  Rebuild the isolated environment (previous one goes to trash once the new one is built; large read-only assets are shared with the install as for build; --force overrides preflight blockers)",
    "  environment refresh <profile> [--json]   Re-render the environment's folder loader profile (disable/priority changes) without rebuilding content",
    "  environment delete <profile> --yes [--json]   Move the environment to trash",
    "  environment mode <profile> [native|environment|vfs] [--json]   Show or set how the profile launches",
    "  launch-active [--game path] [--dry-run] [--json]   Launch the active profile through its deployment mode (environment, native journaled run, or VFS); used by the Steam launch shim",
    "  launch-check --game path --executable path [--variant id] [--launcher name] [-- game args]   Validate a launch through package-declared launch plugins; used by the Steam launch shim before its unmodded launch",
    "  launch-dialog choose --name <game> [--game <folder>] [--profile <name>] [--run-pending] | error --name <game> [--game <folder>] --title <text>   The Steam launch shim's windows in the manager's style: `choose` prints last-profile, last-profile-with-map, last-profile-with-phone, manager, no-mods, no-mods-with-map or no-mods-with-phone; `error` shows the message read from stdin with Copy all and Open log folder",
    "  backup create|list|verify <id>|restore <id>|prune [--game path] [--global] [--orphans] [--reason text] [--keep N] [--yes] [--json]   Verified control-state snapshots (profiles, mod configs, settings, registries); restore requires --yes; prune --orphans removes stores for missing game roots",
    "  vfs status [--json]              Report whether the optional USVFS provider is installed, ABI-compatible and capable of mounting/launching",
    "  vfs plan [profile] [--json] [--game]   Show the overlay mount plan a VFS provider would receive (no mounting)",
    "  vfs probe [--json] [--game]      End-to-end check: mount a disposable directory and have cmd.exe read a virtual file",
    "  vfs launch <profile> [--save-set <set>|--shared] [--accept-live] [--allow-cloud] [--no-verify] [--allow-existing-writes] [--force] [--json] [--game]   Launch the profile through the VFS provider (waits; runs the profile's preflight first, and --force overrides its blockers as prepare-run --force does; verifies library drift; --allow-existing-writes is required when the provider cannot isolate writes to existing files)",
    "  mod compat <id>|--all [--supported v1,v2] [--unsupported v1,v2] [--build-range MIN..MAX] [--mode warn|block] [--detect] [--clear] [--check] [--json]   Show or set game-version compatibility; --detect fills unconfirmed ranges from readme prose",
    "  mod remove <id> [--yes] [--keep-library] [--dry-run]   Remove an imported mod and its profile entries
  mod repair-package <id>          Repair a double-encoded mod package path when the real file exists",
    "  preflight [profile] [--force] [--verify] [--json]  Check review/compat/library blockers before materializing",
    "  last-run [--json] [--game]       Show the latest run outcome and log tails",
    "  crash-dumps [status|enable|disable] [--json] [--game]   Whether Windows saves the whole memory of the game's programs when one crashes, into the manager's crash-dump folder; enable and disable ask for administrator rights once",
    "  crash-report [--within MINUTES] [--profile NAME] [--game]   Write the report of the latest crash of the game's programs (default: the last 60 minutes): the exception, module and offset from its dump or Windows' Application log, who had the screen, and the game's logs",
    "  crash-callers [<dump>] [--json] [--game]   Who called whom on the way to a crash, read from its dump (default: the game's latest crash that left one): the instruction, the registers, the files on the way with their mods, and files that called each other without end",
    "  windows-mode [status|clear|restore] [--json] [--game]   The compatibility modes that Windows runs the programs of the game in; clear takes away what Windows chose by itself and keeps it, restore puts it back",
    "  saves [discover|snapshot|history|record|restore|prune|policy] [--save-root] [--save-backup off|snapshot|prompt] [--before-launch] [--game]   Save policy, provenance and explicit restore; snapshot --before-launch makes none when nothing was saved since the last one",
    "  saves restore <snapshot-id> --yes [--force] [--from-other-folder] [--game]   Put a snapshot back after copying the current saves; --force overwrites saves newer than it, --from-other-folder accepts a snapshot of another save folder (this game's folder moved)",
    "  saves inspect <save-file> [--game FOLDER] [--json]   Read-only save metadata (size, checksum, and what the package of the game reads)",
    "  saves layout <save-file> [--game FOLDER] [--json]   Interpret a save with the loaded package save-layout data and print the annotated layout",
    "  saves raw <save-file> [--diff <other>] [--html <out.html>] [--game FOLDER] [--json]   Hex and text raw view with coloured field ranges, search and diff; optional self-contained HTML",
    "  saves edit <save-file> --output <new-file>|--dry-run [--set FIELD=VALUE]... [--name TEXT] [--money N] [--accept-risk ID]... [--game FOLDER] [--json]   Write a checksum-recalculated derived save; the original is never modified",
    "  saves dump <save-file> [--block N] [--hex] [--game FOLDER] [--json]   Read every documented block of the save (framing, checksum, typed views)",
    "  saves get <save-file> <address> [--game FOLDER] [--json]   Read one named or raw save field by address (e.g. player_info.money, tags.0, block.16.u32.0x148)",
    "  saves values [save-file] [--game FOLDER] [--json]   What a player looks for in a save, such as money, skills and ammunition, by name and with the address of each for saves patch. Without a file: the save the active profile goes on from",
    "  saves patch [save-file] [--preset name]... [--set address=value]... [--dry-run] [--accept-risk ID]... [--output new] [--backup-dir dir] [--game FOLDER] [--json]   Edit fields, one by one or many at once with a preset; --set counts over a preset; --dry-run writes nothing and shows what would change and what stands against it; a risky change is written only when --accept-risk names it, and one that would break the save never; default writes in place after a verified backup under save-editor-backups, --output writes a derived file. Without a file: the save the active profile goes on from; one in a save set is stored there as a new revision",
    "  saves mark [save-file] [--done category:item]... [--not-done category:item]... [--dry-run] [--accept-risk ID]... [--output new] [--backup-dir dir] [--game FOLDER] [--json]   Mark checklist items in the save itself; a category alone means all of its items that can be marked; an item the story does not offer yet needs --accept-risk category:item (or category/*), and --dry-run shows which those are",
    "  saves undo [save-file] [--game FOLDER] [--json]   Take the last edit of a save back; the save as the edit left it is kept, and the edit before it can be taken back next. Refused once the game has saved over the edit",
    "  saves diff <left> <right> [--all] [--game FOLDER] [--json]   How two saves differ in what a player looks for, such as money and weapons; --all lists every field that differs too",
    "  saves copy <source> <target> --output <new> (--block N | --address PREFIX) ... [--dry-run] [--accept-risk ID]... [--game FOLDER] [--json]   Reproduce state by copying whole blocks or named-field prefixes between saves",
    "  saves preset --list [save-file] [--game FOLDER] [--json] | saves preset <save-file> <name> [--dry-run] [--accept-risk ID]... [--output new] [--backup-dir dir] [--game FOLDER] [--json]   List the presets of every package, or those that would change something in one save, and apply one as explicit field writes",
    "  saves artifact inspect <path> [--provider KIND] [--format NAME] [--json]   Validate an InputTrace (TOML/JSON) or emulator state before linking it as experiment evidence",
    "  saves replay <trace> [--output <jsonl>] [--simulate] [--check <sha256>] [--json]   Consume a validated InputTrace as an ordered replay stream, optionally apply it to the input-state model, and verify its digest",
    "  saves runtime status [--profile name] [--json]   Inspect the game runtime bridge heartbeat, process identity and capabilities",
    "  saves runtime request <save-set> [--profile name] [--reason TEXT] [--active] [--json]   Ask an active runtime bridge to capture into a manager-owned staging directory",
    "  saves runtime ingest <request-id> [--json]   Validate a bridge response, hash its staging tree and import a runtime revision",
    "  saves set list|create <name>|show <name>|diff <set> <rev> [rev]|link|unlink <set> <rev> --provider <kind> --artifact <path>|providers|import <set> <dir|state-file> [--provider runtime|emulator|input-lab|xvpe] [--format NAME]|branch <set> <rev> <new>|label <set> <rev>|activate <set> <rev>|bind <profile> <set>|unbind <profile>|gc [--dry-run] [--from-live|--empty|--from-set SET] [--save-root PATH]... [--json]   Manage independent save sets, imported runtime snapshots and the shared object store; a single file is accepted only for machine-state providers; `providers` lists capture contracts",
    "  saves session begin --set <name>|end|recover|list [--revision id] [--profile p] [--backend environment] [--save-root PATH]... [--accept-live] [--allow-cloud] [--keep-live|--restore-live] [--json]   Transactional vault sessions; begin materializes the set (continuing from progress made outside a session), end captures and leaves the saves in place when the folder held the set's line, else puts the pre-session saves back (--keep-live / --restore-live choose)",
    "  hex <show|read|fields|find|set|replace|remove|change|undo|compare|watch|take|follow|rows|strings|digest|checksum|survey|key|copy|code|uses|assemble|patch|template|templates|script|scripts|note|notes|table|files|repack|split|join|open|tools> [<file>]... [--at PLACE] [--length N] [--type KIND] [--dry-run] [--out FILE] [--json]   Look at any file as bytes and change it, with the file from before kept; `hex open` hands it to another hex editor (docs/bytes-and-memory.md)",
    "  memory <programs|table|get|set|do|undo|hold|remember|recall|remembered|add|remove|on|off|scan|next|back|group|found|forget|show|code|uses|structure|rows|template|copy|pointers|watch|trace|script|changes|loaded|speed|pause|resume|key|import|export|open> [--type KIND] [--json] [--game FOLDER]   Find, watch, hold and change the values of the running game, how fast it goes, which plugins of the mods it loaded, and which mods changed its code; left alone while the game is played online (docs/bytes-and-memory.md)",
    "  save-history [--json] [--game]   Alias for the saves history view",
    "  profile-for-save <save> [--json]  Which recorded profile/run produced a save",
    "  reconstruct --save <save> [--mod-roots a;b] [--json]  Rank archives by mtime near the save (inference)",
    "  adopt [--json] [--apply] [--merge] [--profile name] [--activate] [--game]   Discover the installed game; --apply writes a draft profile from detected mod folders; --merge adds missing folders to an existing profile",
    "  bootstrap verify [--json] [--learn] [--game]   Verify the executable, LAA and runtime layer",
    "  bootstrap-plan [profile] [--json] [--game]   List runtime/bootstrap files a run will not copy, with source, destination and whether they are installed",
    "  bootstrap-install <mod-id> [--dry-run] [--json] [--game]   Install one mod's bootstrap roots as a reversible runtime layer (backups recorded; the game executable is never touched)",
    "  bootstrap-uninstall <mod-id> [--dry-run] [--json] [--game]   Restore or remove the files a bootstrap-install recorded",
    "  bootstrap-status [--json] [--game]   Show recorded bootstrap installs and whether their files are unchanged, changed or missing",
    "  games [--json] [--roots a;b] [--register] [--forget id]   Discover supported game installs and variants (no --roots scans the last-used and registered install folders); --forget drops a registered instance",
    "  steam status|libraries|workshop <app-id|instance> [--library dir] [--json]   Read Steam app manifests, library folders and installed workshop items (read-only; libraries marks supported installs as registered or not)",
    "  steam game [<app>|<name>] [--online] [--json] [--game]   What Steam's files say about a game: build, size, extra content, playtime, achievements, cloud, screenshots; --online also asks Steam's public pages for players, news, price and percentages (only the number of the app goes out)",
    "  steam achievements [<app>|<name>] [--missing|--unlocked] [--hidden] [--online] [--json] [--game]   When each achievement was unlocked, and how far the save is with the others",
    "  steam history [<app>|<name>] [--all] [--json] [--game]   The times the game was played, with profile and mods, and what changed at Steam from look to look",
    "  steam open [<page>] [<app>|<name>] [--print] [--game]   Open a page about the game in the browser: store, community, steamdb, steamhunters and more; without a page, list them",
    "  steam intercept install|status|remove|restore-backup [--all|--game path]... [--account id] [--yes] [--dry-run] [--replace] [--json]   Install, remove or restore the three-choice Steam launch prompt for every supported Steam install; changes require Steam to be closed and back up localconfig.vdf",
    "  support-bundle --output <folder> [--json]   Write state, doctor, environment, Steam/Special K facts and the log tail for diagnosis (read-only)",
    "  sk status|logs [--root dir] [--game path] [--json]   Read Special K's blacklist, whitelist, game profiles and per-game logs (read-only)",
    "  sk local install|remove|status [profile] [--root dir] [--game path] [--json]   Manage a local Special K d3d9 wrapper and tuned config inside the profile's environment",
    "  deps [--json] [--write-catalog <path>] [--declared [--profile name] [--satisfy]]   Report dependencies; --declared shows package-metadata requirements for a profile and --satisfy enables imported providers; --write-catalog writes a fill-in catalog template",
    "  fetch <id> --yes [--url <https>] [--sha256 <hex>] [--allow-unverified]   Download a dependency after explicit confirmation",
    "  review <mod-id> <state>          Set a mod's review state (approved/needs-review/auto)",
    "  review-queue [profile] [--json]  List enabled packages awaiting review with their install roots and the approval command",
    "  tool-package inspect <package> [--json]   List what a package of a modding tool would write: archives, destinations, sources and its metadata",
    "  tool-package export <mod-id> --archive <game archive> --dest <path> [--include ext] [--all-files]  Build a package for the game's modding tool (you apply it in the tool)",
    "  compat [--profile] [--fix] [--json]      Check the compatibility rules of the game (--fix applies safe fixes)",
    "  explain <target> [--profile] [--json] [--diff [--lines N]] [--patch-template]   Show providers, winner, loader priority and (--diff) the settings lines each copy changes; --lines caps a provider comparison in the text report (JSON stays complete); --patch-template prints a portable patch that keeps the losing mod's values",
    "  conflicts [profile] [--json] [--diff [--limit N] [--lines N]] [--by-mod] [--assets]   List files two or more mods share and their winner, external-tool steps two mods share, files a copy and a step both claim, and runtime/bootstrap files more than one mod ships; --diff adds line-level config differences (--limit caps targets, --lines caps differences per target), --by-mod summarizes wins/losses per mod for ordering decisions, --assets groups contested targets by the adapter's asset family",
    "  conflict-prefer <profile> <winner> <loser>   Make a conflict pair's current loser win: move <loser> after <winner> (give the pair as `conflicts --by-mod` lists it)",
    "  foreign diff <installed.ini> [--profile name] [--game path] [--json]   Compare a foreign manager's installed files with a profile's plan targets (what a switch drops and adds)",
    "  foreign apply <installed.ini> [--profile name] [--apply] [--json]   Enable the profile's mods the foreign manager records as installed (preview unless --apply)",
    "  foreign state <installed.ini> [--json]   List the mods a Fluffy Manager installation records (names, install types, file counts); read-only",
    "  foreign scan <dir> [--json]   Describe mod archives in a folder (Fluffy Games/<GAME>/Mods, downloads) with shape and declared metadata; read-only",
    "  asset inspect <archive> [--limit N] [--filter TEXT] [--game FOLDER] [--json]   What an archive of a game holds: names, places and sizes (read-only). The asset commands work for every game whose package reads its archives",
    "  asset extract <archive> <entry> --output <file> [--game FOLDER] [--json]   Write the stored bytes of one entry to a new file; a compressed or encrypted entry is refused",
    "  asset replace <archive> <entry> --payload <file> --output <archive> [--game FOLDER] [--json]   Add or replace one entry in a copy of the archive; the source is never modified",
    "  asset verify <archive> [--game FOLDER] [--json]   Every problem in an archive (bounds, empty or duplicate names, overlapping data); exits nonzero when there is one",
    "  asset remove <archive> <entry> --output <archive> [--game FOLDER] [--json]   Remove one entry in a copy of the archive; the source is never modified",
    "  --game FOLDER in the asset commands and the save-file commands above names the game the file belongs to. Without it the owner is found from the folder the file lies in, the file name rules of the loaded packages and the file itself; a file several games recognise is refused until you name one",
    "  package browse [--query TEXT] [--json]   Browse imported packages with release, source, profile membership, compatibility and last update-check state",
    "  packages [--json]                 List adapter packages (installed overrides and bundled) with source root, version, contract and capabilities",
    "  packages validate <folder|zip> [--json]   Check a game package with the packages already loaded: everything it would be refused for, and each module it declares; exits nonzero when it would not work",
    "  packages install <folder|zip> [--replace] [--dry-run] [--json]   Check a game package and install it for this user; --replace puts it in the place of an installed one, which is kept in the package-trash folder",
    "  packages remove <id> [--dry-run] [--json]   Move an installed game package to the package-trash folder and name what takes over or loses its game support; profiles, mods and saves stay",
    "  progress [<save-file>] [--counted] [--now] [--json] [--game FOLDER]   Evaluate the package checklist on a save: per-category done/total, missing items and true completion percentages; --counted keeps only what the game's own 100% needs, --now only what can be done at this point of the story",
    "  progress [<save-file>] --story [--json] [--game FOLDER]   Where the save stands in the story: the missions that come next, what ends with which mission or choice, what is missed, and what comes later",
    "  progress [<save-file>] --skills [--json] [--game FOLDER]   What the character can train: the level in the save, the best way at this point of the story, and the time to the maximum",
    "  progress --history [--json] [--game FOLDER]   The game's percentage and the checklist in every save of the active profile, from its save set or from the save folder and its backups, and what was done between two saves",
    "  progress --games [--roots <a;b>] [--json]   Where you are in every installed game, the one played last first: the save that is played on, how much is done, the next missions, what can be done now and what ends next",
    "  progress [<save-file>] --export <file.md|file.csv|file.html> [--counted] [--now] [--game FOLDER]   Write the checklist to a file; the HTML page works on a phone and has boxes to tick, which it keeps itself",
    "  map [<save-file>] [--marker <package>:<category>:<item>] [--category ID]... [--region NAME] [--search TEXT] [--only-missing] [--now] [--save FILE] [--open] [--json] [--game FOLDER]   World-map markers with progress state, counts and deep links",
    "  map --picture <file.png|file.jpg> [--satellite] [--side 4k|8k|16k|PIXELS] [--save FILE] [--json] [--game FOLDER]   Write the game's map to a picture file, drawn sharp at every size (8k unless --side says otherwise); --satellite writes the world of the game seen from above",
    "  map [<save-file>] --regions [--save FILE] [--json] [--game FOLDER]   How much of each category is done in each city or region of the map",
    "  map [<save-file>] --places [--search TEXT] [--region NAME] [--json] [--game FOLDER]   The places that are no items of the checklist: shops, things to do, doors and pickups that come back, as far as the game has them",
    "  map [<save-file>] --route [--by fastest|shortest|air] [--order mixed|by-kind] [--from X,Y] [--through-closed] [--category ID]... [--region NAME] [--search TEXT] [--save FILE] [--json] [--game FOLDER]   A way through the missing markers, over the roads or straight through the air, from where the player saved or from a place",
    "  phone [--game FOLDER] [--profile NAME] [--save FILE] [--local] [--stop-with PID]   The map on a phone without the manager window: serves the phone page in your home network with its address and QR code, follows the newest save of the profile (or the named save), reads where the player is while a supported game runs (never GTA V, whose anti-cheat the manager leaves alone), and stops with Ctrl+C; --local answers only this PC; --stop-with ends when that process ends",
    "  storefront browse <dir> [--query TEXT] [--json]   Discover packages in a local source directory using import analysis; shows installable, needs-review and refused entries without installing",
    "  storefront install <dir> <package-id> [--profile name|--no-profile] [--json]   Import a discovered package and optionally add it to a profile",
    "  storefront search <query> [--nexus DOMAIN] [--limit N] [--save] [--json]   Search GitHub, or Nexus Mods with --nexus <game-domain>, as external package candidates; --save merges them into the catalog",
    "  storefront catalog [--query TEXT] [--json]   List persisted external discoveries by provider, name and URL",
    "  storefront resolve --github owner/repo|--nexus DOMAIN MOD-ID [--json]   Resolve a search result to release assets or the Nexus main file without downloading it",
    "  storefront fetch --github owner/repo [--asset NAME]|--nexus DOMAIN MOD-ID --output FILE [--json]   Download a resolved asset with size/hash verification when available; import remains a separate reviewed step",
    "  storefront acquire --github owner/repo|--nexus DOMAIN MOD-ID --output FILE [--as-id ID] [--json]   Fetch a resolved asset and create a typed import proposal requiring authorization",
    "  runtime-hook --adapter NAME --pid N --save-root PATH... [--profile name] [--once] [--heartbeat-secs N]   Run the cooperative external game hook: heartbeat, capture requests into manager staging, no injection",
    "  engine inspect [--json]   Read-only executable capability report: bitness, LAA, subsystem, image base, renderer/loader files",
    "  dev-link <folder> --profile <name> --target <game-relative path> [--source <subpath>] [--id name] [--json]   Register a working folder as an in-place local package and add it to a profile (edits are picked up on the next run; nothing is copied to the library)",
    "  dev-status [profile] [--refresh] [--json]   List in-place packages (dev links, adopted folders) with current file counts, file-level drift since link and profile state; --refresh re-baselines after a deploy",
    "  dev-unlink <id> [--profile <name>] [--json]   Stop using a dev folder: remove it from one profile, or from every profile plus the local package/config (moved to trash; the source folder is never touched)",
    "  experiment [profile] [--output path] [--json]   Write a portable experiment record: profile identity, environment recipe/game version, bound save revision/provider, mod source hashes and a digest",
    "  experiment spec [profile] [--output path] [--json]   Write the experiment specification (requested environment inputs, mods, save revision/artifacts, optional design) separately from observed state and execution",
    "  experiment design [profile] [--file path] [--json]   Show or record the operator-authored hypothesis, intervention, variables, controls, measurements and validity criteria",
    "  experiment bundle [profile] [--output dir] [--json]   Retain a specification + record + verification manifest bundle, rehashing linked artifacts",
    "  experiment results [profile] [--file path] [--json]   Show or record observations, outcome (confirmed/refuted/inconclusive), conclusion and evidence",
    "  experiment verify <record> [--json]   Compare a saved experiment record with the current environment; exits nonzero on a mismatch",
    "  experiment compare <a> <b> [--json]   Compare two saved experiment records (cross-machine/archived); exits nonzero on a mismatch",
    "  assets [profile] [--family <texture|model>] [--match <pattern>] [--from <mod-id>] [--external] [--json]   List the profile's content targets with their providers (the pick-list for compose); --external lists the game files external-tool steps declare they write",
    "  configs [profile] [--match <pattern>] [--from <mod-id>] [--json]   List the profile's key=value configs (graphics presets, ini/cfg) with their setting counts",
    "  compose <output-dir> --take <target pattern> | --take-family <texture|model> [--from <mod-id>] ... [--skip <pattern>]... [--plan file] [--save-plan file] [--import] [--profile name] [--dry-run] [--json]   Build a package from files picked out of the profile (winner per target unless --from names a mod); --import adds it to the profile; plans replay a saved selection",
    "  preset inspect <file> [--json]   List a key/value config's settings (graphics preset, ini) with sections and line numbers",
    "  preset mix <base> <overlay> --output <file> [--only <Section/Key>|Key|Section/*]... [--dry-run] [--save-plan <file>]   Apply chosen overlay settings onto the base; with no --only, every shared setting whose value differs takes the overlay value; --save-plan writes the pick as a mix-plan recipe",
    "  preset mix-plan <base> --plan <file> --output <file> [--dry-run] [--json]   Apply an ordered recipe of overlays (versioned JSON {version,picks:[{from,only?}]}) so chosen settings can come from several presets in one document",
    "  preset diff-profile <profile> --target <game-relative config> [--from <mod-id>] [--json]   List settings that differ between a deployed config's winner and a losing provider (nearest loser by default)",
    "  preset mix-profile <profile> --target <game-relative config> [--from <mod-id>] [--only <Section/Key>|Key|Section/*]... [--plan <file>] [--save-plan <file>] [--dry-run] [--json]   Take chosen settings from a losing provider (nearest loser by default), or from an ordered recipe of providers with --plan, and record them as profile patches (any key=value config: graphics presets, …)",
    "  preset diff <a> <b> [--json]   List settings that differ between two configs with both values and line numbers",
    "  preset export-patches <base> <overlay> --target <game-relative path> --output <file> [--only <Section/Key>|Key|Section/*]... [--dry-run]   Write the mix as a portable profile patch document (profile-import-patches reads it)",
    "  load-order [profile] [--json] [--apply] [--rule before after]... [--clear-rules] [--import-list path [--mo2|--bethesda] [--apply-activation] [--dry-run]] [--import-loot path]... [--export-list path [--mo2]] [--export-loot path]   Solve ordering constraints; --apply writes the order; --rule stores a profile-scoped before/after rule and --clear-rules removes them; --import-list applies an MO2 modlist.txt, Bethesda plugins.txt or plain ordered list (--mo2: top is highest priority; --bethesda: unprefixed lines are disabled and * is enabled); --import-loot reads one or more LOOT userlist/masterlist YAML documents, merged as LOOT merges them (--apply writes the result); --export-list writes the current order as an MO2 modlist.txt (--mo2) or Bethesda plugins.txt for another manager; --export-loot writes the derived ordering rules as a LOOT userlist",
    "  report state [--json] [--output path] [--game]   Generate the durable game/mod state report",
    "  report provenance [--json] [--output path]   Library provenance: import identity, release/source metadata, captured versions and profiles",
    "  report gate [profile] [--json] [--output path] [--game]   Measure the per-game completion gate (inventory, requirements, dependencies, conflicts, deploy, runtime, saves; manual items named)",
    "  logs [game-root]                 Show the persistent diagnostics log (recent lines)",
    "  init [game-root]                 Create manager state folders",
    "  profiles [game-root]             List profiles",
    "  profile-diff <left> <right> [--game path] [--json]   Compare mod membership, enabled state and load order between two profiles",
    "  profile-new <name> [game-root]   Create a profile manifest",
    "  profile-use <name> [--game path] Set the active profile",
    "  profile-copy <src> <dest>        Copy a profile to a new name",
    "  profile-rename <old> <new>       Rename a profile",
    "  profile-display <profile> [--title TEXT] [--description TEXT] [--clear] [--json]   Show or set the profile's display title and description",
    "  profile-delete <name>            Delete a profile",
    "  profile-args <name> <arg>... [--game p]  Set profile launch arguments; after `--` every word is the game's, `--game` included",
    "  profile-root <name> <mod> <src> on|off  Toggle a mod's install root for a profile",
    "  profile-root-target <name> <mod> <src> <target>  Retarget a mod's install root for a profile",
    "  option <mod-id> <option> on|off  Select or clear one of an imported package's option groups without re-importing it (the library source is re-analysed)",
    "  scan [mod-root ...]              Inventory archives and folders",
    "  analyze <archive-or-folder>      Detect install roots, options, risks, and compatibility hints
                                  (--deep also inspects nested archives)",
    "  dry-install <package> [options]  Build a no-write install plan",
    "  install <package> --permanent [--force] [--operation op-id]   Apply plan with backups and a journal; --operation requires a typed deployment authorization",
    "  config-new <package> [options]   Write human-editable mod JSON config",
    "  import-batch <folder> [options]   Import every .zip/.7z/.rar/.wrap in a folder serially; failures are reported and the batch continues",
    "  import <package> [options]       Pre-extract package into library and write mod JSON (--all-options selects option groups; --refresh-roots adopts planner-corrected roots; --as-id reuses an existing mod id; --operation requires a typed authorization; --dry-run previews the plan without extracting or writing)",
    "  profile-json <name> [game-root]  Write human-editable profile JSON",
    "  profile-export <name> [--output path]   Export a profile plus mod configs as a portable bundle",
    "  profile-import <bundle> [--name n] [--activate] [--force]   Import a profile bundle",
    "  profile-add <profile> <mod|mod.json>   Add an imported mod (by id) or a mod config file to a profile",
    "  profile-show <profile> [--game]  Show enabled mods and load order",
    "  profile-enable <profile> <mod>   Enable a profile mod",
    "  profile-disable <profile> <mod>  Disable a profile mod",
    "  profile-order <profile> <mod> N  Set profile load order",
    "  profile-ignore <profile> <file>   Ignore one file inside mods through the loader's own ignore list",
    "  profile-unignore <profile> <file> Remove a file from the IgnoreFiles list",
    "  profile-skip <profile> <file>    Do not copy a file/pattern during runs (* and ? allowed)",
    "  profile-unskip <profile> <file>  Remove a file from the skip list",
    "  profile-patch <profile> <target> --op replace-line|remove-line|insert-after|append-line|set-key|remove-key|replace-bytes [--match text] [--line text] [--key text --value text [--section name]] [--with bytes [--at place]]   Add a patch applied after a run's copies (key ops understand key=value, key: value and token tables, with optional [Section] scope; replace-bytes puts --with where the bytes of --match stand, both in hex)",
    "  profile-patches <profile> [--json] [--preview <target>]   List a profile's line patches; --preview applies them in memory to the current file and reports added/removed lines without running",
    "  profile-export-patches <profile> --output <path>   Write a profile's patches as a portable JSON file",
    "  profile-import-patches <profile> <path> [--replace]   Merge a portable patch file into a profile (--replace swaps the profile's patch map)",
    "  profile-unpatch <profile> [target]   Remove one target's patches, or all of them",
    "  profile-winner <profile> <dest-pattern> <mod-id>   Force a destination's file winner",
    "  profile-unwinner <profile> <dest-pattern>   Clear a winner override",
    "  step-choice <profile> <file-or-archive::destination> <mod-id>   Record which mod's package or step to apply for a game file written by several, including a copy-vs-step or duplicated bootstrap file",
    "  step-unchoice <profile> <file-or-archive::destination>   Clear that step decision",
    "  step-suggest <profile> [--json] [--apply]   Suggest (and with --apply record) the load-order-latest provider for every undecided shared external-tool target",
    "  profile-priority <profile> <folder> N|off   Set/clear a folder priority override of the folder loader",
    "  profile-save-policy <profile> [--mode] [--save-root] [--backup-dir] [--retention] [--clear]   Set profile save policy",
    "  profile-variant <profile> <id|none>   Bind a profile to a launch variant",
    "  profile-launcher <profile> <exe|none>   Set a profile's launcher executable",
    "  profile-online <profile> <single-player|online|unspecified> [--acknowledge]   Declare whether the profile is for online or single-player play; a single-player managed launch requires verified offline arguments, and an online launch with enabled mods requires --acknowledge",
    "  profile-remove <profile> <mod>   Remove a mod from a profile",
    "  profile-all-off <profile>        Disable every mod (vanilla mode)",
    "  profile-all-on <profile>         Enable every mod in a profile",
    "  plan-run [profile] [--check-identical] [--json] [--game]   Preview files, sizes and overwrites without writing; --check-identical also reports destinations a run would skip or replace",
    "  prepare-run [profile] [--launch] [--no-loader-profile] [--activate] [--force] [--json] [--game]   Materialize a profile (default: active); --activate sets the managed profile of the folder loader; --force overrides preflight blockers; --json reports the journal and overrides",
    "  cleanup-run <journal> [--keep-ini] [--game]   Remove temporary materialized files; files changed during play are kept in the trash",
    "  extract-stage <package> [options] Extract package into managed staging only",
    "  rollback <journal> [--game path] Restore a recorded install transaction",
    "  recover [game-root]              Recover an interrupted permanent install and interrupted managed save sessions",
];

pub(super) fn print_command_usage()
{
    println!("Commands:");
    for line in COMMAND_USAGE_LINES
    {
        println!("{line}");
    }
    println!();
}

/// Help for a single command: its synopsis plus the option groups that apply.
/// Falls back to a pointer to full help when the command is unknown.
pub(super) fn print_command_help(command: &str)
{
    println!("sa-mod-manager {command}");
    println!();
    let matches: Vec<&&str> = COMMAND_USAGE_LINES
        .iter()
        .filter(|line| command_line_name(line) == command)
        .collect();
    if matches.is_empty()
    {
        println!("Unknown command `{command}`. Run `sa-mod-manager help` for all commands.");
        return;
    }
    for line in matches
    {
        println!("{line}");
    }
    println!();
    print_plan_option_usage();
    print_global_option_usage();
}

/// The command token a usage line describes (first word after the indent).
pub(super) fn command_line_name(line: &str) -> &str
{
    return line.split_whitespace().next().unwrap_or("");
}

pub(super) fn print_plan_option_usage()
{
    println!("Plan options:");
    println!("  --game <path>                    Override game root");
    println!("  --profile <name>                 Profile name for generated plan");
    println!("  --include <source-root>          Include an optional/install root");
    println!("  --exclude <source-root>          Exclude an install root");
    println!("  --manifest                       Write package and plan manifests");
    println!();
}

pub(super) fn print_default_usage()
{
    // Resolved defaults after config file + env overrides, not just the
    // compiled-in fallbacks.
    let configured_roots = default_mod_roots();
    let mod_roots = if configured_roots.is_empty() {
        "(none set — pass folders to `scan` or set mod_roots in the config)".to_string()
    } else {
        configured_roots
            .iter()
            .map(|root| root.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!("Defaults (config/env overridable):");
    println!("  game root: {}", default_game_root_path().display());
    println!("  mod roots : {mod_roots}");
    if let Some(path) = crate::settings::config_file_path()
    {
        println!(
            "  config    : {} (run `config-init` to create)",
            path.display()
        );
    }
}
