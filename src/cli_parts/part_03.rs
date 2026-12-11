/// These verbs take at least a set and a revision.
const MIN_POSITIONALS: usize = 2;

/// Single source of truth for the command list. Both the full usage screen and
/// per-command help (`help <cmd>`, `<cmd> --help`) render from this, so there is
/// no second table to keep in sync.
const COMMAND_USAGE_LINES: &[&str] = &[
    "  ui [game-root]                   Open the desktop manager UI",
    "  config-init [--force]           Write an example user config; refuses to replace an existing one without --force",
    "  config show|set <key> <value> [--json]   Show the effective config or persist one top-level key (for example `config set allow_cloud_saves true`)",
    "  game [game-root]                 Inspect installed GTA SA mod infrastructure",
    "  doctor [--json] [--strict] [--show-suppressed] [--fix] [--game]  Diagnose the installed game and manager state; --fix applies safe journaled fixes",
    "  gc [--keep N] [--max-bytes 20gb] [--max-age-days N] [--permanent] [--dry-run] [--json]   Prune old runs; trashed state is restorable",
    "  modloader prune [--dry-run]      Journaled cleanup of stale [Profiles.SAMM_*] sections",
    "  baseline [create|diff] [--json]   Snapshot or verify vanilla game files (exe/data/models/text)",
    "  trash [list|restore <batch>|empty --yes]   Inspect, restore, or permanently clear trashed state",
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
    "  environment build <profile> [--copy|--clone|--hardlink] [--hash-links] [--json]   Build an isolated environment (default: block-clone large assets where supported, copy the rest; --copy forces pure copies; --hardlink opts into shared storage, not a write barrier)",
    "  environment status <profile> [--json]  Show the environment manifest and size",
    "  environment verify <profile> [--recipe <sha256>] [--json]  Check the environment against its manifest; --recipe also requires a matching recipe digest",
    "  environment launch <profile> [--shared|--save-set <set>|--new-save-set <set> [--from-live|--from-empty|--from-set <set> [--revision <id>]]] [--save-root <path>]... [--no-wait] [--accept-live] [--allow-cloud] [--json]   Launch the isolated environment; by default the bound set or the first-use vault is managed transactionally (--shared disables managed saves)",
    "  environment rebuild <profile> [--copy|--clone|--hardlink] [--hash-links] [--json]  Rebuild the isolated environment (previous one goes to trash; --hardlink opts into shared storage)",
    "  environment refresh <profile> [--json]   Re-render the environment's ModLoader profile (disable/priority changes) without rebuilding content",
    "  environment delete <profile> --yes [--json]   Move the environment to trash",
    "  environment mode <profile> [native|environment|vfs] [--json]   Show or set how the profile launches",
    "  launch-active [--game path] [--dry-run] [--json]   Launch the active profile through its deployment mode (environment, native journaled run, or VFS); used by the Steam launch shim",
    "  backup create|list|verify <id>|restore <id>|prune [--game path] [--global] [--orphans] [--reason text] [--keep N] [--yes] [--json]   Verified control-state snapshots (profiles, mod configs, settings, registries); restore requires --yes; prune --orphans removes stores for missing game roots",
    "  vfs status [--json]              Report whether the optional USVFS provider is installed, ABI-compatible and capable of mounting/launching",
    "  vfs plan [profile] [--json] [--game]   Show the overlay mount plan a VFS provider would receive (no mounting)",
    "  vfs probe [--json] [--game]      End-to-end check: mount a disposable directory and have cmd.exe read a virtual file",
    "  vfs launch <profile> [--save-set <set>|--shared] [--accept-live] [--allow-cloud] [--no-verify] [--allow-existing-writes] [--json] [--game]   Launch the profile through the VFS provider (waits; verifies library drift; --allow-existing-writes is required when the provider cannot isolate writes to existing files)",
    "  mod compat <id>|--all [--supported v1,v2] [--unsupported v1,v2] [--build-range MIN..MAX] [--mode warn|block] [--detect] [--clear] [--check] [--json]   Show or set game-version compatibility; --detect fills unconfirmed ranges from readme prose",
    "  mod remove <id> [--yes] [--keep-library] [--dry-run]   Remove an imported mod and its profile entries
  mod repair-package <id>          Repair a double-encoded mod package path when the real file exists",
    "  preflight [profile] [--force] [--verify] [--json]  Check review/compat/library blockers before materializing",
    "  last-run [--json] [--game]       Show the latest run outcome and log tails",
    "  saves [discover|snapshot|history|record|restore|prune|policy] [--save-root] [--save-backup off|snapshot|prompt] [--game]   Save policy, provenance and explicit restore",
    "  saves inspect <save-file> [--json]   Read-only GTA SA save metadata (size/checksum, version, name, money, missions)",
    "  saves edit <save-file> --output <new-file> [--name TEXT] [--money N] [--json]   Write a checksum-recalculated derived GTA SA save; the original is never modified",
    "  saves artifact inspect <path> [--provider KIND] [--format NAME] [--json]   Validate an InputTrace (TOML/JSON) or emulator state before linking it as experiment evidence",
    "  saves replay <trace> [--output <jsonl>] [--simulate] [--check <sha256>] [--json]   Consume a validated InputTrace as an ordered replay stream, optionally apply it to the input-state model, and verify its digest",
    "  saves runtime status [--profile name] [--json]   Inspect the game runtime bridge heartbeat, process identity and capabilities",
    "  saves runtime request <save-set> [--profile name] [--reason TEXT] [--active] [--json]   Ask an active runtime bridge to capture into a manager-owned staging directory",
    "  saves runtime ingest <request-id> [--json]   Validate a bridge response, hash its staging tree and import a runtime revision",
    "  saves set list|create <name>|show <name>|diff <set> <rev> [rev]|link|unlink <set> <rev> --provider <kind> --artifact <path>|providers|import <set> <dir|state-file> [--provider runtime|emulator|input-lab|xvpe] [--format NAME]|branch <set> <rev> <new>|label <set> <rev>|bind <profile> <set>|unbind <profile>|gc [--dry-run] [--from-live|--empty|--from-set SET] [--save-root PATH]... [--json]   Manage independent save sets, imported runtime snapshots and the shared object store; a single file is accepted only for machine-state providers; `providers` lists capture contracts",
    "  saves session begin --set <name>|end|recover|list [--revision id] [--profile p] [--backend environment] [--save-root PATH]... [--accept-live] [--allow-cloud] [--keep-live] [--json]   Transactional vault sessions; begin materializes, end captures and restores",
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
    "  steam intercept install|status|remove|restore-backup [--all|--game path]... [--account id] [--yes] [--dry-run] [--replace] [--json]   Install, remove or restore the three-choice Steam launch prompt for every supported Steam install; changes require Steam to be closed and back up localconfig.vdf",
    "  support-bundle --output <folder> [--json]   Write state, doctor, environment, Steam/Special K facts and the log tail for diagnosis (read-only)",
    "  sk status|logs [--root dir] [--json]   Read Special K's blacklist, whitelist, game profiles and per-game logs (read-only)",
    "  deps [--json] [--write-catalog <path>] [--declared [--profile name] [--satisfy]]   Report dependencies; --declared shows package-metadata requirements for a profile and --satisfy enables imported providers; --write-catalog writes a fill-in catalog template",
    "  fetch <id> --yes [--url <https>] [--sha256 <hex>] [--allow-unverified]   Download a dependency after explicit confirmation",
    "  review <mod-id> <state>          Set a mod's review state (approved/needs-review/auto)",
    "  review-queue [profile] [--json]  List enabled packages awaiting review with their install roots and the approval command",
    "  oiv inspect <package.oiv> [--json]   List what an OpenIV package would write: archives, destinations, sources and its metadata",
    "  oiv export <mod-id> --archive <rpf> --dest <path> [--include ext] [--all-files]  Build an OpenIV package scaffold for GTA IV/V (manual apply)",
    "  compat [--profile] [--fix] [--json]      Check semantic SA compatibility rules (--fix applies safe fixes)",
    "  explain <target> [--profile] [--json] [--diff [--lines N]] [--patch-template]   Show providers, winner, ModLoader priority and (--diff) the settings lines each copy changes; --lines caps a provider comparison in the text report (JSON stays complete); --patch-template prints a portable patch that keeps the losing mod's values",
    "  conflicts [profile] [--json] [--diff [--limit N] [--lines N]] [--by-mod] [--assets]   List files two or more mods share and their winner, external-tool steps two mods share, files a copy and a step both claim, and runtime/bootstrap files more than one mod ships; --diff adds line-level config differences (--limit caps targets, --lines caps differences per target), --by-mod summarizes wins/losses per mod for ordering decisions, --assets groups contested targets by the adapter's asset family",
    "  conflict-prefer <profile> <winner> <loser>   Move the losing mod after the winning one so its copies win the pair's shared files",
    "  foreign diff <installed.ini> [--profile name] [--game path] [--json]   Compare a foreign manager's installed files with a profile's plan targets (what a switch drops and adds)",
    "  foreign apply <installed.ini> [--profile name] [--apply] [--json]   Enable the profile's mods the foreign manager records as installed (preview unless --apply)",
    "  foreign state <installed.ini> [--json]   List the mods a Fluffy Manager installation records (names, install types, file counts); read-only",
    "  foreign scan <dir> [--json]   Describe mod archives in a folder (Fluffy Games/<GAME>/Mods, downloads) with shape and declared metadata; read-only",
    "  asset inspect <img> [--limit N] [--filter TEXT] [--json]   Read-only GTA SA VER2 IMG directory listing (entries, sector sizes, bounds)",
    "  asset extract <img> <entry> --output <file> [--json]   Extract one VER2 entry (sector padding preserved) to a new file",
    "  asset replace <img> <entry> --payload <file> --output <img> [--json]   Add or replace one VER2 entry in a derived archive; the source is never modified",
    "  asset verify <img> [--json]   Structural VER2 verification (bounds, empty/duplicate names, overlapping ranges); exits nonzero when invalid",
    "  asset remove <img> <entry> --output <img> [--json]   Remove one VER2 entry into a derived archive; the source is never modified",
    "  package browse [--query TEXT] [--json]   Browse imported packages with release, source, profile membership, compatibility and last update-check state",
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
    "  configs [profile] [--match <pattern>] [--from <mod-id>] [--json]   List the profile's key=value configs (ReShade/ENB presets, ini/cfg) with their setting counts",
    "  compose <output-dir> --take <target pattern> | --take-family <texture|model> [--from <mod-id>] ... [--skip <pattern>]... [--plan file] [--save-plan file] [--import] [--profile name] [--dry-run] [--json]   Build a package from files picked out of the profile (winner per target unless --from names a mod); --import adds it to the profile; plans replay a saved selection",
    "  preset inspect <file> [--json]   List a key/value config's settings (ReShade preset, ENB ini) with sections and line numbers",
    "  preset mix <base> <overlay> --output <file> [--only <Section/Key>|Key|Section/*]... [--dry-run] [--save-plan <file>]   Apply chosen overlay settings onto the base; with no --only, every shared setting whose value differs takes the overlay value; --save-plan writes the pick as a mix-plan recipe",
    "  preset mix-plan <base> --plan <file> --output <file> [--dry-run] [--json]   Apply an ordered recipe of overlays (versioned JSON {version,picks:[{from,only?}]}) so chosen settings can come from several presets in one document",
    "  preset diff-profile <profile> --target <game-relative config> [--from <mod-id>] [--json]   List settings that differ between a deployed config's winner and a losing provider (nearest loser by default)",
    "  preset mix-profile <profile> --target <game-relative config> [--from <mod-id>] [--only <Section/Key>|Key|Section/*]... [--plan <file>] [--save-plan <file>] [--dry-run] [--json]   Take chosen settings from a losing provider (nearest loser by default), or from an ordered recipe of providers with --plan, and record them as profile patches (any key=value config: ReShade, ENB, …)",
    "  preset diff <a> <b> [--json]   List settings that differ between two configs with both values and line numbers",
    "  preset export-patches <base> <overlay> --target <game-relative path> --output <file> [--only <Section/Key>|Key|Section/*]... [--dry-run]   Write the mix as a portable profile patch document (profile-import-patches reads it)",
    "  load-order [profile] [--json] [--apply] [--rule before after]... [--clear-rules] [--import-list path [--mo2|--bethesda] [--apply-activation] [--dry-run]] [--import-loot path]... [--export-list path [--mo2]] [--export-loot path]   Solve ordering constraints; --apply writes the order; --rule stores a profile-scoped before/after rule and --clear-rules removes them; --import-list applies an MO2 modlist.txt, Bethesda plugins.txt or plain ordered list (--mo2: top is highest priority; --bethesda: unprefixed lines are disabled and * is enabled); --import-loot reads one or more LOOT userlist/masterlist YAML documents, merged as LOOT merges them (--apply writes the result); --export-list writes the current order as an MO2 modlist.txt (--mo2) or Bethesda plugins.txt for another manager; --export-loot writes the derived ordering rules as a LOOT userlist",
    "  report state [--json] [--output path] [--game]   Generate the durable game/mod state report",
    "  report provenance [--json] [--output path]   Library provenance: import identity, release/source metadata, captured versions and profiles",
    "  report gate [profile] [--json] [--output path] [--game]   Measure the per-game completion gate (inventory, requirements, dependencies, conflicts, deploy, runtime, saves; manual items named)",
    "  logs [game-root]                 Show the persistent diagnostics log (recent lines)",
    "  init [game-root]                 Create manager state folders",
    "  profiles [game-root]             List profiles",
    "  profile-new <name> [game-root]   Create a profile manifest",
    "  profile-use <name> [--game path] Set the active profile",
    "  profile-copy <src> <dest>        Copy a profile to a new name",
    "  profile-rename <old> <new>       Rename a profile",
    "  profile-display <profile> [--title TEXT] [--description TEXT] [--clear] [--json]   Show or set the profile's display title and description",
    "  profile-delete <name>            Delete a profile",
    "  profile-args [--game p] <name> ..  Set profile launch arguments",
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
    "  profile-add <profile> <mod.json> Add mod config to profile JSON",
    "  profile-show <profile> [--game]  Show enabled mods and load order",
    "  profile-enable <profile> <mod>   Enable a profile mod",
    "  profile-disable <profile> <mod>  Disable a profile mod",
    "  profile-order <profile> <mod> N  Set profile load order",
    "  profile-ignore <profile> <file>   Ignore one file inside mods via ModLoader IgnoreFiles",
    "  profile-unignore <profile> <file> Remove a file from the IgnoreFiles list",
    "  profile-skip <profile> <file>    Do not copy a file/pattern during runs (* and ? allowed)",
    "  profile-unskip <profile> <file>  Remove a file from the skip list",
    "  profile-patch <profile> <target> --op replace-line|remove-line|insert-after|append-line|set-key|remove-key [--match text] [--line text] [--key text --value text [--section name]]   Add a patch applied after a run's copies (key ops understand key=value, key: value and token tables, with optional [Section] scope)",
    "  profile-patches <profile> [--json] [--preview <target>]   List a profile's line patches; --preview applies them in memory to the current file and reports added/removed lines without running",
    "  profile-export-patches <profile> --output <path>   Write a profile's patches as a portable JSON file",
    "  profile-import-patches <profile> <path> [--replace]   Merge a portable patch file into a profile (--replace swaps the profile's patch map)",
    "  profile-unpatch <profile> [target]   Remove one target's patches, or all of them",
    "  profile-winner <profile> <dest-pattern> <mod-id>   Force a destination's file winner",
    "  profile-unwinner <profile> <dest-pattern>   Clear a winner override",
    "  step-choice <profile> <file-or-archive::destination> <mod-id>   Record which mod's package or step to apply for a game file written by several, including a copy-vs-step or duplicated bootstrap file",
    "  step-unchoice <profile> <file-or-archive::destination>   Clear that step decision",
    "  step-suggest <profile> [--json] [--apply]   Suggest (and with --apply record) the load-order-latest provider for every undecided shared external-tool target",
    "  profile-priority <profile> <folder> N|off   Set/clear a ModLoader folder priority override",
    "  profile-save-policy <profile> [--mode] [--save-root] [--backup-dir] [--retention] [--clear]   Set profile save policy",
    "  profile-variant <profile> <id|none>   Bind a profile to a launch variant",
    "  profile-launcher <profile> <exe|none>   Set a profile's launcher executable",
    "  profile-online <profile> <single-player|online|unspecified> [--acknowledge]   Declare whether the profile is for online or single-player play; a single-player managed launch requires verified offline arguments, and an online launch with enabled mods requires --acknowledge",
    "  profile-remove <profile> <mod>   Remove a mod from a profile",
    "  profile-all-off <profile>        Disable every mod (vanilla mode)",
    "  profile-all-on <profile>         Enable every mod in a profile",
    "  plan-run [profile] [--check-identical] [--json] [--game]   Preview files, sizes and overwrites without writing; --check-identical also reports destinations a run would skip or replace",
    "  prepare-run [profile] [--launch] [--no-modloader-profile] [--activate] [--force] [--json] [--game]   Materialize a profile (default: active); --activate sets the managed ModLoader profile; --force overrides preflight blockers; --json reports the journal and overrides",
    "  cleanup-run <journal> [--keep-ini] [--game]   Remove temporary materialized files",
    "  extract-stage <package> [options] Extract package into managed staging only",
    "  rollback <journal> [--game path] Restore a recorded install transaction",
    "  recover [game-root]              Recover an interrupted permanent install and interrupted managed save sessions",
];

