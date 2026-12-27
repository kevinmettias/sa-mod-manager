# Working on SA Mod Manager as an agent

This file says where to look and what to run. It does not repeat the documents it names.

## Where things are

| Question | Read |
|---|---|
| What the program does, and every command with an example | `README.md`: find the heading with `grep -n '^## ' README.md`, then read that part. It is long; do not read it whole |
| Which layer owns what, and how a game adapter and its strategies fit | `docs/architecture.md` |
| What is done and what is left | `docs/plans/status.md` |
| Package data: `package.toml`, save layouts, progress, maps | `packages/<package>/`, and `packages/gta-sa` as the fullest example |
| Save and archive formats | `docs/formats/` |
| JSON the commands print | `docs/api/` |
| Which code belongs in XVPE and which stays here | `docs/plans/xvpe-migration.md`, `docs/plans/xvpe-boundary-inventory.md` |

The programs are thin: `src/` holds the command line and the Steam shim. The window is
`crates/sa-mod-manager-desktop`, and both call the same functions in `crates/sa-mod-manager-engine`, which
does everything that touches a game folder. Below it, `crates/sa-mod-manager-packages` finds, checks and
reads packages, and `crates/sa-mod-manager-foundation` holds errors, paths and safe writes. A crate can only
use the ones below it.

## Rules

- **Work on `dev`.** Other sessions may have files open or staged here. Commit only the paths you
  changed, by name.
- **What is specific to one game goes in that game's package**, as data where data can express it:
  launch, deployment, save locations and formats, editors, checklists, maps. Adding a game should not
  need a change to the program. Do not start a second plugin mechanism beside the packages.
- **The program names no game.** No code of the program, only comments and tests, may write a game's id,
  loader or file down: it reads them from packages, and a missing package is an error that says so.
  `tests/architecture.rs` checks this and which crate may use which.
- **Name a module for what it holds.** When a file grows too large, extract a real `mod` with a name of
  its own. Never `include!`, and never `part_01`, `sections/` or another name that is only a position.
- **Do not run `cargo fmt`.** Braces stand on their own line here, and functions end in an explicit
  `return`; rustfmt undoes the first.
- **A real game folder and real saves belong to somebody.** Try things out on a copy of `test-game/`, a
  temporary folder, or a dry run (`gc --dry-run`, `mod remove <id> --dry-run`). `preflight`, `last-run`,
  `steam status`, `doctor` without `--fix` and `games` without `--register` or `--forget` change no game and no
  save; they only write a line in a log of the manager or refresh what it remembers. Do not
  commit a save, an image or a screenshot.

## Checking a change

While you work, test what you changed:

```powershell
cargo test --locked -p sa-mod-manager-gta-sa-save   # one crate
cargo test --locked --test smoke_strategies         # one of the suites in tests/
cargo test --locked --test architecture             # layers, names, fixtures
```

Once, when it lands, what `.github/workflows/ci.yml` runs:

```powershell
cargo build --locked --workspace --all-targets
cargo check --locked --workspace --lib --bins
cargo test --locked --workspace --all-targets
cargo clippy --locked --workspace --all-targets -- -D clippy::correctness -A clippy::style -A clippy::complexity
```

- `tests/smoke_*.rs` run the real binary against temporary folders. A change to deployment, launch,
  saves or packages needs the matching one, not only unit tests.
- `tests/real_data.rs` skips, and says so, unless its environment variables name copies of real saves.
  A green run without them has not checked a real save.
- A change to how games are deployed or launched is finished when `preflight <profile>` still passes for
  the profiles that exist, not when the tests are green.
- `cargo run` finds package data in `packages/`, so an edit there needs no rebuild. Steam starts the
  release build, so a launcher change also needs `cargo build --locked --release`.

## When something fails for the person using it

Read the logs before asking for the error text. `docs/steam-launch-prompt.md` describes them:

- `%APPDATA%\sa-mod-manager\logs\errors.log`: every failed command, panic and recovered save session.
- `%APPDATA%\sa-mod-manager\logs\shim.log`: each launch from Steam, with exit codes and the errors shown.
- `<game>\.sa-mod-manager\logs\`: the log of one game.