fn print_command_usage()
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
fn print_command_help(command: &str)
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
fn command_line_name(line: &str) -> &str
{
    return line.split_whitespace().next().unwrap_or("");
}

fn print_plan_option_usage()
{
    println!("Plan options:");
    println!("  --game <path>                    Override game root");
    println!("  --profile <name>                 Profile name for generated plan");
    println!("  --include <source-root>          Include an optional/install root");
    println!("  --exclude <source-root>          Exclude an install root");
    println!("  --manifest                       Write package and plan manifests");
    println!();
}

fn print_default_usage()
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

fn handle_load_order_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut apply = false;
    let mut mo2 = false;
    let mut bethesda = false;
    let mut apply_activation = false;
    let mut dry_run = false;
    let mut import_list: Option<PathBuf> = None;
    let mut import_loot: Vec<PathBuf> = Vec::new();
    let mut export_list: Option<PathBuf> = None;
    let mut export_loot: Option<PathBuf> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut rules: Vec<(String, String)> = Vec::new();
    let mut clear_rules = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            "--mo2" => mo2 = true,
            "--bethesda" => bethesda = true,
            "--apply-activation" => apply_activation = true,
            "--dry-run" => dry_run = true,
            "--rule" => {
                let before = iter.next().ok_or_else(|| {
                    usage_error("--rule needs a before mod and an after mod")
                })?;
                let after = iter.next().ok_or_else(|| {
                    usage_error("--rule needs a before mod and an after mod")
                })?;
                rules.push((before, after));
            }
            "--clear-rules" => clear_rules = true,
            "--import-list" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--import-list needs a path"))?;
                import_list = Some(PathBuf::from(value));
            }
            "--import-loot" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--import-loot needs a path"))?;
                import_loot.push(PathBuf::from(value));
            }
            "--export-list" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--export-list needs a path"))?;
                export_list = Some(PathBuf::from(value));
            }
            "--export-loot" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--export-loot needs a path"))?;
                export_loot = Some(PathBuf::from(value));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("load-order takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if mo2 && bethesda
    {
        return Err(usage_error(
            "--mo2 and --bethesda describe different list formats; pass one",
        ));
    }
    let import_format = if mo2
    {
        ExternalOrderFormat::Mo2
    }
    else if bethesda
    {
        ExternalOrderFormat::Bethesda
    }
    else
    {
        ExternalOrderFormat::Plain
    };
    let list_operations = usize::from(import_list.is_some())
        + usize::from(!import_loot.is_empty())
        + usize::from(export_list.is_some())
        + usize::from(export_loot.is_some());
    if list_operations > 1
    {
        return Err(usage_error(
            "pass at most one of --import-list, --import-loot, --export-list or --export-loot",
        ));
    }
    let edits_rules = clear_rules || !rules.is_empty();
    if edits_rules && list_operations > 0
    {
        return Err(usage_error(
            "--rule and --clear-rules edit the profile; pass them without an import or export option",
        ));
    }
    if edits_rules
    {
        update_profile_order_rules(
            &game_root,
            &profile,
            if clear_rules
            {
                RuleClear::Clear
            }
            else
            {
                RuleClear::Keep
            },
            &rules,
        )?;
    }
    let exports_only = export_list.is_some() || export_loot.is_some();
    if exports_only && apply
    {
        return Err(usage_error(
            "--apply writes an imported order; export options only read the current one",
        ));
    }
    if let Some(path) = export_loot
    {
        let report = export_loot_userlist(&game_root, &profile, &path)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize LOOT export: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: exported {} ordering rule(s) for {} plugin(s) to {}",
                report.rules, report.plugins, report.path
            );
        }
        return Ok(());
    }
    if let Some(path) = export_list
    {
        let report = export_profile_order(
            &game_root,
            &profile,
            &path,
            if mo2
            {
                ExternalOrderFormat::Mo2
            }
            else
            {
                ExternalOrderFormat::Plain
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize export: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: exported {} mod(s) ({} enabled, {} disabled) as {} to {}",
                report.mods, report.enabled, report.disabled, report.format, report.path
            );
        }
        return Ok(());
    }
    if !import_loot.is_empty()
    {
        let report = import_loot_order(
            &game_root,
            &profile,
            &import_loot,
            if apply
            {
                DryRun::Apply
            }
            else
            {
                DryRun::Check
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize LOOT import: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: {} LOOT rule entries read, {} constraint(s), {} name(s) unmatched{}",
                report.rules,
                report.constraints.len(),
                report.unmatched.len(),
                if report.applied {
                    "; order applied"
                } else {
                    " (preview; pass --apply to write the order)"
                }
            );
            for name in &report.unmatched
            {
                println!("  unmatched: {name}");
            }
            for group in &report.unmatched_groups
            {
                println!("  unmatched group: {group}");
            }
            if report.persisted_rules > 0
            {
                println!(
                    "  stored {} rule(s) on the profile; a later solve keeps them",
                    report.persisted_rules
                );
            }
            print_load_order_body(&report.order, &report.constraints, &report.cycle);
        }
        if !report.cycle.is_empty()
        {
            return Err(AppError::Usage(format!(
                "LOOT import leaves an unsatisfiable cycle involving {}",
                report.cycle.join(", ")
            )));
        }
        return Ok(());
    }
    if let Some(path) = import_list
    {
        let imported = import_profile_order(
            &game_root,
            &profile,
            &path,
            ImportOrderOptions {
                format: import_format,
                apply_activation,
                dry_run,
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&serde_json::json!({
                "profile": profile,
                "matched": imported.matched,
                "unmatched": imported.unmatched,
                "activated": imported.activated,
                "deactivated": imported.deactivated,
            }))
            .map_err(|err| AppError::Tool(format!("serialize import: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        let applied = if dry_run { "would apply" } else { "applied" };
        println!(
            "profile `{profile}`: {} listed mod(s) {applied}, {} name(s) unmatched{}",
            imported.matched.len(),
            imported.unmatched.len(),
            if dry_run { " (dry run; nothing written)" } else { "" }
        );
        if imported.activated + imported.deactivated > 0
        {
            let activation = if dry_run { "would enable" } else { "enabled" };
            println!(
                "activation: {activation} {}, {} disabled",
                imported.activated, imported.deactivated
            );
        }
        for name in imported.unmatched
        {
            println!("  unmatched: {name}");
        }
        return Ok(());
    }
    let report = if apply
    {
        apply_load_order(&game_root, &profile)?
    }
    else
    {
        plan_load_order(&game_root, &profile)?
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize load order: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("profile: {}", report.profile);
        print_load_order_body(&report.order, &report.constraints, &report.cycle);
    }
    if !report.cycle.is_empty()
    {
        return Err(AppError::Usage(format!(
            "load order has an unsatisfiable cycle involving {}",
            report.cycle.join(", ")
        )));
    }
    return Ok(());
}

fn handle_preset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("preset needs a subcommand: inspect or mix"))?;
    let mut json = false;
    let mut dry_run = false;
    let mut output: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut overlay_from: Option<String> = None;
    let mut plan: Option<PathBuf> = None;
    let mut save_plan: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut only: Vec<String> = Vec::new();
    let mut positional: Vec<String> = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--output" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--output needs a path"))?;
                output = Some(PathBuf::from(value));
            }
            "--target" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--target needs a game-relative path"))?;
                target = Some(value);
            }
            "--from" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--from needs a mod id"))?;
                overlay_from = Some(value);
            }
            "--plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--plan needs a path"))?;
                plan = Some(PathBuf::from(value));
            }
            "--save-plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--save-plan needs a path"))?;
                save_plan = Some(PathBuf::from(value));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            "--only" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--only needs a selector"))?;
                only.push(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    return match subcommand.as_str()
    {
        "inspect" => handle_preset_inspect(&positional, OutputMode::from_json(json)),
        "diff" => handle_preset_diff(&positional, OutputMode::from_json(json)),
        "mix" => handle_preset_mix(
            &positional,
            PresetMixRequest {
                output,
                only,
                dry_run,
                save_plan,
            },
        ),
        "mix-plan" => handle_preset_mix_plan(
            &positional,
            PresetMixPlanRequest {
                plan,
                output,
                dry_run,
                json,
            },
        ),
        "export-patches" => handle_preset_export(
            &positional,
            PresetExportRequest {
                output,
                target,
                only,
                dry_run,
            },
        ),
        "diff-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_diff_profile(PresetProfileRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                json,
            })
        }
        "mix-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_mix_profile(PresetProfileMixRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                only: &only,
                plan: plan.as_deref(),
                save_plan: save_plan.as_deref(),
                dry_run,
                json,
            })
        }
        other => Err(AppError::Usage(format!(
            "unknown preset subcommand `{other}`; expected inspect, diff, mix, export-patches or mix-profile"
        ))),
    };
}

fn handle_preset_diff(positional: &[String], json: OutputMode) -> Result<(), AppError>
{
    if positional.len() < MIN_POSITIONALS
    {
        return Err(usage_error("preset diff needs <base> and <overlay> files"));
    }
    let base_text = read_preset_document(Path::new(&positional[0]))?.text;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let differences = diff_presets(&base_text, &overlay);
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&differences)
            .map_err(|err| AppError::Tool(format!("serialize preset diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if differences.is_empty()
    {
        println!("no differences");
        return Ok(());
    }
    print_preset_differences(&differences);
    return Ok(());
}

fn print_preset_differences(differences: &[crate::planning::PresetDifference])
{
    for difference in differences
    {
        let label = difference
            .section
            .as_deref()
            .map(|section| format!("[{section}] {}", difference.key))
            .unwrap_or_else(|| difference.key.clone());
        match (&difference.base, &difference.overlay)
        {
            (Some(base), Some(overlay)) => println!(
                "{label}: base={} (line {}) overlay={} (line {})",
                base.value, base.line, overlay.value, overlay.line
            ),
            (Some(base), None) => {
                println!(
                    "{label}: base={} (line {}) (only in base)",
                    base.value, base.line
                );
            }
            (None, Some(overlay)) => println!(
                "{label}: overlay={} (line {}) (only in overlay)",
                overlay.value, overlay.line
            ),
            (None, None) => {}
        }
    }
}

struct PresetExportRequest
{
    output: Option<PathBuf>,
    target: Option<String>,
    only: Vec<String>,
    dry_run: bool,
}

fn handle_preset_export(
    positional: &[String],
    request: PresetExportRequest,
) -> Result<(), AppError>
{
    if positional.len() < MIN_POSITIONALS
    {
        return Err(usage_error(
            "preset export-patches needs <base> and <overlay> files",
        ));
    }
    let Some(target) = request.target else {
        return Err(usage_error(
            "preset export-patches needs --target <game-relative path>",
        ));
    };
    let Some(output) = request.output else {
        return Err(usage_error("preset export-patches needs --output <file>"));
    };
    let base_text = read_preset_document(Path::new(&positional[0]))?.text;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let document = preset_patch_document(&base_text, &overlay, &request.only, &target)?;
    let operations = document
        .get("patches")
        .and_then(|patches| patches.get(&target))
        .and_then(serde_json::Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    println!("operations: {operations}");
    if request.dry_run
    {
        println!("dry run: would write {}", output.display());
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize preset patches: {err}")))?;
    write_text_atomic(&output, &format!("{text}\n"))?;
    println!("wrote: {}", output.display());
    return Ok(());
}

fn handle_preset_inspect(positional: &[String], json: OutputMode) -> Result<(), AppError>
{
    let path = positional
        .first()
        .ok_or_else(|| usage_error("preset inspect needs a file"))?;
    let entries = inspect_preset(Path::new(path))?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&entries)
            .map_err(|err| AppError::Tool(format!("serialize preset: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    for entry in &entries
    {
        let section = entry
            .section
            .as_deref()
            .map(|section| format!("[{section}] "))
            .unwrap_or_default();
        println!("{section}{} = {} (line {})", entry.key, entry.value, entry.line);
    }
    return Ok(());
}

struct PresetMixRequest
{
    output: Option<PathBuf>,
    only: Vec<String>,
    dry_run: bool,
    save_plan: Option<PathBuf>,
}

fn handle_preset_mix(
    positional: &[String],
    request: PresetMixRequest,
) -> Result<(), AppError>
{
    if positional.len() < MIN_POSITIONALS
    {
        return Err(usage_error("preset mix needs <base> and <overlay> files"));
    }
    let Some(output) = request.output else {
        return Err(usage_error("preset mix needs --output <file> (or --dry-run)"));
    };
    let base = read_preset_document(Path::new(&positional[0]))?;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let mixed = mix_presets(&base.text, &overlay, &request.only);
    println!("applied: {}", mixed.applied);
    for key in &mixed.unmatched_keys
    {
        println!("unmatched key: {key}");
    }
    for selector in &mixed.unmatched_selectors
    {
        println!("selector matched nothing: {selector}");
    }
    if let Some(plan_path) = &request.save_plan
    {
        let picks = vec![PresetMixPlanPick {
            from: positional[1].clone(),
            only: request.only.clone(),
        }];
        let document = preset_mix_plan_document(&picks);
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
        write_text_atomic(plan_path, &format!("{text}\n"))?;
        println!("plan: {}", plan_path.display());
    }
    if request.dry_run
    {
        println!("dry run: would write {}", output.display());
        return Ok(());
    }
    let content = encode_text_strict(&mixed.text, base.encoding).map_err(|detail| {
        AppError::Usage(format!("cannot write {}: {detail}", output.display()))
    })?;
    write_bytes_atomic(&output, &content)?;
    println!("wrote: {}", output.display());
    return Ok(());
}

struct PresetMixPlanRequest
{
    plan: Option<PathBuf>,
    output: Option<PathBuf>,
    dry_run: bool,
    json: bool,
}

fn handle_preset_mix_plan(
    positional: &[String],
    request: PresetMixPlanRequest,
) -> Result<(), AppError>
{
    let Some(base_path) = positional.first() else {
        return Err(usage_error("preset mix-plan needs a <base> file"));
    };
    let Some(plan_path) = request.plan else {
        return Err(usage_error("preset mix-plan needs --plan <file>"));
    };
    let Some(output) = request.output else {
        return Err(usage_error(
            "preset mix-plan needs --output <file> (or --dry-run)",
        ));
    };
    let base = read_preset_document(Path::new(base_path))?;
    let picks = read_preset_mix_plan(&plan_path)?;
    let (mixed_text, reports) = mix_preset_plan(&base.text, &picks)?;
    let applied: usize = reports.iter().map(|report| report.applied).sum();
    if request.json
    {
        let document = serde_json::json!({
            "base": base_path,
            "output": output.display().to_string(),
            "applied": applied,
            "picks": reports,
        });
        let report_text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
        println!("{report_text}");
    }
    else
    {
        println!("applied: {applied}");
        for (index, report) in reports.iter().enumerate()
        {
            println!(
                "pick {}: {} applied {}",
                index + 1,
                report.source,
                report.applied
            );
            for key in &report.unmatched_keys
            {
                println!("  unmatched key: {key}");
            }
            for selector in &report.unmatched_selectors
            {
                println!("  selector matched nothing: {selector}");
            }
        }
    }
    if request.dry_run
    {
        if !request.json
        {
            println!("dry run: would write {}", output.display());
        }
        return Ok(());
    }
    let content = encode_text_strict(&mixed_text, base.encoding).map_err(|detail| {
        AppError::Usage(format!("cannot write {}: {detail}", output.display()))
    })?;
    write_bytes_atomic(&output, &content)?;
    if !request.json
    {
        println!("wrote: {}", output.display());
    }
    return Ok(());
}

fn handle_review_queue_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("review-queue takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report = collect_review_queue(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize review queue: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {}", report.profile);
    if report.entries.is_empty()
    {
        println!("no packages awaiting review");
        return Ok(());
    }
    println!("{} package(s) awaiting review", report.entries.len());
    for entry in &report.entries
    {
        println!();
        let shadow_note = match &entry.shadowed_by
        {
            Some(winner) =>
            {
                format!(" [fully shadowed by {winner}: approving installs nothing]")
            }
            None => String::new(),
        };
        println!(
            "{} ({}, {} root(s), {} step(s)){shadow_note}",
            entry.id,
            entry.shape.as_deref().unwrap_or("unknown shape"),
            entry.roots.len(),
            entry.manual_steps
        );
        for root in &entry.roots
        {
            let note = if root.runtime_file
            {
                " [runtime-layer file: a run never copies it]"
            }
            else
            {
                ""
            };
            println!(
                "  {} -> {} ({}){note}",
                root.source, root.target, root.kind
            );
        }
        println!("  approve: sa-mod-manager {}", entry.approve);
    }
    return Ok(());
}
