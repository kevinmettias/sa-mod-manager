# Writing a game package

This document is for a programmer who wants SA Mod Manager to support a game it does not know, and who
wants to give that support to other people. You need the released program and this document. You do not
need the source code.

Support for a game is a folder of text files, called a **package**. Most games need nothing else. Where
text files are not enough, the package can bring a small program of its own, a **module**, which the
manager runs in a sandbox.

The examples are for a made-up game called Skylark. Commands are written as `sa-mod-manager`; use the
full path of the program if it is not on your `PATH`.

## Contents

1. [What a package is](#1-what-a-package-is)
   - [Words used here](#words-used-here)
   - [Where packages are found](#where-packages-are-found)
   - [Two packages with the same id](#two-packages-with-the-same-id)
   - [`package.toml`](#packagetoml)
   - [Ids](#ids)
   - [Which files a package may hold](#which-files-a-package-may-hold)
   - [Building on another package](#building-on-another-package)
   - [Conflicts between packages](#conflicts-between-packages)
2. [The smallest working package](#2-the-smallest-working-package)
   - [The files](#the-files)
   - [Trying it out](#trying-it-out)
   - [What each file is for](#what-each-file-is-for)
   - [How the program recognises the content of a mod](#how-the-program-recognises-the-content-of-a-mod)
3. [Three levels](#3-three-levels)
   - [Level 1: data only](#level-1-data-only)
   - [Level 2: choosing a strategy](#level-2-choosing-a-strategy)
   - [Level 3: a module of your own](#level-3-a-module-of-your-own)
4. [Reference: capability files](#4-reference-capability-files)
   - [Rules for all of them](#rules-for-all-of-them)
   - The game: [`game.toml`](#gametoml), [`discovery.toml`](#discoverytoml), [`variants.toml`](#variantstoml), [`launch.toml`](#launchtoml), [`special-k.toml`](#special-ktoml), [`graphics-overlays.toml`](#graphics-overlaystoml), [`tool-package.toml`](#tool-packagetoml), [`memory.toml`](#memorytoml), [`byte-tools.toml`](#byte-toolstoml)
   - Installing mods: [`placement.toml`](#placementtoml), [`components.toml`](#componentstoml), [`compatibility.toml`](#compatibilitytoml), [`readme.toml`](#readmetoml), [`context-rules.toml`](#context-rulestoml), [`shapes.toml`](#shapestoml), [`categories.toml`](#categoriestoml)
   - Policies: [`deployment.toml`](#deploymenttoml), [`conflicts.toml`](#conflictstoml), [`load-order.toml`](#load-ordertoml), [`strategies.toml`](#strategiestoml)
   - Checks: [`dependencies.toml`](#dependenciestoml), [`infrastructure.toml`](#infrastructuretoml), [`bootstrap.toml`](#bootstraptoml), [`diagnostics.toml`](#diagnosticstoml), [`hazards.toml`](#hazardstoml), [`compatibility-rules.json`](#compatibility-rulesjson), [`adopt.toml`](#adopttoml)
   - Saves: [`saves.toml`](#savestoml), [`save-layout.toml`](#save-layouttoml), [`save-editor.toml`](#save-editortoml), [`progress.toml`](#progresstoml), [`story.toml`](#storytoml), [`skills.toml`](#skillstoml), [`prices.toml`](#pricestoml), [`achievements.toml`](#achievementstoml), [`world-map.toml`](#world-maptoml)
   - Modules: [`codecs.toml`](#codecstoml), [`plugins.toml`](#pluginstoml)
5. [Modules](#5-modules)
   - [What a module exports](#what-a-module-exports)
   - [What the host offers a module](#what-the-host-offers-a-module)
   - [Limits](#limits)
   - [Contract version](#contract-version)
   - [Codec operations](#codec-operations)
   - [A minimal module in Rust](#a-minimal-module-in-rust)
6. [Reference: plugin operations](#6-reference-plugin-operations)
   - [How to read this part](#how-to-read-this-part)
   - [Operations that allow or refuse an action](#operations-that-allow-or-refuse-an-action)
   - [Finding and starting the game](#finding-and-starting-the-game)
   - [Importing and planning a mod](#importing-and-planning-a-mod)
   - [Strategies of your own](#strategies-of-your-own)
   - [Conflicts](#conflicts)
   - [Saves](#saves)
   - [Archives](#archives)
   - [Diagnosis](#diagnosis)
   - [Tool operations](#tool-operations)
7. [Checking a package and giving it away](#7-checking-a-package-and-giving-it-away)

## 1. What a package is

A package is one folder. It holds `package.toml`, which says what the package is, and one file for each
thing the package describes: how to recognise the game, how to start it, where mods go, where the saves
are. A package can be zipped and given to somebody else as it is.

### Words used here

| Word | Meaning |
|---|---|
| package | The folder described above. |
| capability | One thing a package can describe, such as `discovery` or `saves`. Each has its own file. |
| host | The manager program, seen from the package. |
| game root | The folder the game is installed in. Paths in a package are relative to it unless the text says otherwise. |
| adapter | The id of the game a package is for. |
| mod library | The manager's own copy of every imported mod. It lies in `<game root>\.sa-mod-manager\`. |
| profile | A named list of mods with their order and options. `default` exists from the start. |
| materialize | To put the files of a profile's mods into the game folder. |
| run | To materialize a profile, start the game, wait until it ends, and put the game folder back. |
| journal | The record of a run. It is what the game folder is put back from. |
| strategy | A named way of doing one step, for example `copy` for putting files into the game. |
| module | A WebAssembly file (`.wasm`) in the package. |
| plugin | A module that answers questions of the host, one operation per question. |
| codec | A module that reads the game's own file formats. |
| store launcher | The program of a shop that starts the game, for example Steam. |

### Where packages are found

A **package root** is a folder whose subfolders are packages. The program looks in these roots, in this
order:

1. **Configured roots**: the folders of `package_roots` in the program's `config.json`, or, when it is
   set, of the environment variable `SA_MOD_MANAGER_PACKAGE_ROOTS`. Several folders in the variable are
   separated by `;` on Windows and `:` elsewhere. They are searched in the order you list them.
2. **Installed packages**: `%APPDATA%\sa-mod-manager\packages\`.
3. **Bundled packages**: `packages\` beside the program.

A root that does not exist is skipped. In a root, every subfolder is taken for a package, and loose files
are ignored. While you write a package, point a configured root at the folder *above* it:

```powershell
$env:SA_MOD_MANAGER_PACKAGE_ROOTS = "D:\my-packages"   # holds D:\my-packages\skylark\package.toml
sa-mod-manager packages
```

`packages` lists the roots that were searched, every package with the root it came from, and the reason
for each package that was refused.

### Two packages with the same id

The id of a package is the name of its folder. When two roots hold a package with the same id, the one in
the earlier root is used and the other is **shadowed**: it is listed, and does nothing. That is how you
replace a bundled package with your own version.

An earlier package shadows a later one **even when it is refused**. A broken `gta-sa` among the installed
packages therefore leaves you with no `gta-sa` at all; the working bundled one does not take over. Run
`packages` when a game has disappeared.

### `package.toml`

Every package has this file. A subfolder of a root without it is listed as refused.

```toml
# package.toml
id = "skylark"
version = "0.1.0"
contract = "1.0"
adapter = "skylark"
capabilities = ["game", "discovery", "placement", "launch"]
```

| Key | Type | Required | Meaning |
|---|---|---|---|
| `id` | string | yes | The package id. It has to be the name of the folder. |
| `version` | string | yes | Your version, not empty. Write `MAJOR.MINOR` or `MAJOR.MINOR.PATCH`: anything else is accepted, but no other package can then ask for a version of yours. |
| `contract` | string | yes | The version of these rules the package was written for. Write `"1.0"`, or the version that a field you use needs; see below. |
| `adapter` | string | yes | The game id. Usually the same as `id`. No two loaded packages may have the same one; see [below](#conflicts-between-packages). |
| `capabilities` | list of strings | yes | One entry for each capability file of the package. |
| `depends` | list of strings | no | The packages this one builds on; see [below](#building-on-another-package). |

**The contract version.** The host has one contract version for packages, at present `1.12`. A package loads
when its contract has the same first number. The second number grows when a field is added that a package can
do without:

| Contract | Added |
|---|---|
| `1.1` | `run_in_window` in the `[game]` table of [`game.toml`](#gametoml); `packed` of an `[[format.array]]` in `save-layout.toml` |
| `1.2` | `drawings` in the `[icons]` table of [`world-map.toml`](#world-maptoml) |
| `1.3` | the files [`memory.toml`](#memorytoml) and [`byte-tools.toml`](#byte-toolstoml) |
| `1.4` | `satellite` in the `[image]` table of [`world-map.toml`](#world-maptoml) |
| `1.5` | `taken_back` in an `[[available]]` table of [`story.toml`](#storytoml) |
| `1.6` | `sum`, `any_of` and `at_most` in a state of [`progress.toml`](#progresstoml), and `at_least` beside `at_most` |
| `1.7` | `listed_under` in a `[[places]]` table of [`world-map.toml`](#world-maptoml), and `named` in its `position` |
| `1.8` | In a `[[places]]` table of [`world-map.toml`](#world-maptoml): `items` and `position` can be left out, and there are `symbol` and `only_with`. A codec can give each place a name and a note; `no_bit` in a `when` and `written_along` in `save-editor.toml` |
| `1.9` | `[[wording]]` in [`progress.toml`](#progresstoml) and in [`story.toml`](#storytoml), and `only_for` in an `[[available]]` table of the latter; `percent` in [`save-editor.toml`](#save-editortoml); `optional` in a `[[format.anchor]]` of `save-layout.toml`, and `order` beside a `count_field` in `progress.toml` |
| `1.10` | `[[live.list]]` and `[[live.number]]` in [`world-map.toml`](#world-maptoml) |
| `1.11` | `no_positions` in a `[[layer]]` of [`world-map.toml`](#world-maptoml) |
| `1.12` | `by_hand` in a `state` of [`progress.toml`](#progresstoml), for a category whose items the save does not record |

So a package can be newer than the manager it is used with, and the other way round:

- **The package is made for this version or an earlier one.** A field that the manager does not know is a
  typing mistake, and the package is refused with the name it is nearest to. In `package.toml` itself this
  holds only for the version of the manager; under an earlier one unknown keys are ignored.
- **The package is made for a later version**, `1.2` for example. A field that the manager does not know is
  left out, and the package works without it. `doctor` and `preflight` say that a later manager would use
  more of it. If something else cannot be read, the package is refused with both versions and the reason.
- The files that are read later, such as `progress.toml` and `world-map.toml`, are read whole or not at all,
  because a condition left out would tick off or change the wrong thing. When one of them has a field of a
  later version, the checklist or the map says so, and everything else of the game works.
- **Another first number** is always refused.

State the lowest version that has every field you use. (Modules have a contract version of their own; see
[Contract version](#contract-version).)

### Ids

| Id of | Allowed |
|---|---|
| a package, game, capability, component, strategy, check, log, hazard | Lowercase letters, digits and single hyphens. Starts and ends with a letter or digit. At most 64 characters: `skylark`, `skylark-tools`. |
| a variant | The same, and parts can be joined by single dots: `pc-1.0`. |
| a codec or plugin | Parts of the first form joined by dots, at most 96 characters: `skylark.tools`. The part before the first dot is the namespace; use your package id. |
| a destination (see [`placement.toml`](#placementtoml)) | Lowercase letters, digits, `-` and `_`, but no `--` and no `__`. Starts and ends with a letter or digit. At most 64 characters. |

### Which files a package may hold

The list `capabilities` and the files have to agree:

- A capability in the list without its file: the package is refused.
- A capability file that is there and not in the list: refused.
- A capability that is listed twice: refused.
- Any other `.toml` or `.json` file directly in the package folder: refused. Files in subfolders and files
  with other endings, such as `README.md` or `modules\skylark.wasm`, are not looked at.
- Everything in the package has to be an ordinary file or folder. Links are refused.

The names are these. Two of them do not follow from the file name.

| Capability | File |
|---|---|
| `package-shapes` | `shapes.toml` |
| `content-categories` | `categories.toml` |
| `compatibility-rules` | `compatibility-rules.json` |
| `game`, `discovery`, `variants`, `launch`, `special-k`, `graphics-overlays`, `tool-package`, `memory`, `byte-tools`, `placement`, `components`, `compatibility`, `readme`, `context-rules`, `deployment`, `conflicts`, `load-order`, `strategies`, `dependencies`, `infrastructure`, `bootstrap`, `diagnostics`, `hazards`, `adopt`, `saves`, `save-layout`, `save-editor`, `progress`, `story`, `skills`, `world-map`, `codecs`, `plugins` | the name with `.toml` |

A capability with any other id is an **extension**. It needs a file `<id>.toml` or `<id>.json`, not both,
which has to be valid TOML or JSON. The host does nothing else with it. So a misspelt capability name,
together with a misspelt file name, is not an error, and has no effect.

### Building on another package

`depends` names packages whose content yours takes over:

```toml
depends = ["skylark-parts", "skylark-archives >= 1.0"]
```

An entry is a package id, or a package id, a space, one of `>=`, `>`, `<=`, `<`, `=`, a space, and a
version of numbers (`1.0` or `1.0.2`). If the other package is missing, was refused, or has the wrong
version, yours is refused. Packages that depend on each other in a circle are all refused.

What your package says itself comes first; a dependency fills in the rest.

| Capability | What a dependency adds |
|---|---|
| `discovery`, `variants`, `infrastructure`, `components`, `context-rules`, `dependencies`, `readme`, `bootstrap`, `diagnostics`, `adopt`, `game`, `codecs`, `plugins`, `strategies` | Its entries, beside yours. |
| `hazards` | Its rules, except those whose id you use yourself. |
| `launch` | Its lists. Its strategy only when your package names none. |
| `placement` | Destinations and other keyed entries you do not have, and its lists. Its strategy, `loader_destination` and `apply_order` only when you have none. `keep_unknown_folders` is on when either package turns it on; `preserve_source_trees` is on only when both have it on. |
| `saves` | Its lists, and the folders of variants you do not name. `strategy`, `local_app_data_folder` and `steam_app_id` only when you have none. `recursive` is on when either package has it on. |
| `deployment`, `conflicts`, `load-order` | The whole file of the first dependency that has one, when your package has none. |
| `compatibility` | Its manual payloads, its installer and tool-step extensions, and of `[content]` the asset families, risks, `plugin_config_names`, `script_replacement_suffixes`, `image_replacement_folder`, `image_replacement_suffixes` and `wholesale_archive_suffixes`. The rest of `[content]` stays your own. |
| `compatibility-rules` | Its rules, except those whose id you use yourself. |
| `shapes`, `content-categories` | Those of a game, behind yours. Those of a shared package are for every game, with or without `depends`. |
| `special-k`, `tool-package` | The file of the first dependency that has one, when your package has none. |

Two traps:

- `recursive` in `saves.toml` is on by default. A dependency with a `saves.toml` that does not mention it
  turns your `recursive = false` on again.
- When two dependencies give one custom strategy id different plugins, your package is refused until it
  declares the strategy itself.

A package that recognises a game holds `game.toml`, a `discovery.toml` with at least one executable, or a
plugin with the operation [`discover_install`](#discover_install). A package with none of these is a
**shared package**: something other packages build on. Its components, shapes and categories are for every
game. So give a package that extends a game a `game.toml` of its own; then they stay with that game.

### Conflicts between packages

Some things may be claimed by one package only:

- an `adapter`;
- a plugin id, unless module, contract and module path are the same;
- an id in `dependencies.toml`, unless the definitions are the same;
- a rule id in `compatibility-rules.json`, unless the rules are the same;
- an id, a role and a pattern in `components.toml` of shared packages;
- a shape id and the `fallback` shape, and a shape pattern of shared packages;
- a category id, a category pattern and the `fallback` category of shared packages.

When two loaded packages claim the same one, the package from the better-known source keeps it: a bundled
one before an installed one, and that before one in a folder you added. The other is refused, and `packages`
says who has the claim and what you can do. So a package you give away never takes a bundled game from
anybody. Two packages from the same source are **both refused**.

- To **replace** a package, give yours the same id. It then has to be complete: nothing is taken over from
  the one it shadows. It keeps the claims of the package it replaces, and may not take over those of another.
- To **extend** a package, give yours an `id` and an `adapter` of its own, and `depends` on the first.
  Yours recognises the same game folder, and speaks for it from then on.
- When **two games share something**, two editions that write the same saves for instance, put it in a third
  package that has no `discovery`, and let both depend on that one. A save layout, a checklist, a map and the
  codecs they name work from there. It counts for the games that depend on it, and for no other.

Two packages that recognise the same folder, and do not depend on each other, leave the program with two
games in one folder. It then refuses to work on that folder, whatever the source of the packages.

The bundled packages already hold the usual shapes and categories, with their fallbacks. Give your own ids
your game's name as a prefix, and leave the fallbacks to them.

## 2. The smallest working package

### The files

Make a folder `skylark` with these five files. The game's program is `Skylark.exe`, and the game reads
its data from a folder `Content` beside it.

```toml
# package.toml
id = "skylark"
version = "0.1.0"
contract = "1.0"
adapter = "skylark"
capabilities = ["game", "discovery", "placement", "launch"]
```

```toml
# game.toml
[game]
name = "Skylark"
```

```toml
# discovery.toml
[discovery]
executables = ["Skylark.exe"]
```

```toml
# placement.toml
strategy = "destination-map"
game_directories = ["Content"]

[destinations]

[overlay]
folders = ["Content"]
```

```toml
# launch.toml
[launch]
strategy = "exe"
direct_programs = ["Skylark.exe"]
```

### Trying it out

Work on a copy of the game folder. In the commands below the package is in `D:\my-packages\skylark`, the
game in `D:\Games\Skylark`, and `D:\mods\better-sky` is a mod: a folder with
`Content\Textures\sky.dds` in it. An archive works the same way as a folder.

```powershell
$env:SA_MOD_MANAGER_PACKAGE_ROOTS = "D:\my-packages"

# Is the package loaded?
sa-mod-manager packages

# Is the game found? --register makes the program remember it.
sa-mod-manager games --roots D:\Games --register

# What would be installed? Then import the mod into the library.
sa-mod-manager import D:\mods\better-sky --dry-run --game D:\Games\Skylark
sa-mod-manager import D:\mods\better-sky --game D:\Games\Skylark

# Turn the mod on, and check the profile.
sa-mod-manager profile-add default better-sky --game D:\Games\Skylark
sa-mod-manager preflight default --game D:\Games\Skylark

# Show what would be started, without starting it.
sa-mod-manager launch-active --dry-run --game D:\Games\Skylark

# Put the files in place, start the game, and put the folder back when it ends.
sa-mod-manager prepare-run default --launch --game D:\Games\Skylark
```

`games` answers with something like this:

```text
Skylark [skylark] D:\Games\Skylark
  instance id: skylark-d_games_skylark
  Skylark (skylark): Skylark.exe
    strategies: placement=destination-map deployment= load-order= conflict= launch=exe saves= bootstrap=
```

`import` prints the id it gave the mod; use that id in `profile-add`. `preflight` should say
`blockers: none`. To put files in place without starting the game, leave out `--launch`; `prepare-run`
then names a journal, and `cleanup-run <journal> --game <folder>` puts the game folder back.

### What each file is for

- `game.toml` gives the name shown to the user. Without it the game id is shown.
- `discovery.toml` says how the game folder is recognised.
- `placement.toml` says which files of a mod belong to the game, and where they go. `game_directories` finds
  the content, `[overlay]` keeps the folder `Content` in its path, and the empty `[destinations]` means that
  all of it goes to the game root. Without the file, or without `game_directories` here, the mod is imported
  and **nothing in it is installed**.
- `launch.toml` says which program is the game. Without it the game cannot be started from the manager:
  the launch fails with `game executable not found`.

What you did not say has a default. Without `variants.toml` the game has one variant, named after the
adapter. Without `deployment.toml` files are copied. Without `conflicts.toml` the later mod wins where two
have the same file. Without `load-order.toml` mods go in the order of the profile. Without `saves.toml` the
program does not know the game's saves, and leaves them alone.

### How the program recognises the content of a mod

This is the part that most often surprises. A **destination** says where files go; it does not say which
files are taken. A mod whose files nothing recognises gives an empty plan (`operations: none`). For each
file the host asks these in turn, and the first answer counts:

1. your plugin with [`detect_install_candidate`](#detect_install_candidate);
2. your plugin with [`classify_entry`](#classify_entry);
3. the rules of your [`components.toml`](#componentstoml);
4. the host's own rules, which use your data: loader files at the top of the mod (`loaders` in
   `discovery.toml`), component rules of shared packages, archive files, plugin settings files, loose
   content (`[content]` in [`compatibility.toml`](#compatibilitytoml)), and `game_directories` in
   `placement.toml`.

Most games need only data for this. The ways differ in what they take from a mod, and in the kind of
content they call it:

| You write | What is taken | Kind of content |
|---|---|---|
| `game_directories = ["Content"]` in `placement.toml` | The folder that holds `Content`, with everything beside it, also a `readme.txt`. `Content` keeps its name. | `mod-content` |
| `loose_game_folders = ["content"]` in `compatibility.toml` | The folder `Content` only. | `mod-content` |
| `loose_extensions = ["dds"]` in `compatibility.toml` | Files with that ending. One that lies deeper than one folder brings its folder along. | `direct-managed` |
| a rule in `components.toml` | The folder each matching file is in, or with `source_root = "top"` the whole top folder. | the `strategy` of the component, or its id when it has none |

A kind says what the content is, and your `placement.toml` says where that goes: `[routes]` gives a kind one
of your destinations, and a destination called like the kind needs no route. A kind you say nothing about
goes to the game root. The kinds of the bundled package `component-recognition` are
[listed below](#kinds-of-content); `direct-managed` is a fixed destination of the host.

**What is taken is copied without the name of the folder it came from.** A mod that consists of
`content\Textures\sky.dds` ends up as `Textures\sky.dds` with `loose_game_folders`. `[overlay] folders`
keeps the name, and so does a destination that ends in it.

Four settings that work for a mod with and without a readme, and with and without a folder around it. All
but the first need `compatibility` in the list of capabilities.

**Mods hold folders of the game**, and everything beside them belongs to the mod too:

```toml
# placement.toml
game_directories = ["Content"]

[destinations]
mod-content = ""
```

**The game reads one folder.** Only `Content` is taken out of the mod, and nothing beside it:

```toml
# placement.toml
[destinations]

[overlay]
folders = ["Content"]
```

```toml
# compatibility.toml
[content]
loose_game_folders = ["content"]
```

**Each mod has a folder of its own**, here `Mods\<mod id>\Content`. No `[overlay]` this time, because the
destination already ends in the folder's name:

```toml
# placement.toml
[destinations]
mod-content = "Mods/{package}/Content"
```

```toml
# compatibility.toml
[content]
loose_game_folders = ["content"]
```

**Mods are loose files**, which the game reads from one folder:

```toml
# placement.toml
[destinations]
direct-managed = "Content/Textures"

[overlay]
folders = ["Content"]
```

```toml
# compatibility.toml
[content]
loose_extensions = ["dds"]
```

Documentation and uninstall folders of a mod are never installed. Folders beside recognised content that
nothing recognises are reported as `optional source skipped`.

Some files a run never puts in place, whatever your rules say: the game's executables and the loader files
of `discovery.toml`, and files that count as save games. Loader files have commands of their own:
`bootstrap-plan`, `bootstrap-install` and `bootstrap-uninstall`.

## 3. Three levels

Start at the first level. Go up only when the game needs it.

### Level 1: data only

Text files, as above. Add them when you need them; [part 4](#4-reference-capability-files) has all of them.
A good order is `variants.toml` for more than one edition, `saves.toml` for save games, `bootstrap.toml` for
what a game needs before it loads mods, and `hazards.toml` and `diagnostics.toml` for warnings.
`save-layout.toml`, `progress.toml` and `world-map.toml` describe the inside of a save, and give the user a
save editor, a checklist and a map.

### Level 2: choosing a strategy

For seven steps the host has more than one way of doing them, or lets you bring your own. You choose by
name.

| Step | Where | Names of the host | When you say nothing |
|---|---|---|---|
| placement | `strategy` in `placement.toml` | `destination-map` | `destination-map` |
| deployment | `[deployment] strategy` in `deployment.toml` | `copy`, `link`, `overlay` | `copy` |
| conflicts | `[conflicts] strategy` in `conflicts.toml` | `path`, `resource-identity` | `path` |
| load order | `[load_order] strategy` in `load-order.toml` | `profile`, `alphabetical`, `none` | the order of the profile |
| launch | `[launch] strategy` in `launch.toml` | `exe` | `exe`, if there is a `launch.toml` |
| saves | `[saves] strategy` in `saves.toml` | `rule-scan` | `rule-scan` |
| bootstrap | `strategy` in `bootstrap.toml` | `verification-rules` | `verification-rules` |

What they do:

- **`destination-map`** sends each recognised part of a mod to the folder that `[destinations]` gives for
  its destination id.
- **`copy`** copies the files of the mods into the game folder.
- **`link`** links them to the mod library instead, which saves time and space. Files the host generates,
  and a permanent install from a folder of the user's, are still copied.
- **`overlay`** never changes the game folder. The game is started inside a virtual file system in which
  the mods' files seem to be there. A permanent install is refused, and `prepare-run` cannot put the files
  in place; the launch shows them to the game, unless the user sets another mode for the profile.
- **`path`**: two mods conflict when they write the same path. The later mod in the user's order wins.
- **`resource-identity`** is `path` for a game whose mod loader merges some files itself. Files that
  `mergeable_files` and `mergeable_suffixes` in `compatibility.toml` name are then no conflict, when they
  lie in the folder of the runtime that has the capability `folder-priorities` in `infrastructure.toml`.
- **`profile`**, **`alphabetical`** and **`none`** all apply mods by the load order number of the profile,
  and by id where numbers are equal: the user's order counts in every game. The name only tells how the
  game's own loader orders what it finds: by the priorities of the profile, by name, or not at all.
- **`exe`** starts the launcher the profile names, or else the first executable of the chosen variant that
  exists.
- **`rule-scan`** finds saves by the folders and file names in `saves.toml`.
- **`verification-rules`** checks the files that `bootstrap.toml` lists.

An unknown name makes the loader refuse the package, and the message lists the known ones.

### Level 3: a module of your own

When data cannot say it, a module can. There are two kinds of question:

- **Codecs** read the game's own file formats: the picture of the map, positions, the names of items, an
  encrypted save. See [`codecs.toml`](#codecstoml) and [Codec operations](#codec-operations).
- **Plugins** answer the host's questions while it works: may this mod be imported, where does this file
  go, which version of the game is this. See [`plugins.toml`](#pluginstoml) and
  [part 6](#6-reference-plugin-operations).

A plugin can also carry out one of the seven steps above, under a strategy name of your own. Three files
work together, here for the launch:

```toml
# plugins.toml
[[plugin]]
id = "skylark.tools"
module = "modules/skylark.wasm"
contract = "1.0"
operations = ["resolve_launch"]
```

```toml
# strategies.toml
[[strategy]]
id = "skylark-launch"
concern = "launch"
plugin = "skylark.tools"
```

```toml
# launch.toml
[launch]
strategy = "skylark-launch"
direct_programs = ["Skylark.exe"]
```

Each step asks one operation: [`resolve_placement`](#resolve_placement),
[`resolve_deployment`](#resolve_deployment), [`resolve_conflicts`](#resolve_conflicts),
[`resolve_load_order`](#resolve_load_order), [`resolve_launch`](#resolve_launch),
[`resolve_saves`](#resolve_saves) or [`resolve_bootstrap`](#resolve_bootstrap).

A module can read the files in the folder the host opens for it, and nothing else. It cannot write a file,
start a program or use the network. It answers; the host acts.

## 4. Reference: capability files

### Rules for all of them

- The files are TOML, except `compatibility-rules.json`. A file that is not valid TOML or JSON, a missing
  required field, or a field of the wrong type makes the loader refuse the whole package.
- **An unknown field makes the loader refuse the package**, with the name of the field it is nearest to. The
  exceptions are listed with the file: tables whose keys you choose yourself, such as `[destinations]`. In a
  package for a [later contract](#packagetoml) the field is left out instead.
- `save-layout.toml`, `save-editor.toml`, `progress.toml`, `story.toml`, `skills.toml`, `prices.toml`, `achievements.toml`, `world-map.toml`, `memory.toml` and `byte-tools.toml` are not read when the package is loaded. A
  mistake in them shows when a save or the map is opened.

Words in the *Type* column:

| Type | Meaning |
|---|---|
| path | A relative path with `/` between folders. No `/` at the start, no `:`, no `..`. |
| name | The name of one file or folder: no `/`, `\` or `:`. |
| list | A list of strings, `["a", "b"]`. |
| extensions | A list of file name endings. Upper case and a leading dot do not matter: `["dds", ".PNG"]`. |

A field is optional unless the *Default* column says **required**. Where the default is a dash, leaving
the field out means that nothing is said about it.

### `game.toml`

Capability `game`. The name of the game, and how other sites and tools call it.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[game] name` | string | the adapter id | The name shown to the user. Not empty. |
| `[game] acronyms` | list | empty | Short names in the names of mods, spelled as they should be shown, such as `SKY`. One of two words, such as `SKY II`, also says how `skyii` is written. |
| `[game] run_in_window` | text | none | How the player keeps this game on the screen while another window is in front: the names of its settings, in whole sentences. Shown while the game is minimized. |
| `[integrations] nexus` | string | – | The game's name in Nexus Mods addresses. At most 64 letters, digits, `-`, `_`. |
| `[integrations] vortex` | string | – | The game's name in the Vortex mod manager. Same form. |
| `[integrations] vortex_aliases` | list | empty | Other Vortex names for it. |
| `[online] services` | true/false | – | The game talks to online services. |
| `[online] offline_launch_args` | list | empty | Arguments that start the game without them. |
| `[ui] placement_rules` | list | empty | Sentences shown to the user about where files go. |
| `[ui] tool_package_export` | true/false | – | Offer to make a package for the tool that edits the game's archives. Needs a [`tool-package.toml`](#tool-packagetoml), your own or that of a package you depend on. |
| `[ui] tool_package_target`, `tool_package_game_name` | string | – | What the tool calls the game, and the game's name in the notes. One line. |
| `[ui] tool_package_extensions` | extensions | empty | Which files of a mod it takes along. |
| `[ui] tool_package_archive` | path | – | The archive of the game it suggests as its target. |
| `[ui] tool_package_archive_extensions` | extensions | empty | The archives it may have as its target. |

```toml
# game.toml
[game]
name = "Skylark"

[integrations]
nexus = "skylark"

[ui]
placement_rules = ["Textures and models go in Content."]
```

Refused: a file that sets nothing (`vortex_aliases` alone counts as nothing), and a `strategies` table.

### `discovery.toml`

Capability `discovery`. How the game's folder is recognised.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[discovery] executables` | list of names | **required** | The game's programs. The folder that holds one of them is the game root. May be empty if `loaders` is not. |
| `[discovery] nested_roots` | list of names | empty | Folders below the examined one in which the program may lie. |
| `[discovery] directories` | list of names | empty | Folders that all have to exist beside the program as well. |
| `[discovery] loaders` | list of names | empty | The files of a mod loader or proxy, for example `dinput8.dll`. A run never copies them out of a mod. |

```toml
# discovery.toml
[discovery]
executables = ["Skylark.exe", "SkylarkDemo.exe"]
nested_roots = ["Game"]
directories = ["Content"]
loaders = ["dinput8.dll"]
```

Refused: no `[discovery]`, no `executables`, or both `executables` and `loaders` empty.

### `variants.toml`

Capability `variants`. Editions of the game that differ in what they start or accept.

| Field of `[[variant]]` | Type | Default | Meaning |
|---|---|---|---|
| `id` | variant id | **required** | |
| `display_name` | string | **required** | |
| `executables` | list of paths | **required** | At least one. |
| `optional_executables` | list of paths | empty | Programs the variant may also have. |
| `episodes` | list | empty | Names of episodes the variant always has. |
| `[[variant.episode]] label`, `folder` | string, path | – | An episode that is there when the folder is. |
| `requires_file` | path | – | The variant is present only when this file exists. |
| `marker_file` | path | – | The file in which the next two look. |
| `marker_contains`, `marker_lacks` | string | – | The variant is present only when the marker file holds, or does not hold, this text. Upper and lower case are the same. |

```toml
# variants.toml
[[variant]]
id = "skylark-full"
display_name = "Skylark"
executables = ["Skylark.exe"]

[[variant.episode]]
label = "Night Flight"
folder = "Content/NightFlight"

[[variant]]
id = "skylark-demo"
display_name = "Skylark (demo)"
executables = ["SkylarkDemo.exe"]
```

Refused: no `[[variant]]`, an id used twice, `marker_contains` or `marker_lacks` without `marker_file`.

If you declare variants and none is present in a folder, the folder is not taken for the game.

### `launch.toml`

Capability `launch`. How the game is started. **Without it the game cannot be started from the manager.**

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[launch] strategy` | strategy | `exe` | See [Level 2](#level-2-choosing-a-strategy). |
| `[launch] direct_programs` | list of names | empty | Programs that are the game itself. |
| `[launch] preferred_programs` | list of names | empty | Which of the game's programs a launch starts, most preferred first, when the install has more than one. |
| `[launch] platform_launcher_games` | list of names | empty | Programs that hand over to a store launcher, which then starts the game. |
| `[[launch.platform_launcher]] program` | name | **required** in its table | The program of that store launcher. |
| `[[launch.platform_launcher]] folder` | string | **required** in its table | A piece of the path it is installed in, with `\` and without `/`. It tells the launcher from another program with the same name. |

```toml
# launch.toml
[launch]
strategy = "exe"
direct_programs = ["Skylark.exe", "SkylarkDemo.exe"]
```

Refused: none of the three lists. This holds with a strategy of your own too. A name twice in a list is
refused as well.

The difference matters because the manager puts the game folder back when the game ends. A program that
ends soon after its start may have handed over to another one, so the manager waits for the game to appear.
It takes this for much less likely with `direct_programs`.

Without `preferred_programs` a launch starts the first program of the variant's `executables` that is in the
folder. With it, the first name of `preferred_programs` that the variant lists and the folder has goes first;
when none is there, the variant's own order decides. It changes nothing else: finding the game, telling
variants apart and noticing a game update still read `executables` in their order. A profile's own launcher
(`profile-launcher`) still wins over both. Each name must also be one of `direct_programs` or
`platform_launcher_games`; a name twice is refused.

GTA San Andreas uses it to start as `gta-sa.exe`. Windows' compatibility database knows the same file
as `gta_sa.exe` and loads fixes into it that loop with anything that hooks Direct3D 9, such as the Steam
overlay or ENB, until the game crashes at its start.

```toml
# launch.toml
[launch]
strategy = "exe"
direct_programs = ["gta_sa.exe", "gta-sa.exe"]
preferred_programs = ["gta-sa.exe", "gta_sa.exe"]
```

### `special-k.toml`

Capability `special-k`. How *Special K*, a tool that changes how games draw, is put beside this game as a
DLL the game loads by itself. Without it `sk local install` is refused for the game; everything else works.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[local] payload` | name | **required** | The file in the Special K folder that fits the game: `SpecialK32.dll` or `SpecialK64.dll`. |
| `[local] proxy` | name | **required** | The name of a system DLL the game loads, such as `d3d9.dll`. The file is copied under this name. |
| `[local] config` | name | **required** | The settings file Special K reads for that name, such as `d3d9.ini`. |
| `[local] settings` | string | **required** | What the manager writes into it. |

```toml
# special-k.toml
[local]
payload = "SpecialK64.dll"
proxy = "dxgi.dll"
config = "dxgi.ini"
settings = '''
[API.Hook]
d3d11=true
'''
```

A package that has no such file takes the one of the first package it depends on that has one.

### `graphics-overlays.toml`

Capability `graphics-overlays`. Tools that change the picture of any game from files beside its executable.
A mod for one of them is placed there, whatever the game is. The bundled package `graphics-overlays` has two.

| Field of `[[overlay]]` | Type | Default | Meaning |
|---|---|---|---|
| `name` | string | **required** | What the tool is called. |
| `settings_files` | list of names | empty | Its settings files. |
| `file_prefix`, `file_extensions` | name, extensions | – | Its other files beside the executable: what their names start with, and their extensions. Both or neither. |
| `folder` | name | – | A folder it reads whole, by this name. |
| `shader_folder` | name | – | The folder it keeps shaders in. |
| `shader_parts` | list of names | empty | Folders of `shader_folder` that a mod often has at its own top. |
| `shader_extensions` | extensions | empty | What a shader is. Required with `shader_folder`. |

```toml
# graphics-overlays.toml
[[overlay]]
name = "Skypaint"
settings_files = ["skypaint.ini"]
shader_folder = "skypaint-shaders"
shader_extensions = ["fx"]
```

### `memory.toml`

Capability `memory`. What the running game keeps where, for each version of its program: the values that the
`memory` command and the Memory page of the window show, hold and change, and what says that its memory is to
be left alone. The package `gta-sa` is an example; [bytes-and-memory.md](bytes-and-memory.md) tells what a user
does with it. A game package also has what the packages it depends on declare here.

```toml
# memory.toml
[guard]
programs = ["SkylarkShield.exe"]
modules = ["shield_client.dll"]

[[version]]
name = "1.0"
base = 0x400000
known_by = { at = [0x82457C], is = 0x94BF }

[[version.value]]
id = "coins"
name = "Coins"
group = "Player"
at = [0xB6F5F0, 0x540]
type = "i32"
min = 0
max = 999999

[[version.script]]
id = "no-reload"
name = "No reload"
text = """
[ENABLE]
main+3428E6:
  db 90 90 90
[DISABLE]
main+3428E6:
  db FF 4E 08
"""
```

`[guard]`: while one of `programs` runs, or the game has one of `modules` loaded, the manager does not open the
memory of the game, not even to look. Name what a game's anti-cheat is made of. Nothing in a package can lift this.

| Field of `[[version]]` | Type | Default | Meaning |
|---|---|---|---|
| `name` | string | **required** | What the version is called. |
| `base` | whole number | **required** | The address that the program was built for. The first number of an `at` counts from there, so that it is the one that is written about the game; where Windows puts the program does not matter. |
| `known_by` | `{ at, is }` | **required** | A place, and the 32-bit number that stands there in this version and in no other. |

| Field of `[[version.value]]` | Type | Default | Meaning |
|---|---|---|---|
| `id`, `name` | string | **required** | The name on the command line, and the one that is shown. |
| `group`, `note` | string | – | The heading it stands under, and what is worth knowing about it. |
| `at` | list of numbers, or string | **required** | `[0xB7CE50]` is a place of the program. `[0xB6F5F0, 0x540]` is 0x540 behind the address that stands at the first. A string is a place as memory tools write it: `"[[main+76F5F0]+14]+30"`. |
| `type` | string | **required** | `i8` to `i64`, `u8` to `u64`, `f32`, `f64`, with `be` behind it when the highest byte comes first; `text`, `latin1`, `utf16`, `hex`. |
| `length` | whole number | – | The bytes of a text or of `hex`. |
| `bits` | `[from, count]` | – | Only these bits of the number, counted from the lowest. |
| `min`, `max` | number | – | What may be written. |
| `hex` | boolean | `false` | Show the number in hex. |
| `choices` | list of `{ value, name }` | empty | Names for the values, to pick one from. |

A `[[version.script]]` has `id`, `name`, `group`, `note` and `text`, which is a script in the language of Cheat
Engine's auto assembler. It is checked when the package is.

A `[[version.crash]]` says what a crash at a certain place of the program means. `at` is a list of addresses, those of the
instructions that crash; `means` and `advice` are sentences for the person who plays, the first about what is wrong and
the second about what to do; `source` says who found it out, `function` is the name of the function, and
`is_assumed = true` tells that the cause is only a likely one. It counts for this version alone, which is looked up by
`known_by` in the file of the program, so that has to be an address without pointers.

A `[[version.list]]` describes something that the game has many of, such as its people or its vehicles. `memory rows`
and the Memory page show it as a table of those that are there now, with a row for each:

```toml
[[version.list]]
id = "people"
name = "People"
at = [0xB74490, 0x0, 0x0]
count = [0xB74490, 0x8]
length = 0x7C4
used = { at = [0xB74490, 0x4, 0x0], mask = 0x80, is = 0 }

[[version.list.column]]
id = "health"
name = "Health"
at = [0x540]
type = "f32"
```

| Field of `[[version.list]]` | Type | Default | Meaning |
|---|---|---|---|
| `id`, `name`, `note` | string | the first two **required** | As above. |
| `at` | as above | **required** | Where the first thing begins. |
| `count` | whole number, or as `at` | **required** | How many places the list has, or where that number stands, in four bytes. |
| `length` | whole number | **required** | How many bytes a thing has. |
| `near` | `{ to, by }` | – | How far a thing is from the person who plays. `to` are the ids of the values with the place of the person, one for each direction and the height last, and `by` the ids of the columns with that of the thing. The nearest is then listed first, and one can go there. |
| `used` | `{ at, mask, is }` | every place | One byte for each place of the list. Something is there while the byte, with only the bits of `mask`, is `is`. |

A `[[version.list.column]]` has the fields of a `[[version.value]]`. Its `at` counts from the thing: `[0x540]` is 0x540
behind its beginning, and `[0x14, 0x30]` is 0x30 behind the address that stands at 0x14. `names` is the id of `[[names]]`
in the `save-editor.toml` of the package, in place of `choices`. With `only_shown = true` the value is not changed by
anybody: say so of a number that the game reads once, when it makes the thing.

Say in a comment where the addresses are from. Do not copy a table of somebody who did not allow it.

### Templates for the files of a game

Not a capability: templates in the folder `templates` of a package, `.hexpat` in the pattern language of ImHex or `.bt`
in the language of 010 Editor, are offered by `hex template` and on the Bytes page. One that names the bytes a file
begins with, `#pragma magic [ 56 45 52 32 ] @ 0x00`, is offered for such files by itself. `packages/gta-sa/templates`
has the most. `hex notes <file> --export hexpat` writes a first one from what you noted about a file.

### `byte-tools.toml`

Capability `byte-tools`. Hex editors and memory tools of other makers, how each is found, and what it is told on
its command line. The bundled package `byte-tools` has ImHex, 010 Editor, HxD and Cheat Engine.

| Field of `[[tool]]` | Type | Default | Meaning |
|---|---|---|---|
| `id`, `name` | string | **required** | The name on the command line, and the one that is shown. |
| `website` | string | – | Where it is from. |
| `programs` | list of paths | **required** | Where its program usually is, the best first. `%NAME%` is a variable of Windows. |
| `file` | list of arguments | empty | Opens a file: `{file}`. |
| `place` | list of arguments | empty | Added to go to a place: `{place}`. Without it the tool cannot be told one, and the user is told to go there. |
| `selection` | list of arguments | empty | Added instead of `place` for a stretch: `{place}`, `{length}`, and `{last}`, its last byte. |
| `template` | list of arguments | empty | Added to run a template over the file: `{template}`. |
| `template_format` | `hexpat` or `bt` | – | The language of its templates. |
| `template_folders`, `include_folders` | list of folders | empty | Where its templates lie, and the files that they share. The manager runs them itself with `hex template`. |
| `table` | list of arguments | empty | Opens a memory table: `{table}`. |

```toml
# byte-tools.toml
[[tool]]
id = "bytewright"
name = "Bytewright"
programs = ['%ProgramFiles%\Bytewright\bytewright.exe']
file = ["{file}"]
place = ["--at", "{place}"]
```

### `tool-package.toml`

Capability `tool-package`. The packages that a modding tool applies by itself, such as those of an editor of
the game's archives. The manager lists what one would write (`tool-package inspect`) and makes one from a mod
(`tool-package export`). It never applies one: the user does, in the tool. The package needs a module with
the operation [`tool_package`](#tool_package), which knows the format.

| Field of `[package]` | Type | Default | Meaning |
|---|---|---|---|
| `tool` | string | **required** | What the tool is called. |
| `extension` | extension | **required** | The extension of its packages. |
| `manifest` | name | **required** | The file of a package that says what it writes. |
| `content_folder` | name | **required** | The folder of a new package that holds the files it adds. |
| `other_files` | list of names | empty | The files a new package has beside those two. The module may write no others. |

```toml
# tool-package.toml
[package]
tool = "Skylark Archive Editor"
extension = "sae"
manifest = "manifest.json"
content_folder = "files"
```

What the tool calls your game, and which files it takes, is in `[ui]` of [`game.toml`](#gametoml).

### `placement.toml`

Capability `placement`. Where the parts of a mod go. The fields stand at the top of the file, except those
in a table. Read
[How the program recognises the content of a mod](#how-the-program-recognises-the-content-of-a-mod) first.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[destinations]` | table: destination id = path | **required**, may be empty | `""` is the game root. `{package}` stands for the id of the mod. |
| `strategy` | strategy | `destination-map` | |
| `game_directories` | list | empty | Folders of the game. The folder of a mod that holds one is taken as the game root. |
| `keep_unknown_folders` | true/false | false | An unknown top folder of recognised content keeps its name under the game root. |
| `[overlay] preserve_source_trees` | true/false | true | Content below a folder of `[overlay]` keeps its folders. |
| `[overlay] folders` | list | empty | Folder names from which the path is kept: `anything/Content/a.dds` goes to `Content/a.dds`, whatever the destination says. |
| `[overlay] root_aliases` | list of names | empty | Names mods use for the game folder itself, such as `Skylark`. The name is taken off the path. |
| `[routes]` | table: kind of content = destination id | empty | Where content of each [kind](#kinds-of-content) goes. |
| `[aliases]` | table: name = destination id | empty | Other spellings of a destination id, for the settings files of mods and for ids your package had before. |
| `apply_order` | list of destination ids | empty | The order in which destinations are applied, first one lowest. |
| `loader_destination` | destination id | – | The destination that is the folder of the game's mod loader. |
| `runtime_providers` | list of ids | empty | Mod loaders and the like that the package says the game has. |
| `[runtime_requirements]` | table: destination id = id | empty | A destination that is used only if `runtime_providers` has this id. Otherwise the content goes to `direct-managed`. |
| `root_phrases` | list | empty | How readme files call the game folder, for example `"main folder"`. |
| `readme_asset_folders` | list | empty | Folders a line of a readme may name. |
| `[readme_targets]` | table: key = path | empty | Folders a readme may send files to. |
| `readme_archive_targets` | list | empty | Those keys of `[readme_targets]` that are archives. |
| `[readme_roles]` | table: role = key | empty | Which key of `[readme_targets]` has the role `loader`, `script`, `scripts` or `plugins`. |

```toml
# placement.toml
strategy = "destination-map"
game_directories = ["Content"]
root_phrases = ["game folder", "skylark folder"]

[destinations]
direct-managed = ""
skylark-script = "Scripts"

[overlay]
folders = ["Content"]
root_aliases = ["Skylark"]

[readme_targets]
content = "Content"
scripts = "Scripts"

[readme_roles]
scripts = "scripts"
```

Refused: no `[destinations]` table, a path that leaves the game root, an entry twice in `apply_order`, and
a name in `readme_archive_targets` or `[readme_roles]` that `[readme_targets]` does not have.

#### Kinds of content

A rule that several games share cannot say where a file goes, because each game keeps such files somewhere
else. It says what the file is, and each game routes that kind to a destination of its own. The bundled
package `component-recognition` knows these kinds:

| Kind | What it is |
|---|---|
| `mod-content` | Files and folders the game reads in place of its own, and the folder of a mod loader. |
| `script`, `script-text`, `script-save` | Scripts for a script library, their texts and what they save. |
| `script-plugin`, `script-module` | Plugins and modules of such a library. |
| `hook-script` | Scripts of a script hook. |
| `plugin` | Library files that the game or a loader loads by itself. |

```toml
# placement.toml
[destinations]
plugins = "bin/plugins"
content = "Mods/{package}"

[routes]
mod-content = "content"
plugin = "plugins"
```

A destination called like a kind takes it without a route. A package may add kinds of its own: any id a
`strategy` in [`components.toml`](#componentstoml) names.

### `components.toml`

Capability `components`. Kinds of files your game's mods have.

| Field of `[[component]]` | Type | Default | Meaning |
|---|---|---|---|
| `id` | id | **required** | |
| `contains` | list | empty | Matches where a folder or file name in the path begins with the text. |
| `prefixes` | list | empty | Matches the beginning of the path. |
| `suffixes` | list | empty | Matches the end of the path: `[".lua"]`. |
| `role` | id | – | What the kind is for. One component has one role. |
| `label` | string | the strategy | The name shown for the `strategy`. |
| `note` | string | – | A remark shown with the content. |
| `strategy` | id | – | The [kind of content](#kinds-of-content), or the destination it goes to. |
| `route` | true/false | true | `false`: name the content, but let the other rules decide where it goes. Only with `strategy`. |
| `source_root` | `parent`, `top` | `parent` | What is copied: the folder a matching file is in, or the whole top folder of the mod, with the folders in it. |
| `root_only` | true/false | false | A text of `contains` has to be the whole name of the top folder. |

Matching ignores upper and lower case.

```toml
# components.toml
[[component]]
id = "skylark-script"
label = "Skylark script"
suffixes = [".lua"]
role = "skylark-script"
note = "Scripts are read when the game starts."
```

The rules work the same in the package of a game and in a shared one. Those of a game are for its own mods
and are tried first; those of a shared package are for the mods of every game. The one difference is a
component without `strategy`. In the package of a game it goes to the destination with its own id: this
example needs `skylark-script` in `[destinations]`, and without it scripts land in the game root with no
warning. In a shared package it only names the content.

With `parent`, a folder is copied without its own name, so scripts from two folders of a mod end up side by
side. Use `source_root = "top"` for files that have to stay in their folders.

Refused: no `[[component]]`, one without a pattern and without a role, a pattern or role that two
components share, and `route` without `strategy`.

### `compatibility.toml`

Capability `compatibility`. What the game's files are, and what cannot be installed by copying.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[[manual_payload]] extensions`, `tool`, `reason` | extensions, string, string | **all required** in the table | Files in a mod that need another tool. The user is told which one, and why. |
| `[[container]] extensions`, `tool`, `reason` | extensions, string, string | **all required** in the table | Files that are a whole package of another tool. The import of one is refused with the tool's name, for every game. |
| `[tool_steps] installer_extensions`, `tool_step_extensions` | extensions | empty | Files that are installers, or input for a tool. |
| `[addon_packs] official_folder` | path | **required** in the table | The folder of add-on packs, which also have to be entered in a list of the game. |
| `[addon_packs] archive`, `list_file` | name | **required** in the table | The archive every pack folder holds, and the file with that list. |
| `[addon_packs] message` | string | **required** in the table | What the user has to do with a pack, on one line. `{pack}`, `{official_folder}`, `{archive}` and `{list_file}` are filled in; another brace is refused. |
| `[addon_packs] placeholder_folders` | list of names | empty | Folder names that never name a pack. |
| `[content] …` | | | The fields below. |

At least one table has to be there. The fields of `[content]`:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `loose_extensions` | extensions | empty | Files that are mod content wherever they lie. A file below the top brings its whole folder along. |
| `loose_game_folders` | list | empty | Folders whose content is mod content. |
| `loose_overlay_folder` | string | – | A folder the game reads before its own files. Content in it is recognised. |
| `game_directories_below_root_only` | true/false | false | Takes the `game_directories` of `placement.toml` only when they lie below another folder of the mod. |
| `mod_root_folders` | list of names | empty | Folders in a mod, such as `Mods`, in which every subfolder is one mod. |
| `script_folders` | list of names | empty | Folders in a mod, such as `scripts`, that are content as a whole. A component with the role `hook-script` says where it goes. |
| `variant_folders` | list | empty | Folder names that stand for editions of the game; the user picks one. |
| `install_mode_words` | list | empty | Words that make a folder of a mod one of several ways to play or install, such as the name of an online client. One or two words of letters and digits. |
| `loader_overlay_folders` | list | empty | Top folders that belong to the overlay of the mod loader. |
| `is_64_bit` | true/false | false | Of two builds of a mod, for 32 and 64 bits, take the one that fits. |
| `replace_only_hint` | string | – | What the user reads when a mod only replaces things and has no add-on version. One line. |
| `mergeable_files` | list of names | empty | Data files that the mod loader merges record by record. |
| `mergeable_suffixes` | list | empty | The same, by file name ending. |
| `override_only_loader_data` | list of names | empty | Files the mod loader reads by name and does not merge. |
| `archive_extensions` | extensions | empty | Archives of the game that are edited inside. |
| `wholesale_archive_suffixes` | list | empty | Archives that a mod replaces as a whole. |
| `image_replacement_folder`, `image_replacement_suffixes` | string, list | – | The folder and the endings of files that replace models in an archive. |
| `script_replacement_suffixes` | list | empty | Files that replace the game's main script. |
| `streamed_asset_extensions` | extensions | empty | Models and textures the game loads while it runs. |
| `plugin_config_names` | list | empty | Pieces of the names of `.ini` files that belong to a plugin and stay beside it. |
| `linkable_extensions`, `copy_only_extensions` | extensions | empty | Files that may be linked instead of copied, and files that must always be copied. |
| `executable_extensions` | extensions | empty | Files the game or a loader runs as code, besides those that components name. They are copied too. |
| `text_data_extensions` | extensions | empty | Data files with one record to a line, which can be compared line by line. |
| `data_extensions` | extensions | empty | Other data files a readme can name as something to get first. |
| `loader_state_folders` | list | empty | Folders of the mod loader itself, which are not mods. |
| `user_data_names`, `user_data_prefixes`, `user_data_suffixes` | list | empty | Files that belong to the user and are no mod content. A suffix starts with a dot. |
| `[content.baseline]` | table: folder = extensions | empty | Which files to remember of the unmodded game. |
| `[[content.asset_family]] family`, `extensions` | string, extensions | **required** in the table | Endings of one kind, such as `texture`. |
| `[[content.risk]] id`, `message` | string | **required** in the table | A warning for mods that hold a certain file. |
| `[[content.risk]] names`, `suffixes`, `contains` | list | at least one | Which file. |
| `[[content.risk]] refuse_import` | true/false | false | A mod with such a file at its top is not imported at all; the message says why. |

Eight of these lists count for the mods of every game as soon as your package is loaded: `archive_extensions`,
`streamed_asset_extensions`, `linkable_extensions`, `copy_only_extensions`, `executable_extensions`,
`text_data_extensions`, `data_extensions` and `loader_state_folders`. Put nothing in them that means something
else in another game.

```toml
# compatibility.toml
[[manual_payload]]
extensions = ["skypatch"]
tool = "SkyPatcher"
reason = "a .skypatch file changes the game's program"

[content]
loose_extensions = ["dds"]
loose_game_folders = ["content"]
archive_extensions = ["skypak"]
user_data_names = ["settings.ini"]

[[content.asset_family]]
family = "texture"
extensions = ["dds", "png"]

[[content.risk]]
id = "whole-archive"
suffixes = [".skypak"]
message = "replaces a whole archive of the game"
```

Refused: a file without any of these tables, an ending in two manual payloads, and a risk without a file to
look for.

### `readme.toml`

Capability `readme`. The words with which readme files of this game's mods speak about installing.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[loader]` | table | **required**, may be empty | The game's mod loader, as readme files call it. |
| `[loader] names` | list | empty | Its names. |
| `[loader] veto_phrases` | list | empty | Phrases that say not to use it. |
| `[loader] free_phrases` | list | empty | Phrases that say how to install without it. |
| `[instructions] optional_phrases` | list | empty | Phrases that make a line of a readme an offer and not a step, besides "optional" and "bonus". |
| `[[runtime_step]] label`, `names`, `files` | string, list, list | **all required** in the table | Something the readme wants installed first: how it is called, and the files it consists of. |
| `[[layout]] id`, `text` | id, string | **required** in the table | A sentence shown for mods built in a certain way. |
| `[[layout]] all_components`, `any_components`, `path_folders`, `any_segment_names`, `file_prefix`, `file_suffix` | lists, the last two strings | at least one | Which mods: by component id, by folder, by file name. |
| `[[layout]] numeric_rest_after_prefix` | true/false | false | Between `file_prefix` and `file_suffix`, which it needs, only digits may stand. |
| `[[source_hint]] target` | string | **required** in the table | A key of `[readme_targets]`. When a readme names this target and no file, the fields below find the files. |
| `[[source_hint]] extensions`, `names`, `mirror_folders`, `mention_phrases` | list | at least one | By ending, by name, by a folder of the same name, by a phrase in the readme. |

```toml
# readme.toml
[loader]

[[runtime_step]]
label = "Skylark Script Loader"
names = ["script loader"]
files = ["dinput8.dll"]

[[layout]]
id = "skylark-scripts"
any_components = ["skylark-script"]
text = "script mod: .lua files go in Scripts"

[[source_hint]]
target = "scripts"
extensions = ["lua"]
```

Refused: no `[loader]` table, a file that sets nothing, two layouts with one id, and two runtime steps or
source hints for the same name or target, also when one of them comes from a dependency.

### `context-rules.toml`

Capability `context-rules`. Hints for mods whose files mention a word.

| Field of `[[rule]]` | Type | Default | Meaning |
|---|---|---|---|
| `aliases` | list | **required**, not empty | Words to look for in the paths of the mod. |
| `hint` | string | **required**, not empty | What to tell the user. |

```toml
# context-rules.toml
[[rule]]
aliases = ["night flight"]
hint = "Night Flight content needs the Night Flight episode"
```

### `shapes.toml`

Capability **`package-shapes`**. Names for the ways a mod can be built. The bundled package of the same
name already has the usual ones; you rarely need this file.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `content_extensions` | extensions | empty | Endings that count as mod content. |
| `[[shape]] id` | id | **required** | |
| `[[shape]] rule` | see below | **required** | |
| `[[shape]] label` | string | the id | |
| `[[shape]] review_required` | true/false | false | The user should look at the plan. |
| `[[shape]] strips_wrapper_source` | true/false | false | The top folder is packaging and is left out. |
| `[[shape]] role`, `extensions`, `installer_extensions`, `folders` | id, extensions, extensions, list | – | What the rule needs. |

| Rule | Matches a mod | Needs |
|---|---|---|
| `installer-without-content` | with an installer and no content | `installer_extensions` |
| `top-folder-role` | whose top folder has the role of a component | `role` |
| `root-role` | with files of that role at the top | `role` |
| `any-extension` | with a file of these endings | `extensions` |
| `top-folder-any` | with one of these top folders | `folders` |
| `single-top-folder` | that is one folder | – |
| `fallback` | that nothing else matched | – |

```toml
# shapes.toml
[[shape]]
id = "skylark-archive"
label = "Skylark archive"
rule = "any-extension"
extensions = ["skypak"]
```

`fallback` may be there once in a file, as the last one, and only one loaded package may have it. The
bundled `package-shapes` does.

The first shape that matches counts. For a mod of your game that is the order:

1. the shapes of your own package, in the order of the file;
2. the shapes of shared packages, a package before those it depends on, and `single-top-folder` after all
   the others;
3. the fallback.

The shapes of one game are never tried for the mods of another. When a mod could fit the shapes of two
shared packages that do not depend on each other, do not count on either of them being first.

### `categories.toml`

Capability **`content-categories`**. How the installed content is sorted and shown. The bundled package of
the same name has the usual categories.

| Field of `[[category]]` | Type | Default | Meaning |
|---|---|---|---|
| `id`, `label` | id, string | **required** | |
| `short_label` | string | the label | |
| `description` | string | – | |
| `match_kinds`, `match_roles`, `match_any_segment_roles`, `match_extensions`, `match_folders` | list | at least one, or `fallback` | Which files belong here: by destination id, by component role, by the role of any folder in the path, by ending, by the name of any folder in the path. |
| `fallback` | true/false | false | Takes what is left. Once, as the last one. |
| `viewer` | string | `grouped` | How it is shown: the id of a `[[viewer]]`, or the host's own `grouped`. |
| `capabilities` | list | empty | `folder-priorities`, `script-inventory`; see [`infrastructure.toml`](#infrastructuretoml). |

| Field of `[[viewer]]` | Type | Default | Meaning |
|---|---|---|---|
| `id` | id | **required** | Not `grouped`. |
| `group_by` | `none`, `winner`, `folder`, `runtime-folder` | `none` | |
| `priority_source` | `folder-priorities` | – | Only with `runtime-folder`. |
| `badges` | list of `conflicts`, `priority` | empty | Need a `group_by`; `priority` also needs `priority_source`. |
| `[[viewer.section]] title` | string | **required** | At most 16 sections; each text is one line of at most 400 characters. |
| `[[viewer.section]] note`, `empty_text`, `show_empty` | string, string, true/false | – | |
| `[[viewer.section]] match_roles`, `match_extensions`, `loader_files` | list, extensions, true/false | – | What it lists. A section without any of these lists the rest and has to be the last. |
| `[[viewer.section]] companion_extensions` | extensions, or `["*"]` | – | Files with the same name that are listed with it. Needs the column `companions`, and the column needs this. |
| `[[viewer.section]] columns` | list of `category`, `target`, `winner`, `companions`, `overwrites` | – | None twice. An entry can also be `{ show = "target", label = "File", hint = "…" }`. |

```toml
# categories.toml
[[category]]
id = "skylark-scripts"
label = "Skylark scripts"
short_label = "Scripts"
match_folders = ["scripts"]
viewer = "skylark-script-list"

[[viewer]]
id = "skylark-script-list"

[[viewer.section]]
title = "Scripts"
columns = ["target", "winner"]
```

Refused: a category without a rule, a fallback that is not the last one, a viewer that nobody declares, and
an unknown field in a viewer, section or column.

### `deployment.toml`

Capability `deployment`. How files are put into the game: `copy`, `link`, `overlay` or a strategy of your
own.

```toml
# deployment.toml
[deployment]
strategy = "copy"
```

`strategy` is **required**. Refused: a name that is neither the host's nor declared for `deployment` in a
`strategies.toml`. The same holds for the next two files.

### `conflicts.toml`

Capability `conflicts`. Which mod wins when two have the same file: `path`, `resource-identity` or your own.

```toml
# conflicts.toml
[conflicts]
strategy = "path"
```

### `load-order.toml`

Capability `load-order`. The order of the mods: `profile`, `alphabetical`, `none` or your own. The table
is written with an underscore, `[load_order]`, although the file has a hyphen.

```toml
# load-order.toml
[load_order]
strategy = "profile"
```

### `strategies.toml`

Capability `strategies`. Strategies of your own, each carried out by a plugin.

| Field of `[[strategy]]` | Type | Default | Meaning |
|---|---|---|---|
| `id` | id | **required** | The name the other file uses. Take one the host does not have. |
| `concern` | string | **required** | `deployment`, `launch`, `conflicts`, `load-order`, `placement`, `saves` or `bootstrap`. |
| `plugin` | plugin id | **required** | A plugin of this package or of one it depends on. |

```toml
# strategies.toml
[[strategy]]
id = "skylark-order"
concern = "load-order"
plugin = "skylark.tools"
```

The plugin has to list the operation of the concern in its `operations`: `resolve_` and the name of the
concern, with `_` for `-`. Refused: an unknown plugin, a plugin without that operation, and one id twice
for the same concern. An example of all the files together is in
[Level 3](#level-3-a-module-of-your-own).

### `dependencies.toml`

Capability `dependencies`. Things the game's mods need and the manager only looks for, for example a
script loader.

| Field of `[[dependency]]` | Type | Default | Meaning |
|---|---|---|---|
| `id` | string | **required** | Letters, digits, `_`, `-`, at most 64. |
| `name` | string | **required** | |
| `files`, `folders` | list of paths | at least one of the two | What shows that it is installed. |
| `optional` | true/false | false | |
| `required_by` | list | empty | Mods that need it. |
| `notes` | string | empty | |

```toml
# dependencies.toml
[[dependency]]
id = "skylark-script-loader"
name = "Skylark Script Loader"
files = ["dinput8.dll"]
optional = true
notes = "Needed for mods with .lua files."
```

### `infrastructure.toml`

Capability `infrastructure`. The mod loader and other libraries mods rest on. At least one of the four
parts has to be there.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[[check]] label`, `path` | string, path | **required** in the table | Something that should be there. |
| `[[check]] missing_severity` | `error`, `warning`, `info` | – | How `doctor` reports it when it is not. |
| `[loader] label`, `requirement` | string | **required** in the table | The loader that loads plugins, and what needs it. |
| `[loader] default` | path | **required** in the table | The file reported as missing. |
| `[loader] markers` | list | **required**, not empty | Any one of these files shows that it is there. |
| `[loader] search_folders` | list | **required**, not empty | Where to look for them. |
| `[loader] provider_files`, `missing_title` | list, string | – | |
| `[[runtime]] name` | string | **required** in the table | A library that loads one kind of mod. |
| `[[runtime]] library` | string | **required** in the table | The library's file. |
| `[[runtime]] folder` | string | **required** in the table | The folder it loads from. |
| `[[runtime]] kind` | id | **required** in the table | One runtime for each kind. |
| `[[runtime]] capabilities` | list | see below | `folder-priorities`: folders have priorities. `script-inventory`: the host can list its scripts; needs `plugins_folder` and `modules_folder`. |
| `[[runtime]] load_roles` | list | empty | Component roles whose files it loads. |
| `[[runtime]] missing_severity` | as above | – | |
| `[[runtime]] log_file`, `config_file` | path below `folder` | – | |
| `[[runtime]] infrastructure_files` | list | empty | The runtime's own files, which are not reported as unknown. |
| `[[runtime]] supported_game_versions` | string | – | The builds of the game it loads in, as a person names them. Shown when the installed build is not one the runtime knows. |
| `[runtime.priorities] default`, `limit` | numbers | 50 and 100; **both** in the table | The priority of a folder without one, and the highest one. The higher priority wins, 0 switches a folder off. |
| `[runtime.profiles]` | table | – | How the runtime keeps profiles in its `config_file`; see below. |
| `script_hooks` | list | empty | At the top of the file. Files that load scripts. |

With `[runtime.profiles]` the manager writes the order of a run into a profile of its own and starts the game
with that one:

| Field of `[runtime.profiles]` | Type | Default | Meaning |
|---|---|---|---|
| `default` | string | **required** | The profile in use while the config file names no other. |
| `managed_prefix` | string | **required** | How the names of the manager's own profiles begin. |
| `section_prefix` | string | **required** | How the names of a profile's sections begin, with `{profile}` for its name. |
| `rule_sections` | list | **required**, not empty | The sections that hold its rules for mods. |
| `launch_argument` | string | – | The argument that comes before the profile's name when the game starts. |
| `exclusive_arguments` | list | empty | Arguments of the user after which no profile is added. Only with `launch_argument`. |

A runtime with the capability `script-inventory` can also have the following. All folders and files are below
`folder`.

| Field of `[[runtime]]` | Type | Default | Meaning |
|---|---|---|---|
| `plugins_folder`, `modules_folder` | path | **required** | Where its plugins and the modules of its scripts lie. |
| `text_folder`, `saves_folder` | path | – | Texts its scripts show, and what they save. |
| `destinations` | table: `plugins`, `modules`, `text`, `saves` = destination id | empty | Which destinations of [`placement.toml`](#placementtoml) these folders are. Where one is named, its folder counts and not the one above. |
| `plugin_extension` | extension | – | The ending of its plugins. |
| `blacklisted_plugins`, `bundled_plugins` | list | empty | Plugins it refuses to load, and those it comes with. |
| `opcode_database` | path | – | What the instructions of its scripts are called. |
| `[runtime.config_highlights]` | table: setting = explanation | empty | |
| `[runtime.script_version_labels]`, `script_version_default` | table: ending = label; string | empty, – | How a script is called by its ending. |
| `[[runtime.generation]] id`, `label` | id, string | **required** in the table | One generation of the runtime. The id is what the plugin answers; `present` and `absent` are taken. |
| `[[runtime.generation]] markers` | list of paths | empty | Files that prove this generation. |
| `[[runtime.generation]] bundled_plugin_prefix` | string | – | How the names of the plugins it comes with begin. Needs `plugin_extension`. |
| `[[runtime.generation]] plugins_destination` | destination id | – | Where it loads plugins from, if that is another folder. |
| `[[runtime.generation]] legacy` | true/false | false | Taken when nothing proves another generation. At most one. |

They are handed to the tool operation [`script_runtime`](#cleo_runtime).

```toml
# infrastructure.toml
script_hooks = ["SkylarkScriptHook.dll"]

[[check]]
label = "Script folder"
path = "Scripts"
missing_severity = "info"

[loader]
label = "Script loader"
default = "dinput8.dll"
markers = ["dinput8.dll", "version.dll"]
requirement = "needed by script mods"
search_folders = ["."]
```

Without the field `capabilities` a runtime has those of the content category whose id is its `kind`. Write
`capabilities = []` for none. Refused: two runtimes with one kind or one capability, also when one comes
from a dependency.

### `bootstrap.toml`

Capability `bootstrap`. What the game needs before it can load mods. `bootstrap verify` reports it.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `strategy` | strategy | `verification-rules` | At the top of the file. |
| `[[check]]` | tables | **at least one**, unless `strategy` is your own | |
| `[[check]] id`, `label`, `path` | id, string, path | **required** | |
| `[[check]] required` | true/false | true | |
| `[[check]] kind` | `file`, `directory`, `folder` | `file` | The last two mean the same. |
| `[[check]] any_of` | list of paths | empty | Any of these is as good as `path`. |
| `[[check]] required_when_path`, `required_when_contains` | path, string | – | Both or neither. The check is required only if that file holds that text. |
| `[[executable]] id`, `label`, `path` | id, string, path | **required** in the table | The game's program, whose version is reported. |
| `[[executable]] any_of`, `required` | list of paths, true/false | empty, true | |
| `[[executable]] require_laa` | true/false | false | The program has to be "large address aware", a mark in a 32-bit Windows program that lets it use more than 2 GB of memory. |
| `[[executable]] require_supported_version` | true/false | false | The version has to be marked as supported by [`detect_game_version`](#detect_game_version). |
| `[[large_address_aware]] id`, `label`, `path` | id, string, name | **required** in the table | Another program to check for that mark, if it is there. |
| `[[large_address_aware]] missing_detail` | string | `not large-address-aware` | |

```toml
# bootstrap.toml
[[check]]
id = "script-loader"
label = "Skylark Script Loader"
path = "dinput8.dll"
any_of = ["version.dll"]
required = false

[[executable]]
id = "game-program"
label = "Game program"
path = "Skylark.exe"
```

### `diagnostics.toml`

Capability `diagnostics`. What `doctor` and `last-run` look at. At least one entry of any kind.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[[check]]` | as in `bootstrap.toml` | – | A missing required one is an error, an optional one a warning. |
| `[[log]] id`, `label`, `path`, `contains` | id, string, path, string | **required** in the table | A log file, and a text in it that means trouble. |
| `[[log]] severity` | `error`, `warning`, `info` | `warning` | |
| `[[runtime_log]] path` | path | **required** in the table | A log whose end `last-run` shows. |
| `[[runtime_log]] lines` | 1 to 1000 | 30 | How many lines of it. |
| `[[provider_file]] names` | list of 1 to 16 names | **required** in the table | Files that do the same job. When none is installed, `doctor` can name an imported mod that has one. |
| `[[expected_line]] log`, `contains`, `why` | path, string, string | **required** in the table | A line the loader's log writes on every healthy run that reads like a warning. Where the log is read it is set apart from the warnings: `doctor` and the window's warning count leave it out, and the window lists it folded with `why`. |

```toml
# diagnostics.toml
[[log]]
id = "shader-cache"
label = "Skylark log"
path = "skylark.log"
contains = "shader cache is damaged"

[[runtime_log]]
path = "skylark.log"
lines = 40

[[expected_line]]
log = "loader/loader.log"
contains = "Failed to start plugin \"audio-legacy\""
why = "The loader's legacy audio plugin serves older games; on Skylark it always declines to start."
```

A package's expected lines add to those of the packages it depends on, so a
loader package can declare what its loader writes for every game, and each game
what it writes for that game alone.

### `hazards.toml`

Capability `hazards`. Warnings about what a profile would install.

| Field of `[[rule]]` | Type | Default | Meaning |
|---|---|---|---|
| `id` | id | **required** | |
| `kind` | see below | **required** | |
| `message` | string | **required** | `{count}`, `{providers}` (the mods) and `{sample}` (some of the files) are filled in. |
| `path`, `prefix`, `suffix`, `loaders`, `when_loaders_present`, `folders`, `marker_files`, `marker_dirs` | paths, texts and lists | – | What the kind needs. |

| Kind | Warns when | Needs |
|---|---|---|
| `providers-file` | mods install the file; one warning that names all of them | `path` |
| `replaced-file` | mods install the file | `path` |
| `replaced-suffix` | mods install files with this ending | `suffix` |
| `missing-loader` | mods install files with this beginning or ending, and none of the loaders is in the game or in the profile | one of `prefix` and `suffix`, and `loaders`. `folders`: where the loaders may lie; the game root if empty. `when_loaders_present`: warn only if these are all there. |
| `duplicate-loaders` | all these files are in the game root | two or more `loaders` |
| `layered-overlay` | mods install a file both in the folder and in the place it covers | `prefix` |
| `folder-requires-patch` | mods install into the folder, and the patch that makes the game read it is missing | `prefix`, and `marker_files` or `marker_dirs` |

```toml
# hazards.toml
[[rule]]
id = "scripts-without-loader"
kind = "missing-loader"
suffix = ".lua"
loaders = ["dinput8.dll", "version.dll"]
message = "{count} script file(s) need the Skylark Script Loader, which is not installed"
```

### `compatibility-rules.json`

Capability `compatibility-rules`. What is known about particular mods together.

| Field of an entry in `rules` | Type | Default | Meaning |
|---|---|---|---|
| `id` | string | **required** | Not empty, used once. |
| `kind` | string | **required** | See below. |
| `severity` | `info`, `warning`, `error` | **required** | |
| `message` | string | **required** | Not empty. |
| `adapter` | string | see below | **Write your adapter id here.** |
| `when` | list | empty | The rule applies when the profile has a different mod for each entry. |
| `unless` | list | empty | It does not apply when a further mod matches one of these. |
| `target`, `file` | list, string | – | For `ignore_file`: the mods, and the file of theirs that has to be left out. |
| `requires` | string | – | For `requires`: the mod, or the id in `dependencies.toml`, that has to be there. |
| `above`, `below` | string | – | For `priority_above`: the folder that needs the higher priority, and the other. |
| `evidence` | list | empty | Why this is known. |
| `fix` | object | – | `{ "kind": "ignore_file", "file": "…" }` or `{ "kind": "priority_above", "above": "…", "below": "…" }`. |

The kinds are `conflict`, `warning`, `ignore_file`, `requires` and `priority_above`. A mod is named by a
piece of its id, so `better_sky` also finds `better_sky_2`; `=better_sky` means exactly that id. A rule with
an empty `when` is never reported.

```json
{
  "rules": [
    {
      "id": "skylark-two-skies",
      "kind": "conflict",
      "adapter": "skylark",
      "when": ["better_sky", "night_sky"],
      "severity": "warning",
      "message": "Both mods replace the sky; keep one of them.",
      "evidence": ["both ship Content/Textures/sky.dds"]
    }
  ]
}
```

A rule without `adapter` is checked only for games whose `game.toml` says `modloader_runtime = true`. If yours
does not, a rule without `adapter` never does anything; if yours does, the rule also speaks up for other
people's games of that kind. The one exception is the ordering of folders by `priority_above`, which works
for every game when `adapter` is missing.

### `adopt.toml`

Capability `adopt`. How to take over a game folder into which mods were copied by hand.

| Field of `[adopt]` | Type | Default | Meaning |
|---|---|---|---|
| `style` | `loose`, `loader-tree`, `mods-tree` | `loose` | Mods lie loose in folders, each in a folder of a mod loader, or in a `Mods` tree. |
| `shape` | shape id | – | The shape written for an adopted mod. |
| `folders` | list | see below | For `loose`: folders with mod content. |
| `mods_folders` | list | empty | For `mods-tree`: names of the folder. |
| `[[adopt.bootstrap]] label`, `path` | string, path | – | Files that belong to the loader and are reported as such. |
| `bootstrap_folders`, `runtime_files` | list | empty | Folders and files that belong to the loader. |
| `ignored_folders` | list | empty | Folders that are not mods. |
| `runtime_patch_names`, `runtime_patch_prefixes` | list | empty | Folders that belong to a patch, not to a mod. |
| `direct_paths` | list | empty | Files of the game that people change directly. They are listed. |
| `counted_folder` | string | – | A folder whose files are counted. |
| `warnings` | list | empty | Sentences for the user. |

```toml
# adopt.toml
[adopt]
style = "loose"
folders = ["Content/Mods"]
direct_paths = ["Content/settings.xml"]
```

Refused: `loose` without `folders` and without `[[adopt.bootstrap]]`.

### `saves.toml`

Capability `saves`. Where the saves are, and which files are saves. Without it the manager does not touch
them.

| Field of `[saves]` | Type | Default | Meaning |
|---|---|---|---|
| `strategy` | strategy | `rule-scan` | |
| `documents_folders` | list of lists of names | empty | Folders below the user's `Documents`: `[["Skylark", "Saves"]]` is `Documents\Skylark\Saves`. |
| `[[saves.variant]] variant`, `folders` | variant id, as above | – | The same for one variant. |
| `local_app_data_folder` | list of names | – | One folder below `%LOCALAPPDATA%`: `["Skylark", "Saves"]`. |
| `steam_app_id` | string of digits | – | For saves in Steam's `userdata`. In quotes: `"480"`. |
| `game_tree_user_data_folders` | list of paths | empty | Folders of the user's data inside the game folder. |
| `recursive` | true/false | true | Look in subfolders too. |
| `suffixes` | list | empty | Saves by ending. Each starts with a dot. |
| `digit_prefixes` | list | empty | Saves by a beginning followed only by digits: `["SAVE"]` fits `SAVE01`. |
| `digit_prefix_suffixes` | list of pairs | empty | Beginning, digits, ending: `[["slot", ".skysave"]]` fits `slot1.skysave`. |
| `snapshot_extra_files` | list of names | empty | Files that are kept together with the saves. |
| `snapshot_extra_patterns` | list | empty | The same, with one `*` at most. |
| `snapshot_directories` | list | empty | Names of folders. Files in a folder with such a name, at any depth, are kept too. |
| `snapshot_exclude_files`, `snapshot_exclude_patterns` | list | empty | What is never kept. This wins over the others. |

The digits in a save's name are its slot number.

```toml
# saves.toml
[saves]
documents_folders = [["Skylark", "Saves"]]
digit_prefix_suffixes = [["slot", ".skysave"]]
snapshot_extra_files = ["profile.dat"]
```

Refused: a file that sets nothing, unless it names a strategy of your own; a variant twice; a
`steam_app_id` with anything but digits. If no folder is given at all, the package loads and `doctor` warns
that the save folder is unknown.

### `save-layout.toml`

Capability `save-layout`. What the bytes of a save mean. It feeds the save editor and
`saves layout <file>`, `saves get` and `saves patch`, and everything in `progress.toml` refers to it. The
host picks the format by the name and size of the file.

An unknown field is an error in this file.

| Field of `[[format]]` | Type | Default | Meaning |
|---|---|---|---|
| `id` | string | **required** | Used once. |
| `match` | table | **required**, at least one of the two | `{ name_glob = "slot?.skysave", size = 96 }`. `*` is any text, `?` one character. Two formats may not have the same rule. A copy is known by the name within its own, such as `slot1.skysave.bak` or `slot1.skysave (2)`, when no format fits the whole name. |
| `endian` | `little`, `big` | **required** | The order of the bytes in a number. |
| `struct_size` | number | the file's length | How long the data is. Bytes after the end of a shorter file count as zero. |
| `route` | true/false | false | Let `saves inspect`, `saves get` and `saves patch` use this layout. Without it these commands look for a plugin with [`save_codec`](#save_codec) and refuse the save. |
| `decode` | codec id | – | The codec that decrypts the save before it is read (`decrypt_save`). |
| `encode` | codec id | – | The codec that encrypts it again. Needs `decode`. Without it nothing in a decoded save can be edited. |
| `written_along` | list of field paths, one `*` for any characters | – | What the `encode` codec, or without `route` the module that edits the saves, changes by itself along with an edit, such as the game's own percentage. Any other field that changes without being asked for stops the edit. With `encode`, bytes that belong to no field are left to the codec, so name the fields as narrowly as the format allows. |
| `[[format.anchor]] id`, `marker`, `position` | string, text, `after`/`before` | **required** in the table | A text in the file from which places are counted. Every occurrence is numbered from 0. If it is not in the file, that is an error. |
| `[[format.anchor]] optional` | true/false | false | For a part that not every save has, such as the record of a script that runs for a while. Where the text, or the occurrence that a place asks for, is not there, the fields and arrays that are placed by it are left out. |
| `[format.checksum]` | table | – | See below. |
| `whole_when_same` | list of two field paths | – | Two fields with the same value in every save that is whole, for a save whose codec checks it: the checksum the save has and the one that was computed. Where they differ, or one is not in the save, the user reads that the save is damaged and cannot edit it. |
| `size_in` | field path | – | The field in which the save says how long it is. For a save whose checksum does not notice a missing part, such as a plain sum of its bytes. With another length the save counts as damaged. |
| `[[format.field]]` | tables | – | Single values. |
| `[[format.array]]` | tables | – | Repeated values or records. |
| `[[format.preset]] id`, `name`, `description`, `set` | strings, tables | **required** in the table | Edits offered under one name in the save editor and by `saves patch --preset`. `set` holds `{ field = "stores.owned[*].*", to = true }` entries; `to` is a value or `"max"`, and `at_least` raises only a lower value. Optional `when`, as on a field. See [Save layouts](plans/save-progress-map.md#save-layouts-save-layouttoml). |
| `[[format.transfer]] fields`, `same`, `never` | texts, texts, true/false | `fields` and one of the others **required** in the table | When a value means the same in another save, for "Compare" in the save editor. See [below](#values-of-another-save). |
| `[[format.region]] path`, `from`, `to` | string, numbers | **required** in the table | A stretch of bytes whose meaning you only name. Also `category`, `description`, `source`. |

A program that does not know `[[format.preset]]` or `[[format.transfer]]` yet refuses this file because of
it, as it does any unknown field, and then reads no save of the package at all.

**A place** (`at`) is one of these:

- a number: the byte, counted from 0;
- `{ from_end = 4 }`: counted back from the end;
- `{ anchor = "block", index = 2, plus = 8 }`: from the third occurrence of the anchor, 8 bytes on.
  `index` and `plus` are 0 if left out. `add = [{ field = "header.names", mul = 32 }]` adds the value of a
  field times a number.

`add` and `when` can only name a whole-number field that stands earlier in the file.

| Field of `[[format.field]]` | Type | Default | Meaning |
|---|---|---|---|
| `path` | string | **required** | The name of the value, used once: `player.money`. |
| `at` | place | **required** | |
| `type` | see below | **required** | |
| `length` | number | – | In bytes, for texts and `bytes`. |
| `bit_offset`, `bit_count` | number | – | For `bits`. |
| `scale` | number | – | The value shown is the stored one times this. Numbers only. |
| `unit`, `category`, `description`, `source` | string | – | Shown to the user. `source` says how you know. |
| `confidence` | `verified`, `documented`, `inferred`, `unknown` | `unknown` | How sure you are. |
| `edit` | `{ min = …, max = … }` | – | Lets the user change it, between these limits for the **stored** number, before `scale`. At least one of the two, or `one_of = [0, 7, 9]` in place of them, for numbers that each stand for a thing. With `when = { field = "…", equals = 1 }` in it as well, or `at_least` in place of `equals`, only such a save takes the edit, and every save is still read: the liking of a friend whom the player has yet to meet. `when` stands outside of arrays only. |
| `in_file_name` | true/false | false | The value is repeated in the file's name, which is changed along with it. |
| `when` | `{ field = "…", equals = 3 }` | – | The field exists only in such saves. `at_least` can stand in place of `equals`. |

A value with `confidence = "inferred"` is never edited, whatever `edit` says, and the window also refuses
`unknown` ones. So a field to edit needs `edit` **and** `confidence = "verified"` or `"documented"`.

| Type | |
|---|---|
| `u8`, `u16`, `u32` | Whole numbers without a sign, of 1, 2 and 4 bytes. |
| `i8`, `i16`, `i32` | Whole numbers with a sign. |
| `f32` | A number with a fraction, 4 bytes. |
| `bool8` | One byte, false when 0. |
| `bits` | Some bits of a number of `length` bytes, 1 to 8, 1 if left out. |
| `ascii`, `utf16le` | Text of `length` bytes. For `utf16le` the length has to be even. |
| `bytes` | Raw bytes. Needs `length`. |

| Field of `[[format.array]]` | Type | Default | Meaning |
|---|---|---|---|
| `path`, `at`, `when` | as above | `path` and `at` **required** | An element is named `missions[0]`, a field of it `missions[0].done`. |
| `count` | see below | **required** | |
| `element` | table | **required** | `{ type = "u8" }` for single values, or `{ fields = [ … ] }` for records. In a record `at` is a number, counted from the start of the element. |
| `stride` | number | the size of the element | From one element to the next. **Required** when the element has no fixed size. |
| `packed` | true/false | false | For an element of `type = "bits"`: one element follows the other bit by bit, from the lowest bit of the first byte on, as games keep a flag for each entry of a list. `bit_count` is 1 if left out, or 2 or 4; `stride`, `length` and `bit_offset` have no place beside it. |

`count` is one of these:

- a number;
- `{ field = "header.count" }`: the value of an earlier field. `divisor = 4` divides it by 4;
- `{ until_next = true, trailing = 4, divisor = 32 }`: the bytes from the start of the array to the next
  occurrence of the anchor in `at`, less `trailing`, divided by `divisor`. Write the size of an element as
  `divisor`: it is 1 if left out, and then the count is the number of *bytes*.

<a id="values-of-another-save"></a>**Values of another save.** "Compare" in the save editor takes values over from another save. Many games
keep records in the order they made them, so `weapons[2].ammo` can be the rounds of another weapon there, and
counts, handles and running scripts only fit the save they are in. `[[format.transfer]]` says which is which:

```toml
[[format.transfer]]
fields = ["weapons[*].*"]            # as in a preset, `*` is one part of a path
same = ["weapons[*].name_hash"]      # taken only where these are equal in both saves; `[*]` is the same record

[[format.transfer]]
fields = ["weapon_count", "scripts[*].*"]
never = true                         # never taken from another save
```

For a record no rule is about, all of its read-only fields have to be equal in both saves. `same = []` lifts
that. A field that already holds a number outside its own `edit` is never replaced, by a value of another save
or by a preset: such a number stands for something else, such as "not recorded" or "without end".

**The checksum** is a number in the save by which the game notices damage. With this table the host checks
it, and writes the right one after an edit.

| Field of `[format.checksum]` | Type | Default |
|---|---|---|
| `algorithm` | `crc32`, `sum32` (all bytes added up) | **required** |
| `reflected`, `polynomial`, `init`, `xor_out` | true/false, numbers | **required** for `crc32` |
| `store` | `{ at = <place>, type = "u32" }` | **required** |
| `covers` | `{ from = 0, to = "store" }`; `to` is a number, `"store"`, `"file_end"` or `"struct_end"` | **required** |

```toml
# save-layout.toml
[[format]]
id = "skylark-save"
match = { name_glob = "slot?.skysave", size = 96 }
route = true
endian = "little"

[format.checksum]
algorithm = "crc32"
reflected = true
polynomial = 0xEDB88320
init = 0xFFFFFFFF
xor_out = 0xFFFFFFFF
store = { at = 92, type = "u32" }
covers = { from = 0, to = "store" }

[[format.field]]
path = "header.version"
at = 4
type = "u32"
confidence = "verified"

[[format.field]]
path = "player.money"
at = 8
type = "i32"
category = "Player"
confidence = "verified"
source = "bought a hat in the game and compared the two saves"
edit = { min = 0, max = 999999 }

[[format.field]]
path = "player.percent"
at = 12
type = "f32"
unit = "%"

[[format.array]]
path = "relics"
at = 16
count = 8
element = { type = "u8", confidence = "verified", edit = { min = 0, max = 1 } }

[[format.array]]
path = "missions"
at = 24
count = 4
stride = 8
element = { fields = [
    { path = "id", at = 0, type = "u32" },
    { path = "done", at = 4, type = "bool8", confidence = "verified", edit = { min = 0, max = 1 } },
] }

[[format.field]]
path = "player.name"
at = 60
type = "utf16le"
length = 32
```

A save that fits formats of two packages is an error; `--game <folder>` settles it. A save that fits two
formats of one package is not read at all.

### `save-editor.toml`

Capability `save-editor`. The first page of the save editor: the few dozen values a player looks for, by the
names a player uses, in groups. `saves values <save file>` prints them, two saves are compared by them, and the search over everything (Ctrl+K)
finds them. It needs the fields of
`save-layout.toml` or of a [`save_codec`](#save_codec) plugin, and can only offer to change what those let a
user change. The list of all fields shows the names too, where the layout says nothing about a field.

A field that a save does not have is left out, and so is a group without any field, so one file serves the
base game and its episodes. An unknown field of the file itself, a list of names that is not there and an
address given twice are errors.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[[names]] id` | string | **required** in the table | Names this list of names, for `names` below. `yes-no` is taken: it stands for a switch. |
| `[[names]] values` | list of `[value, name]` | **required** in the table | What each value of a field is called, in the order they are offered. A value without a name shows as its number. |
| `[[group]] name` | string | **required** in the table | The heading. Groups stand on the page in their order. |
| `[[group]] note` | string | empty | One sentence under the heading. |
| `[[group]] columns` | list of strings | none | What the fields beside each other stand for, such as three characters. |
| `[[group.value]] name` | string | **required** in the table | What a player calls it. |
| `[[group.value]] also_called` | list of strings | none | What else a player may look for it by, such as `cash` for "Money". The search finds it by these, and they are not shown. |
| `[[group.value]] field` | address | – | The field, in a group without columns. |
| `[[group.value]] fields` | list of addresses | – | One for each column. `""` leaves a place empty. |
| `[[group.value]] also` | list of addresses | none | Fields the game keeps the same as `field`. They are written with it, and undone with it. |
| `[[group.value]] unit` | string | empty | Shown beside the name, such as `$`. |
| `[[group.value]] note` | string | empty | One short sentence under the value. |
| `[[group.value]] min`, `max` | numbers | none | The least and the most that make sense in the game: both or neither. They give a slider, and a value outside of them is noted before it is written; `edit` in `save-layout.toml` is what refuses one. |
| `[[group.value]] none` | whole number | – | The number outside of `min` and `max` that says there is nothing to count, such as `-1` for the ammunition of a weapon nobody carries. It is shown as "None". |
| `[[group.value]] percent` | true/false | false | The save has a share of one, and the user reads and types a percentage: `0.15` is "15%". Needs `min` and `max`, which are what the save has, and stands without `none` and `names`. |
| `[[group.value]] names` | string, or a list of strings | none | The list of names of the values, or one for each column with `""` for none. `yes-no` needs no list: the field is yes or no, whether the save writes 0 and 1 or false and true. |
| `[[group.value]] called_by` | table | none | `{ field = "weapons[0].kind", names = "weapons" }`: the value is called by what this field holds, for records in no fixed order. `name` stands where the list has no name for it. |
| `[[group.value]] when` | list of tables | none | What has to hold for the value to be listed: `{ field = "people.met", bit = 3 }`, `no_bit` for one that is not set, or a field with `at_least`, `at_most` or both. For somebody who has a number in the save before he is met, or after he is gone. |

```toml
[[names]]
id = "pistols"
values = [[0, "Nothing"], [22, "Pistol"], [24, "Desert Eagle"]]

[[group]]
name = "Money and health"

[[group.value]]
name = "Money"
unit = "$"
field = "player.money"
also = ["player.money_on_screen"]

[[group]]
name = "Weapons"
columns = ["Weapon", "Ammo"]

[[group.value]]
name = "Pistol"
fields = ["player.weapon.2.type", "player.weapon.2.ammo"]
names = ["pistols", ""]
```

### `progress.toml`

Capability `progress`. The checklist: everything there is to do in the game, and how to see in a save
whether it is done. It needs a `save-layout.toml`, whose fields it names. `progress <save file>` prints it.

An unknown field is an error in this file.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[game_percent] field` | field path | **required** in the table | The game's own percentage in the save. Write `[[game_percent]]` for several, each with a `when`. |
| `[game_percent] total_field` | field path | – | `field` holds points, and this field how many are 100%. |
| `[game_percent] extract` | `"percent"` | – | Take the number out of a text. Not together with `total_field`. |
| `[[campaign]] name` | string | **required** in the table | One of the stories of a game that has several, such as an episode. The three tables of a game and two episodes tell their saves apart in every list, and the newest save of each is one click away. |
| `[[campaign]] color` | `#rrggbb` | **required** in the table | What its saves are marked with. |
| `[[campaign]] when` | `{ field = "…", equals = … }` | **required** in the table | The saves that belong to it. |
| `[save_name] field` | field path | **required** in the table | The text by which the game's own load menu tells its saves apart. Lists of saves show it. |
| `[save_name] before` | text | – | The name ends before the last place of this text, where the field goes on with something else. |
| `[play_time] field` | field path | **required** in the table | How long the game was played up to the save. |
| `[play_time] unit` | `"s"` or `"ms"` | **required** in the table | What the field counts. |
| `[game_percent] when`, `[[category]] when` | `{ field = "…", equals = 1 }` | – | Only for such saves. For a category, other saves count as another game's. |
| `[[category]] id`, `name` | string | **required** | The id is used once. |
| `[[category]] weight` | number, 0 or more | 1.0 | How much it counts in the true percentage. |
| `[[category]] counts_toward_game_percent` | true/false | false | Each item is a point of the game's own percentage, and the points add up to it. Needs `[game_percent]`. |
| `[[category]] needed_for_game_percent` | true/false or a number | as `counts_toward_game_percent` | Whether the game's own 100% needs these items, or how many of them are enough. The user can then hide the rest. Needs `[game_percent]`. |
| `[[category]] adds_to_game_percent` | `{ points = 5 }` | – | How many percent of the game's own figure the needed items add, in equal parts. `together = true` when nothing is added before the last of them, or `together = ["ann-", "ben-"]` when the items whose ids start alike are added at once. The points of all categories of one save come to 100. Needs `needed_for_game_percent`; not for `counts_toward_game_percent`, whose items are such points already. |
| `[[category]] counts_while` | `{ field = "gang_wars.enabled", equals = true, note = "gang wars are closed until Doberman" }` | – | For items a save can hold before the player had a part in them, such as the districts a gang has in a new game. While the field holds another value none of them counts as done, none can be marked, and the checklist shows the note. Not beside `counts_toward_game_percent`. |
| `[[category]] companion` | file name | – | The state is in this file beside the save, which needs a format in `save-layout.toml` too. |
| `[[category]] items` | table | this or `[[category.item]]` is **required** | Numbered items, or items from a codec; see below. |
| `[[category]] state` | table | see below | How to see whether an item is done. |
| `[[category]] mark` | table | – | How to mark an item; see below. |
| `[[category.item]] id`, `name` | string | **required** in the table | An item. Its id is used once in the category. |
| `[[category.item]] state`, `mark` | table | those of the category | Its own state. |
| `[[category]] early`, `[[category.item]] early` | sentence, or `{ level = "note", reason = "…" }` | risky | What it does when the item is done in a save whose story does not offer it yet; see [below](#what-a-change-of-a-save-is-held-against). |
| `[[wording]] when` | `{ field = "…", equals = 1 }` | **required** in the table | For which saves the items have other names. A mod can give something else for the same feat. |
| `[[wording]] names` | table | **required** in the table | The other name of each such item, by its `category/item`: `{ "rewards/race" = "Golden car" }`. |
| `[[field_rule]] field` | field path, one `*` for any characters | **required** in the table | A field that has a rule; see [below](#what-a-change-of-a-save-is-held-against). |
| `[[field_rule]] at_least_field`, `at_most_field` | field path | – | The field it must not be below or above. A `*` in it is what the `*` of `field` stood for. |
| `[[field_rule]] after` | list of `category/item` | – | What has to be done before the field is changed. |
| `[[field_rule]] level` | `"stops"`, `"risky"` or `"note"` | **required** in the table | How much it matters. |
| `[[field_rule]] reason` | sentence | **required** in the table | Why, as the user reads it. |
| `[[field_rule]] when` | `{ field = "…", equals = 1 }` | – | Only for such saves. |
| `[[category.item]] steps`, `[[category]] steps` | table | – | For an item that is done in several steps, such as three meetings with the same person; see below. |
| `[[category.item]] amount`, `[[category]] amount` | table | – | For an item that grows with a number in the save, such as a skill or money to collect; see below. Not together with `steps`. |
| `[[category.item]] needed_for_game_percent` | true/false | that of the category | For one item that differs from the others. |
| `[[category.item]] optional` | true/false | false | A save without this item is all right. Needs a `where` state without `gone`. |

**Items without a list.** `items = { count = 8, id_format = "relic-{n}", name_format = "Relic {n}" }` makes
eight. `{}` counts from 0, `{n}` from 1, and `{:3}` from 0 with three places. `id_format` needs such a
place holder. `name_format` is `id_format` if left out.
`items = { from = "codec", codec = "skylark.text", file = "Content/names.txt", prefix = "RELIC_" }` asks a
codec for them with [`item_names`](#codec-operations).

**State.** The first column is what you write as `state`.

| State | The item is done when |
|---|---|
| `{ field = "player.has_map" }` | the field meets the condition |
| `{ array = "relics" }` | element 0 for the first item, 1 for the second, and so on. `first = 4` starts at element 4. `field = "done"` names a field of a record. |
| `{ array = "missions", where = { field = "id", equals = 501 }, field = "done" }` | the element whose `id` is 501 meets the condition on `done`. `any = [501, 502]` takes any of these ids. `first = 501` in the state of the category counts up from item to item. |
| the same with `gone = true` instead of `field` | the save has no such element any more |
| `{ array = "found", contains = 17 }` | the list has this value in it |
| `{ field = "stats.jumps", exceeds = ["stats.falls"] }` | the field is greater than the others together |
| `{ sum = ["stats.hats", "stats.shoes"], at_least = 500 }` | the fields come to so much together; two fields or more |
| `{ any_of = [ { field = "a" }, { field = "b" } ] }` | one of these states holds; for what the save keeps in one of several places |
| `{ count_field = "stats.relics", in_order = true }` | the count reaches the item. Without `in_order` only the number done is known, not which. |
| `{ count_field = "stats.jobs", order = { array = "jobs.order", first = 1 } }` | the item is among the first ones of an order that the save has: the array holds the number of the item at each place, and the first item of the category has the number `first`, 0 if left out. In a save without the array, or where it names an item twice, only the number done is known. |
| `{ by_hand = true }` | the save does not record the items. Every item reads as unknown in every save, and the user keeps a mark of their own for each, beside the save; it counts in the checklist once they mark it. It is the category's whole state and takes no other key. Such a category cannot have a `companion`, count toward or need the game's own figure, and none of its items can be marked in the save itself. |

A `where` can also have an `array` of its own, for games that keep the ids in one array and the state in
another at the same positions. A form with `handles`, `first`, `into`, `generation` and `removed` reads the
object handles of Rockstar's older games. `verify_count = "stats.relics"` beside a state names a total in
the save, which is compared with the items.

The condition is one of `equals = 3`, `at_least = 9`, `at_most = 4` and `bit = 5` (bits 0 to 63). `at_least` and
`at_most` can stand together, as for a best time that is -1 until there is one. Without one, any value
but zero, false or empty means done.

**Mark.** The user can mark an item done or not done. The host works out what to write from the state. The
item's own field needs `edit` in `save-layout.toml`. `mark` is for what the state does not say:

| Key of `mark` | Meaning |
|---|---|
| `done`, `undone` | The value to write for each. Not with a `contains` state. |
| `with` | A list of other fields that change along with the item. Each is `{ field = "…" }`, `{ sibling = "…" }` (in the same record) or `{ array = "…", where = { field = "…", equals = 5 }, field = "…" }`, together with `done` and `undone`, with `add = 1` (added when done, taken off again when not), or with `same = true` (it holds the number of the item's own field a second time). |
| `min`, `max`, `otherwise` beside `same` | For a field that can hold something else than how far the item is: `same = true, min = 0, max = 100, otherwise = "she has left for good"`. While it holds a number outside of them, the item is not marked, neither of the two fields follows an edit of the other, and `otherwise` is the reason the user reads. The three stand together. |
| `needs` | What has to be so before the item can be marked done: `{ field = "…", equals = 3, reason = "…" }`, or with `at_least` or `bit`. A number that is kept twice is not carried over before that either. |
| `list` | For a `contains` state: `{ slots = "…", count = "…" }`, the places of the list and the field with their number. |
| `never` | A sentence that says why the item cannot be marked. Only `by_hand` can stand beside it. |
| `never_undone` | A sentence that says why the item cannot be marked as not done, beside a `done` that works. |
| `by_hand` | How much it matters when an edit of a field does what `never`, `never_undone` or `needs` refuses: `"stops"`, `"risky"` (without it) or `"note"`. |

`same` needs an item whose state is the value of one field, and not a bit of it.

**Steps.** Some items take more than one step, and the next one can have to wait for a day of the game.
`steps` says where the save keeps that. The item then has a line of its own on the checklist and on the
map, such as "2 of 3 meetings, the third from day 11, 14:03, in 3 days of the game". While a step waits,
the item is not listed as something that can be done now. What several items share stands in `steps` of
their category, and each item adds the rest. What an item says itself comes first. `progress --json` has the
same under `steps`, by category and item.

| Key of `steps` | Default | Meaning |
|---|---|---|
| `called` | **required** | The word for several steps: `meetings`, `dates`, `deliveries`. |
| `count` | **required** | How many there are. With 1, no line is shown, but a wait still counts. |
| `field` | **required** | Holds the number of the next step. |
| `record` | – | The record that has `field`, `open` and the fields of `until`: `people[3]`. Without it they are whole paths. |
| `first` | 1 | The number of the first step. While the save holds less, the item is not open yet. |
| `finished` | – | What `field` holds once no step is left, when that is not the number after the last. |
| `open` | – | Holds 0 while the next step waits. Without it, the next one can always take place. |
| `until` | – | The day on which it can take place: `{ day = "…", month = "…", hour = "…", minute = "…" }`. Only `day` has to be there. A number below 0 means that there is none. Needs `open`. |
| `now` | – | The clock of the game when it was saved, in the same form, always by whole paths. It tells how long the wait is, and a step whose day has come counts as open. |

```toml
[[category]]
id = "people"
name = "People to meet"
steps = { called = "meetings", field = "next", finished = 99, open = "due", until = { day = "day", hour = "hour" }, now = { day = "clock.day", hour = "clock.hour" } }
state = { array = "people", field = "next", equals = 99 }
item = [
    { id = "ann", name = "Ann", steps = { record = "people[0]", count = 3 } },
    { id = "ben", name = "Ben", steps = { record = "people[1]", count = 1 } },
]
```

`amount` shows how far an item is when the save holds one number for it: "So far: 1,240 of 10,000 dollars" on its
card, and "1,240 of 10,000" beside its name in the list. For an item whose state is one field with `at_least`,
`amount = { called = "dollars" }` is enough. On a category it holds for each of its items.

| Key of `amount` | Default | Meaning |
|---|---|---|
| `called` | **required** | What is counted: `dollars`, `fares`. With `%` the figure is told as a percentage: "12%"; `seconds` are told as a time: "16 h 5 min of 50 h". |
| `field` | the field of the item's state | Holds the number, when the state looks at another field. |
| `of` | `at_least` of the item's state | How much it takes. |
| `when` | – | A state, `{ field = "…", bit = 3 }` for example, that has to hold before the number means anything. |

Nothing is shown for a number above `of` while the item is not done: such a field says something else then. A level of
`skills.toml` whose item has a `when` is told only once that holds.

```toml
[[category.item]]
id = "thief"
name = "Thief"
state = { field = "job.finished", equals = 1 }
amount = { called = "dollars of stolen goods", field = "job.worth", of = 10000 }
```

#### What a change of a save is held against

Every change of a save, from the save editor, the checklist, the map, a preset or a command, is worked out in
memory first. The checklist is read before and after it, and every item that changed is held against `story.toml`
as the save is after all changes together. So a whole chain of missions can be marked at once, and its last link
alone cannot be marked without a word. What stands against a change has one of three levels:

| Level | What happens |
|---|---|
| `stops` | It is never written. |
| `risky` | It is written only after the user has agreed to this one change by its name. |
| `note` | It is told, and nothing more. |

The program finds by itself that an item becomes done which the story does not offer yet, that an item becomes
undone which others that stay done were waiting for, that something can no longer be done afterwards, and that an
edit does what `mark` refuses. The first is risky unless the package says more of it with `early`, on a category
or on an item:

| `early` | Meaning |
|---|---|
| `"a phone call of the story opens the school"` | Risky, and this is why. |
| `{ level = "fine" }` | Nothing happens. It is not mentioned. |
| `{ level = "note", reason = "…" }` | Harmless. The reason can be left out. |
| `{ level = "stops", reason = "…" }` | The game breaks, so it is refused. The reason is **required**. |

Write `fine` for what lies about and is only counted, such as collectibles: whoever is warned of everything reads
no warning. Keep `stops` for what is known to break the game.

`[[field_rule]]` is for fields that are no item. It is told when a change breaks it, and not when the save broke it
before. With neither `at_least_field`, `at_most_field` nor `after`, every change of the field is told, but not one
that a mark takes along; only one of the three can be there.

```toml
[[category]]
id = "schools"
name = "Schools"
early = "a phone call of the story opens the school, and nobody has tried a save in which it was passed before"

[[field_rule]]
field = "player.respect_left"
at_most_field = "player.respect_earned"
level = "risky"
reason = "the game takes what is spent out of what was earned"
```

#### What follows an edit

An edit of a single field in the save editor takes the same fields along, as far as the user did not edit them
too. With `same` that goes both ways: the field that was not edited gets the number that was typed. An item
whose fields cannot follow goes without them, the others do not, and a note says which and why. The totals of
`verify_count` and `[game_percent] field` come last and follow the items as they are then. A total that was
typed beside edited items stays only when they can add up to it; one that was edited alone stays, with a note
when the items say something else.

```toml
# progress.toml
[game_percent]
field = "player.percent"

[[category]]
id = "relics"
name = "Relics"
weight = 2.0
items = { count = 8, id_format = "relic-{n}", name_format = "Relic {n}" }
state = { array = "relics" }

[[category]]
id = "missions"
name = "Missions"
counts_toward_game_percent = true

[[category.item]]
id = "first-flight"
name = "First Flight"
state = { array = "missions", where = { field = "id", equals = 501 }, field = "done" }

[[category.item]]
id = "storm"
name = "Into the Storm"
state = { array = "missions", where = { field = "id", equals = 502 }, field = "done" }
```

Refused: a file with neither a category nor a `[game_percent]`, a category without items, an id used twice,
a negative weight, more than one condition in a state, an `early` or a `[[field_rule]]` without its reason, a rule
that names an item which is not there. A search value cannot have a fraction.

### `story.toml`

Capability `story`. When the items of the checklist can be done: after which mission each one opens, and what
closes it. It needs a `progress.toml`, whose items it names. With it the checklist, the map and
`progress --story` show what a save can do now, what ends soon, what comes later and what is missed.

An unknown field is an error in this file. So is a reference that names no item and no event.

An item is written `category/item`, by the ids of `progress.toml`, and an event `event/id`. `*` stands for
any characters: `missions/*` is the whole category.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[[story_part]] id`, `name` | string | **required** | A part of the story, in playing order. The id is used once. |
| `[[story_part]] items` | list of items | **required** | Its missions. The part is over when none of them can be played any more. |
| `[[story_event]] id`, `name` | string | **required** | Something the save tells that is no item, such as a choice or a character who is gone. The name is what the user reads: "Bea has left". |
| `[[story_event]] state` | table | **required** | How to see that it has happened, written as a [state](#progresstoml) of `progress.toml`. |
| `[[story_event]] decided_in` | list of items | – | The missions in which it is decided. After them it can no longer happen. Without it, it can happen at any time. |
| `[[available]] items` | list of items | **required** | The items this table is about. An item can be in several tables: it can be done whenever one of them is open. |
| `[[available]] only_for` | `{ field = "…", equals = 1 }` | – | Only for such saves, and there in place of the tables of the same item that have no `only_for`. For a mod that gives something under other conditions. |
| `[[available]] after` | list | – | All of these have to be done first. |
| `[[available]] after_any` | list | – | One of these is enough. |
| `[[available]] until` | list of items and events | – | The first of these that is done closes it. |
| `[[available]] taken_back` | true/false | false | What closes it also takes back what was done in it. Routes leave these items out while there is anything else to do, and they stand last under Next up. Needs an `until`. |
| `[[available]] in_order` | true/false | false | Each item of the list opens after the one before it. |
| `[[available]] hours` | list of two times | – | From when to when of a day it can be started: `["20:00", "6:00"]`. The second may be earlier than the first; then it goes past midnight. |
| `[[available]] when` | string | – | When it can be started, where that is no span of hours: "Saturdays and Sundays". Not beside `hours`. |
| `[[available]] call` | string | – | What the phone has to do with it: "The phone rings before it opens". |
| `[[available]] place` | string | – | Where it starts, in words. |
| `[[available]] needs` | list of strings | – | What the player has to have, each by itself: "20% driving skill". |
| `[[available]] reward` | string | – | What it brings. |
| `[[available]] risk` | string, or `{ text = "…", until = "category/item" }` | – | What to beware of. With `until` it is no longer shown once that item is done, and before that the item gives way to others in what is named as the next thing to do. |
| `[[available]] note` | string | – | What fits none of these. The user sees all of them as a table, so keep each short. |
| `[[wording]] when` | `{ field = "…", equals = 1 }` | **required** in the table | For which saves its texts are, in place of the `reward` and `note` in `[[available]]`. |
| `[[wording]] text` | list of `{ items = […], reward = "…", note = "…" }` | **required** in the table | The texts for these items. An empty one leaves out what stands there otherwise. |
| `[clock] hour`, `minute` | field paths | both **required** in the table | Where a save has the time of the day in the game. With it, what can be done now but not at the hour at which the save goes on says when it opens. |
| `[[person]] name` | string | **required** | Somebody who gives the player missions. The map and the checklist show, find and group them by this name. |
| `[[person]] items` | list of items | **required** | What this person gives. An item has one giver at most. |
| `[[character]] name` | string | **required** | One of several the player can be. The map and the checklist show what each of them can do. |
| `[[character]] items` | list of items | **required** | What this character can do. An item may stand with several characters. One that stands with none can be done by anyone. |

An entry of `after` and `after_any` is an item, an event, or a number of several:
`{ of = ["relics/*"], done = 10 }`.

An item that is in no table counts as one the save says nothing about. An item that this save's checklist
does not list, such as one of another episode, stands in nobody's way and closes nothing; a number of
several asks for at most as many as are listed.

`until` closes a table with the first of its things. When an item only ends once two things are both done, give
it two tables that are alike but for `until`: it can be done while one of them is open.

What closes an item for good is shown to the user as a deadline, with the number of missions before it. If
a later table can still open the item after that, it is a pause and no deadline until the last of its times
ends. An item that its own closer needs has none either.

```toml
# story.toml
[[story_part]]
id = "coast"
name = "The coast"
items = ["missions/first-flight", "missions/storm"]

[[story_event]]
id = "pilot-gone"
name = "The pilot has left"
decided_in = ["missions/storm"]
state = { field = "player.pilot", equals = 2 }

[[available]]
items = ["missions/first-flight"]

[[available]]
items = ["missions/storm"]
after = ["missions/first-flight"]

[[available]]
items = ["relics/*"]
after = ["missions/first-flight"]
until = ["event/pilot-gone"]
place = "The islands, which only the pilot flies to"
hours = ["9:00", "17:00"]
needs = ["A pilot's licence"]

[clock]
hour = "header.hour"
minute = "header.minute"

[[person]]
name = "Ann"
items = ["missions/*"]
```

`after` is when a player can sensibly do something. An area the game guards until a mission is over opens
with that mission, even if somebody could get in earlier; the note can say so.

`packages validate` finds a name that is no item, unless the items come from the game's own files. To check
the rules themselves, run `progress <save> --story` on saves from different parts of the game. What is done in
the save before the file opens it is listed at the end: a rule that is wrong, or a player who went early.

Refused: a file without an `[[available]]` table, a part or an event whose id is used twice, a number of
items above those named.

### `skills.toml`

Capability `skills`. What the player's character can train, how, and how long it takes. It needs a
`progress.toml`: each skill is an item of the checklist whose state is a `field` with the highest level as
`at_least`, so it is done at the maximum. With it `progress --skills` and the Completion page set the training
as tasks: first what something in the checklist waits for that could be done now, then what is done soonest.

An unknown field is an error in this file, and so is a reference that names no item.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[[skill]] item` | `category/item` | **required** | The item that is done at the highest level. Its field holds the level. |
| `[[skill]] group` | string | – | The heading it stands under, such as "Weapons" or the name of a character. |
| `[[skill]] good_for` | string | – | What a high level brings, to stand after "good for". |
| `[[skill]] ranks` | list of `{ at, name }` | – | Levels that have a name in the game, from the lowest up. |
| `[[skill]] wanted` | list of `{ level, item }` | – | Items of the checklist that cannot be done below a level. While a save is below it, the item says so everywhere: "Train first: Cycling from 100 to 200, about 3 min". Needs a `story.toml`. |
| `[[skill.way]] do` | string | **required** | What to do, in a few words. At least one way for each skill. |
| `[[skill.way]] place`, `note` | string | – | Where, and what else to know. |
| `[[skill.way]] gain`, `every` | number | – | So many points every so many seconds, … |
| `[[skill.way]] gain`, `each`, `a_minute` | number, string, number | – | … or for each hit or lap, and how many of them a minute brings. The user sees how many are left: "3 runs of 175 m" for `each = "run of 175 m"`. |
| `[[skill.way]] takes`, `gives` | number | – | … or once, after so many seconds: `gives` points, or everything up to `up_to`. |
| `[[skill.way]] up_to` | number | the highest level | The level at which the way stops helping. |
| `[[skill.way]] after`, `until` | list of items | – | What has to be done before the way is open, and what closes it. |

A way without any pace is shown without a time. The program adds the quickest ways that are open up to the
maximum, and names a way that is still closed when it would take less than two thirds of the time.

The rules that `story.toml` has for the skill's own item hold for all of its ways. While the story shuts it, no
way is open, the skill is not set as a task, and its level says why: "can be trained after “Storm”". So a
character who is away for a while, or gone for good, needs no `after` or `until` at each way.

```toml
# skills.toml
[[skill]]
item = "skills/diving"
group = "Body"
good_for = "how long you can stay under water"
wanted = [{ level = 300, item = "missions/storm" }]

[[skill.way]]
do = "Dive, and come up only to breathe"
place = "any deep water"
gain = 50
every = 75

[[skill.way]]
do = "Take the course of the harbour master"
takes = 600
gives = 400
after = ["missions/first-flight"]
until = ["schools/diving"]
```

Take the gains from the game's own files or scripts and say in a comment where they are from. How many hits or
laps a minute brings is an estimate: put the time to get there and to begin again into it.

### `prices.toml`

Capability `prices`. What the things of the checklist cost, and which money in the save pays for them. It needs
a `progress.toml`, and a `story.toml`, which says when each thing is for sale. With it an item says what it
costs and what the player has, "Costs: $30,000, and you have $5,860", has "$24,140 short" beside its name while
that is too little, and its category says what the rest of it costs in all.

An unknown field is an error in this file, and so is an item that the checklist does not have.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `sign` | string | **required** | What stands before an amount, such as `$`. |
| `[[purse]] field` | field path | **required** | The save field that holds the money. At least one purse. Where the save counts cents, the field needs its `scale` in `save-layout.toml`. |
| `[[purse]] name` | string | – | Whose money it is. Needed, and different, for more than one purse. |
| `[[purse]] stash` | `{ field, place }` | – | More of the money, which the player only has to fetch: `{ field = "crib.cash", place = "in the crib" }`. It counts, and the user reads how much of it is there. |
| `[[purse]] only_if` | state, as in `progress.toml` | – | The purse pays only in a save that shows this, such as that its owner is alive. |
| `[[price]] items` | list of `category/item` | **required** | What has this price. |
| `[[price]] costs` | number | **required** | The price, above 0. |
| `[[price]] buyers` | list of purse names | all of them | Who can buy it. The user reads of the one who has the most. |
| `[[price]] only_if` | state, as in `progress.toml` | – | This price counts only in a save that shows this, such as the records of a mod. It has to stand after the usual price of the item, which it replaces. |

```toml
# prices.toml
sign = "$"

[[purse]]
field = "player.cash"

[[price]]
items = ["cribs/harbour-loft", "cribs/lighthouse"]
costs = 25000

[[price]]
items = ["cribs/lighthouse"]
costs = 30000
only_if = { array = "mods", where = { field = "id", equals = 7 }, field = "id", equals = 7 }
```

Take the prices from the game's own files or scripts and say in a comment where they are from.

### `achievements.toml`

Capability `achievements`. What of the checklist, and of the save beside it, the achievements of the store ask
for. It needs a `progress.toml`. With it `steam achievements` and the window say how far the save is with one that
is still locked, "12 of 50 stunt jumps", and name what is left where the save says which. One that no save can
tell says why. The number of the app does not stand here: it is read from the folder the game is installed in, so
two editions of a game with the same achievements share the file. Editions that share their saves
can keep it, with the checklist, in a package that the package of each edition depends on.

Every achievement stands in the file once, in an `[[achievement]]` or among the `ids` of an `[[untied]]`. An
unknown field is an error in this file, and so is an item that the checklist does not have. A game with several
stories has one list of achievements: what a save of another story asks for is left out for that save.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[[achievement]] id` | string | **required** | The achievement's id at the store, which `steam achievements --json` shows. |
| `[[achievement]] items` | list | – | What has to be done: `category/item` with `*` for any characters, as in `story.toml`. Every item that a name matches is needed. `{ of = "jumps/*", needed = 40 }` needs only so many; `of` can be a list of names that count together. |
| `[[achievement]] fields` | list | – | Values of the save. `{ of = "money", sum = 500000 }` needs the values that match to be that high together, `{ of = "score.*", each = 80 }` needs each of them to be that high, and `{ of = "hours", at_most = 30 }` needs each of them to be no higher. `of` can be a list here too. |
| `[[achievement]] game_percent` | number, 1 to 100 | – | How high the game's own figure of `progress.toml` has to be. |
| `[[achievement]] what` | string | the name of the category | What is counted, as it stands after the numbers: `stunt jumps`. Needed for `fields`, `game_percent`, and items of several categories. |
| `[[achievement]] also` | string | – | What the achievement asks for besides, which the save does not show. The user reads it, and is not told that the save has all of it. |
| `[[untied]] ids` | list of ids | **required** | Achievements that no save can tell about. |
| `[[untied]] why` | string | **required** | Why, for the user to read. |

An achievement needs at least one of `items`, `fields` and `game_percent`; with several, they are added up.
An item that has an [`amount`](#progresstoml) shows it here as well, so "taunt 50 people" stands at 3 of 50
and not at 0 of 1. That is also the way to a figure in a file beside the save, which `fields` does not read.

```toml
# achievements.toml
[[achievement]]
id = "SHOW_OFF"
items = ["jumps/*"]

[[achievement]]
id = "PILOT"
items = ["knife-flights/*", { of = "bridges/*", needed = 50 }]
what = "flights"

[[achievement]]
id = "HALF_MILLION"
fields = [{ of = "player.cash", sum = 500000 }]
what = "dollars"

[[untied]]
ids = ["TURKEY"]
why = "the save has the games of bowling, and not the strikes in them"
```

### `world-map.toml`

Capability `world-map`. The map with the items of the checklist on it. It needs `save-layout.toml` and
`progress.toml`.

An unknown field is an error in this file.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `[image] source` | table | **required** | `{ codec = "skylark.map", name = "worldmap" }` asks a codec for the picture. Instead of `name`, `grid = [8, 8]` asks for a picture of 8 by 8 tiles. `{ owner_file = true }`: the user supplies one. |
| `[image] drawing` | table | none | `{ codec = "skylark.shapes" }` names a codec that gives the same map as coloured triangles with [`map_drawing`](#codec-operations), for a game that draws its map from shapes. They are painted over the picture and are sharp at every zoom. It needs a `[transform]`. With `keep = true` the triangles are kept in the manager's folder of the game until `source_identity` of the codec changes or the module does: for shapes that take seconds to make. The window shows the picture until they are there. When they cannot be read, the picture is shown alone and the map says why. |
| `[image] satellite` | table | none | `{ codec = "skylark.world" }` names a codec that gives the world of the game itself: what stands where, and its shapes and textures, with [`world`, `world_shapes` and `world_textures`](#codec-operations). The map then has a button that shows this world from above instead of the picture, with all markers in their places. It needs a `[transform]` that lies straight over the world and stretches it by no more than a tenth. The manager paints the whole world once, about a metre to a point, and keeps it in its folder of the game until `source_identity` of the codec changes or the module does; what is looked at from closer by is painted then. The user's own picture of the map takes it over when it says which part of the world it shows. |
| `[transform] image_y_down` | true/false | **required** | The second axis of the picture runs down. |
| `[transform] world_min`, `world_max` | `[x, y]` | – | The corners of the picture in the game world. Both or neither. |
| `[transform] calibration` | list of `{ world = [x, y], pixel = [x, y] }` | – | At least two points that are known in both, instead of the corners. |
| `[[layer]] category` | category id | **required** in the table | A category of `progress.toml`, once. |
| `[[layer]] position` | `{ codec = "…" }` | **required** without `no_positions` | The codec that gives the places with [`marker_positions`](#codec-operations). Several layers can name the same codec, which is then asked once. |
| `[[layer]] no_positions` | string | – | Instead of `position`: why the category's items have no place the package can give. The map lists every item of the category as having no place and says why; a map file of the user's own can give it places and takes the place of this layer. A category with no place at all, such as a skill, is left off the map altogether instead. |
| `[[layer]] position` with `ids = "records"` | in the same table | `"items"` | The codec's ids are the numbers of the save's records and not the ids of the checklist. A place goes to the item whose state finds its record by that value: `equals` or `any` of its `where` in `progress.toml`. `outlines` below can have it too. |
| `[[layer]] shared` | true/false | false | One place stands for several items: `docks` for `docks-1`, `docks-2` and so on. |
| `[[layer]] chosen_by` | `"step"` or `{ place = "…", end = "…" }` | – | For items that are not always at the same place. The codec numbers the places with `choices`, and this says which number counts. `"step"`: the number of the item's next step, from 1, by its `steps` in `progress.toml`. A table names fields of the save with the number of the place and, when it is another one, of the place whose end counts; `{}` stands for the item's place in its category, from 0: `rides[{}].customer`. A number below 0 means none. The mark moves when the save changes. |
| `[symbols]` | table of category id to string | empty | Exactly one character for a category. It is drawn in the category's markers when they are large enough, and beside its name in the list of categories. |
| `no_markers` | string | **required** when no layer has `position` | Why there are none. Refused together with a layer that has `position`. |
| `[areas] source` | `{ codec = "…" }` | – | The codec that names the districts, with [`areas`](#codec-operations). |
| `[[region]] name` | string | **required** in the table | A city, a county or a borough, as the user reads it. |
| `[[region]] districts` | list of strings | **required** in the table | The names of its districts. A name the map does not have is passed over. |
| `[[player]] position` | two field paths | **required** in the table | Where the save says the player is. |
| `[[player]] home` | two field paths | – | Where the save says this character lives. It stands for a character whose `position` is missing or the origin, and the map says that it is only the home. |
| `[[player]] name` | string | – | Needed, and different, for more than one. |
| `[routes] unit` | `"metre"` | – | A unit of the game's world is a metre, so lengths and distances can be shown. Without it, and without a speed, they only order the lists. |
| `[routes] air_speed` | km/h | – | How fast an aircraft flies. With it, routes in straight lines have a time. A unit of the game's world has to be a metre; `unit` need not say so again. |
| `[routes] roads` | `{ codec = "…" }` | – | The codec that gives the [`roads`](#codec-operations). With them a route can go over land, by the fastest or by the shortest way. |
| `[routes] speeds` | `{ highway, street, lane, off_road }`, km/h | **required** with `roads` | How fast each kind of road is driven, and the ground beside them. |
| `[[closed]] name` | string | **required** in the table | A part of the world to keep out of, as the user reads it. |
| `[[closed]] area` | `{ name = "…" }` | **required** in the table | Its outline: that of the district or the region with this name on the map. With `codec = "…"` too, it is every area of this name that the codec gives with [`areas`](#codec-operations). |
| `[[closed]] after` | `category/item` | – | The item that closes it. Without it, it is closed from the start. |
| `[[closed]] until` | `category/item` | – | The item that opens it. Without it, it is always guarded. A save whose checklist does not have the category, such as that of another episode, does not have the area either. |
| `[[closed]] stars` | 0 to 6 | 0 | The wanted stars the player has there at once. |
| `[[closed]] barred` | true/false | false | The roads into it are barred. |
| `[[closed]] barriers` | `{ codec = "…" }` | – | The codec that gives the places where the roads are barred, with [`marker_positions`](#codec-operations). It says `barred` too. |
| `[[closed]] effect` | string | – | What happens there when it is not the police: "Raiders shoot at once". An area needs `stars`, `barred`, `barriers` or an `effect`. |
| `[[closed]] only_with` | category id | – | Only a save whose checklist has this category has the area, such as one of an episode. |
| `[[closed]] note` | string | – | What else to know about it. |
| `[territories] category` | category id | this or `won_by` | The category with an item for each part of the city that gangs hold. The save has to have a record for each. |
| `[territories] won_by` | list of category ids | this or `category` | Things to do that win the ground around them, in one or more categories. Their markers stay at their own places. An item without an outline wins none. |
| `[territories] outlines` | `{ codec = "…" }` | **required** in the table | The codec that gives their outlines with [`areas`](#codec-operations), by the ids of the items. |
| `[territories] owner` | field of the record | – | The number of the gang that holds it. |
| `[[territories.gang]] name`, `color` | string, `#RRGGBB` | **required** in the table | A gang and its color on the map. |
| `[[territories.gang]] yours` | true/false | false | The player's own. Exactly one is. |
| `[[territories.gang]] owner_is` | number | **required** with `owner` | The gang's number in that field. |
| `[[territories.gang]] strength` | field of the record | without `owner`, this or `districts` | How strong the gang is there. The strongest holds it. |
| `[[territories.gang]] districts` | list of strings | without `owner`, this or `strength` | The gang holds everything there that the player has not won: every outline whose `region` is one of these names. The player's own gang needs none. |
| `[explored] array`, `field` | array path, field of an element | – | The squares of the map the player has been to; 0 is not yet. |
| `[explored] bytes`, `seen_from` | field of type `bytes`, 1 to 255 | –, 1 | The same in one field, with a byte for each square. A square counts as seen from this value on. |
| `[explored] grid` | `[columns, rows]` | **required** with squares | At most 256 each way. |
| `[explored] order` | `"columns"`, `"rows"` | `"columns"` | Column by column from the west, each from the north down; or row by row from the north, each from the west. |
| `[explored] world_min`, `world_max` | as in `[transform]` | those of `[transform]` | What the grid lies over, when it is not the whole picture. Ground beyond it is shown like the square next to it. |
| `[explored] category` | category id | – | Instead of squares: the checklist has an item for each part of the city, done once the player has been there. |
| `[explored] outlines` | `{ codec = "…" }` | **required** with `category` | The codec that gives their outlines with [`areas`](#codec-operations), by the ids of the items. |
| `[[player]] played` | `{ field = "…", equals = 0 }` | – | The save field that says who is played, and its value for this character. The one that is played comes first, and routes start there. |
| `[[live]] version` | string | **required** in the table | One version of the game's program (32-bit), and where it keeps the player while it runs. The map then goes along with them. It only ever reads. |
| `[[live]] base` | number | **required** in the table | The address the program was built for, which the addresses below count with. Where the system really put it is found by itself. |
| `[[live]] known_by` | `{ at = […], is = … }` | **required** in the table | An address, and the whole number of four bytes that only this version has there. In any other nothing is read. |
| `[[live]] position` | list of numbers | **required** in the table | The way to the three numbers (`f32`) of the player's place: a fixed address, and for each further number the pointer that stands there, that many bytes on. The number that is in none of the `axes` is the height, in the heights of [`world`](#codec-operations). |
| `[[live]] forward` | list of numbers | – | The way to the three numbers of the direction they face. |
| `[[live]] axes` | two of `x`, `y`, `z`, with `-` when turned | `["x", "y"]` | Which of the three go across the map and up it, in the units of `[transform]`. |
| `[[live]] playing` | `{ at = […], is = … }` | – | Holds while the player is in the game, and not in its main menu. |
| `[[live]] outdoors` | `{ at = […], is = … }` | – | Holds in the open, in a game that keeps its houses elsewhere. Else the mark stays at the door. |
| `[[live.list]] fills` | string | **required** in the table | The array of the save layout that this list of the running game fills. While the game runs the checklist and the map then count along with it, on top of its newest save. Nothing is taken when a list that has three or more things in the save has none in the game, which has not loaded one yet. |
| `[[live.list]] at` | list of numbers | **required** in the table | The way to the first entry, as in `position`. |
| `[[live.list]] stride` | number | this or `next` | So many bytes from one entry to the next. |
| `[[live.list]] next` | number | this or `stride` | Where an entry has the pointer to the next one, in a list that ends with 0 or goes round. |
| `[[live.list]] count` | number, or `{ at = […], type = … }` | **required** beside `stride` | How many entries there are, or the way to that number. |
| `[[live.list]] key` | string | – | The one of its values that says which entry of the save it is. Without it they stand in the same order, and what the save has beyond them is empty. |
| `[[live.list]] packed` | bool | `false` | The save has one bit for each entry, one after the other from the first byte of the array on, whatever the fields there are called. Such a list has one value without a `field`, and no `key`. |
| `[[live.list]] value` | list of tables | **required** in the table | What each entry has: `field`, the field of the entry in the save, or none where the entry is a number itself; `at`, so many bytes into the entry, and for each further number the pointer that stands there, that many bytes on; `type`, `u8`, `u16` or `u32` (without it); `bit` and `bits`, the lowest bit and how many, one without it; or `is`, so that the field is 1 where this number stands and else 0; and `each = { stride = …, count = … }`, where many such numbers are the bits of the field. |
| `[[live.number]]` | `{ fills = …, at = […], type = … }` | – | The same for a field of the save that stands alone, such as a total. |
| `[icons] codec` | string | **required** in the table | The codec that gives the marks of the game's own map with [`map_icons`](#codec-operations). |
| `[icons] player` | name of an icon | – | The mark of the player. |
| `[icons] categories` | table from category id to icon | none | The mark for the items of a category. |
| `[icons] people` | table from name to icon | none | The mark of somebody who gives missions, by the `name` of the `[[person]]` in `story.toml`. |
| `[icons] items` | list of `{ icon, items }` | none | The mark of some items: `items` has patterns as in `story.toml`, such as `"missions/lark_*"`. The first entry that fits counts. |
| `[icons.drawings]` | table from icon to a list of parts | none | An icon drawn anew, for a game whose own are so small that they are blurred. It is shown while the picture in the game has at most 24 pixels a side, so a mod with large ones is seen. A part is `{ color = "#d02030", path = "M 3 3 H 13 V 13 H 3 Z" }` on a square of 16 by 16, `x` to the right and `y` down; `path` is written as in SVG with `M`, `L`, `H`, `V`, `Q`, `C` and `Z`. With `width` it is a line, with `round = true` one with round ends and corners. Each part lies over the ones before it, and all get a black rim. |

```toml
# world-map.toml
[image]
source = { codec = "skylark.map", name = "worldmap" }

[transform]
image_y_down = true
world_min = [-3000.0, -3000.0]
world_max = [3000.0, 3000.0]

[[layer]]
category = "relics"
position = { codec = "skylark.relics" }

[symbols]
relics = "R"

[icons]
codec = "skylark.icons"
player = "map_player"
categories = { relics = "map_vase" }
people = { "Aunt Wren" = "map_wren" }
items = [{ icon = "map_crown", items = ["relics/crown_*"] }]

[areas]
source = { codec = "skylark.areas" }

[[region]]
name = "Lark City"
districts = ["Harbour", "Old Town"]

[routes]
air_speed = 200
roads = { codec = "skylark.roads" }
speeds = { highway = 120, street = 60, lane = 40, off_road = 30 }

[[closed]]
name = "The islands"
area = { name = "Islands" }
until = "missions/storm"
stars = 3

[territories]
category = "districts"
outlines = { codec = "skylark.district-areas" }
owner = "team"
gang = [
    { name = "The Larks", color = "#3FA64B", owner_is = 0, yours = true },
    { name = "The Rooks", color = "#D8322B", owner_is = 1 },
]

[explored]
array = "map.squares"
field = "seen"
grid = [8, 8]
```

A region groups districts: in the lists, in what `map --regions` counts, and on the map, where a click on
its name shows the line around all of them. Say it once, in the first of these ways that the game allows:

1. The codec gives each area its `region`, when the game's files know it.
2. `[[region]]` lists the districts by name.
3. Without either, the largest outline around a place is its region, as with a city whose box holds the boxes
   of its districts.

A closed area is drawn orange when it has an `until` and red without one, or yellow when it brings only a star
or two. It needs stars or barriers. Routes go around the red and the orange ones where a road does, and leave
out what lies in them, unless the user wants to go there.

A program that does not know `[symbols]` yet refuses this file because of it, as it does any unknown field.

An icon stands for an item by the first of these that names one the installed game has: `[icons] items`, the
person who gives it, its category. Without any it keeps its character from `[symbols]`. The names are those
the codec gives, in lower case. Write a table for what the game itself marks this way, and look at each
picture first; an icon that only looks fitting is better than none, but say so in a comment. `packages
validate` finds a category, a person or a pattern that the package does not have. A name the installed game
does not have becomes a note on the map.

Places are matched with items by id when the codec gives ids for all of them, and by order if not; then
there have to be as many places as items.

`[[places]]` is for places that serve an item and are no item themselves, such as the houses that can be robbed for a
job. While the marker of the item is pointed at or selected, they are small dots on the map, and its card says how
many there are.

Without a `position` the places come from the `map.toml` of the user alone, below the same `name`; so a game whose files
do not say where they are can have them too. Where nobody gives any, the map does not list the kind.

With `listed_under` they are places of their own on the map: the shops, which have what no item has a place for. The
map lists them below that heading with how much of their items is done, draws them as squares, and has a card for each
with what is left there. The checklist leads to them from the items and from the heading of a shop. A list whose names
begin with `Binco: ` has such a heading, so give the places the same name.

| Key of `[[places]]` | Default | Meaning |
|---|---|---|
| `name` | **required** | What they are, as the card has it: `Houses to rob`. |
| `items` | **required** without `listed_under` | The items they serve, as `category/item`. Without any they are only listed for themselves: a pool table, a door, a weapon that lies there again and again. |
| `position` | – | `{ codec = "…" }`, the codec that gives them with [`marker_positions`](#codec-operations). Where it names ids, each is `category/item`, with `*` for any characters, and the place is shown with these items only. With `named = ["…"]` only the places are meant to which the codec gives one of these names, and each serves all `items`: so one codec can give the shops of every name. |
| `listed_under` | – | The heading under which the map lists them for themselves: `Shops`. Those with the same heading stand below each other in the file. |
| `symbol` | – | One character that the map draws for them. Without it they look like the category of what they serve. Needs `listed_under`. |
| `only_with` | – | Only a save whose checklist has this category has them, such as those of one story of a game. |
| `note` | – | One or two sentences, shown at each dot, or on the card. |

**Do not put pictures, icons or coordinates out of the game into the package.** They belong to the game's maker.
Let a codec read them from the user's own files. Where that is not possible, the user can supply them in
`<game root>\.sa-mod-manager\map\map.toml`:

```toml
picture = { file = "my-map.png", world_min = [-3000.0, -3000.0], world_max = [3000.0, 3000.0] }

[[layer]]
category = "relics"
positions = [[120.0, -45.5], [310.0, 22.0]]

[[area]]
name = "Harbour"
region = "Lark City"
outline = [[0.0, 0.0], [100.0, 0.0], [100.0, 80.0]]
```

Places that are no items go to those that the package has under the same name, and stand in for what its codec gives:

```toml
[[places]]
name = "Weapons"
spots = [{ at = [120.0, -45.5], name = "Pistol", note = "On the roof" }, { at = [310.0, 22.0] }]
```

A layer there can have `places` instead of `positions`, a table from item id to place, and `shared`.
Beside `positions` it can have `ends`, one place for each: where the item ends, such as the landing of a
jump, which the map draws with an arrow. An area needs three corners or more, and no `region`. The longer side of the picture may have 8192 pixels.

Where neither the package nor this file gives a place, the layers and areas come from the map file of
another install of the same game, such as the other edition of GTA V: one that is registered, lies beside
this one, or is in a Steam library. The map says so. A picture is not taken over: it may show a changed world.

### `codecs.toml`

Capability `codecs`. Modules that read the game's own formats. [Part 5](#5-modules) says how to write one.

| Field of `[[codec]]` | Type | Default | Meaning |
|---|---|---|---|
| `id` | codec id | **required**, or a family | What the other files call it. |
| `namespace`, `suffix` | string, string | **required** for a family | Instead of `id`: every id `<namespace>.<name><suffix>`, for example one for each category of a checklist. |
| `module` | path | **required** | The `.wasm` file, relative to the package folder. |
| `contract` | string | **required** | `"1.0"`; see [below](#contract-version). |
| `operations` | list | **required**, not empty | The [codec operations](#codec-operations) it answers. |

```toml
# codecs.toml
[[codec]]
id = "skylark.map"
module = "modules/skylark.wasm"
contract = "1.0"
operations = ["map_image", "source_identity"]

[[codec]]
id = "skylark.relics"
module = "modules/skylark.wasm"
contract = "1.0"
operations = ["marker_positions"]

[[codec]]
id = "skylark.areas"
module = "modules/skylark.wasm"
contract = "1.0"
operations = ["areas"]

# skylark.weapon-names, skylark.car-names, and so on
[[codec]]
namespace = "skylark"
suffix = "-names"
module = "modules/skylark.wasm"
contract = "1.0"
operations = ["item_names"]
```

One module file can stand behind several ids; it sees in the request which one is meant. A family can answer
any operation, as a single id can.

A codec id is known in your package and in the packages that depend on it, and nowhere else. Inside that
group each id has one owner: an id that is there twice, that a family of the same group covers, or that two
families share makes the loader refuse the package. What an unrelated package calls its codecs does not
matter.

Also refused: a module that is missing, lies outside the package or is not a WebAssembly file, a contract the
program does not have, and an operation that is not one of the codec operations.

### `plugins.toml`

Capability `plugins`. Modules that answer questions of the host.

| Field of `[[plugin]]` | Type | Default | Meaning |
|---|---|---|---|
| `id` | plugin id | **required** | |
| `module` | path | **required** | As in `codecs.toml`. |
| `contract` | string | **required** | `"1.0"`, as in `codecs.toml`. |
| `operations` | list | **required**, not empty | The operations of [part 6](#6-reference-plugin-operations) it answers. |
| `archive_extensions` | extensions | **required** with `archive_format`, else refused | The archives it can read. |

```toml
# plugins.toml
[[plugin]]
id = "skylark.tools"
module = "modules/skylark.wasm"
contract = "1.0"
operations = ["validate_launch", "resolve_load_order"]
```

- The host calls only the operations you list. A name that is not in part 6 makes the loader refuse the
  package, and the reason names the nearest one there is.
- Two plugins of a package, or of a package and its dependencies, cannot list the same operation. The
  exceptions are `archive_format`, `semantic_merge` and the seven `resolve_` operations.


## 5. Modules

A module is a WebAssembly file. WebAssembly is a small machine code that many languages can be compiled to
and that runs in a sandbox: the module sees its own memory and the functions the host gives it, and nothing
else of the computer.

Host and module speak JSON. The host writes a request into the module's memory, calls it, and reads the
answer out of that memory. Every call starts with a fresh memory, so a module cannot remember anything from
one call to the next.

### What a module exports

| Export | Signature | Meaning |
|---|---|---|
| `memory` | memory | The module's memory. Compilers export it by themselves. |
| `alloc` | `(len: i32) -> i32` | Makes room for `len` bytes and returns the address. |
| `run` | `(ptr: i32, len: i32) -> i64` | Reads the request at `ptr`, `len` bytes of UTF-8 JSON, and returns where the answer is: `(address << 32) \| length`. The answer is UTF-8 JSON too. |
| `failure` | `() -> i64` | Optional. Returns a text, packed the same way, that says why `run` gave up. |

To refuse a request, stop with a trap: the WebAssembly instruction `unreachable`, which
`std::process::abort()` compiles to in Rust. The host then calls `failure`, if there is one, and shows up
to 4096 bytes of its text to the user. An answer that is not valid JSON is a failure too.

A plugin and a codec get the same kind of request and differ in one key:

```json
{ "contract": "1.0", "plugin_id": "skylark.tools", "operation": "validate_launch", "executable": "Skylark.exe" }
```

```json
{ "contract": "1.0", "codec_id": "skylark.map", "operation": "map_image", "name": "worldmap" }
```

The keys can come in any order. Use a real JSON parser for anything but a toy. Ignore keys you do not know;
later versions may add some. When a module is asked an operation it does not have, let it trap with a
reason.

### What the host offers a module

These functions are imported from the module name `host`. A module that imports anything else, for example
the system interface WASI, cannot be started.

| Function | Signature | Result |
|---|---|---|
| `read_file` | `(path_ptr: i32, path_len: i32, out_ptr: i32, out_cap: i32) -> i32` | Reads a whole file of up to 64 MiB into `out_ptr`. Returns the number of bytes. |
| `file_size` | `(path_ptr: i32, path_len: i32) -> i64` | The size in bytes. |
| `read_file_range` | `(path_ptr: i32, path_len: i32, offset: i64, out_ptr: i32, out_cap: i32) -> i32` | Reads up to `out_cap` bytes from `offset` on. Returns the number of bytes, 0 after the end. |
| `read_unpacked_range` | `(path_ptr: i32, path_len: i32, offset: i64, length: i64, out_ptr: i32, out_cap: i32) -> i32` | Unpacks the zlib stream that lies in the `length` bytes from `offset` on, some twenty times as fast as a module can. What follows the stream is ignored. Returns the number of bytes that came out, at most `out_cap`. Since contract `1.1`. |
| `read_deflate_range` | `(path_ptr: i32, path_len: i32, offset: i64, length: i64, skip: i64, out_ptr: i32, out_cap: i32) -> i32` | Unpacks one complete raw DEFLATE stream that begins at `offset` and ends somewhere within `length` bytes. Returns how many bytes it holds from `skip` on and copies as many of them as fit, so an `out_cap` of 0 asks for the size. The host remembers what it unpacked lately: ask for just the parts you need, one after the other. Since contract `1.3`. |
| `read_lz4_range` | `(path_ptr: i32, path_len: i32, offset: i64, length: i64, skip: i64, out_ptr: i32, out_cap: i32) -> i32` | The same for an LZ4 block, which is exactly these `length` bytes: what it holds from `skip` on. Ask for several things of a large block at once: each call unpacks it from its beginning. Since contract `1.2`. |
| `read_survey` | `(number: i32, offset: i64, out_ptr: i32, out_cap: i32) -> i32` | While a module answers `world` from its surveys: the bytes of the survey with this number, counted from 0. Returns how many there are from `offset` on and copies as many of them as fit, so an `out_cap` of 0 asks for the length. -1 when there is none of this number. Since contract `1.4`. |
| `list_directory` | `(path_ptr: i32, path_len: i32, out_ptr: i32, out_cap: i32) -> i32` | Writes a JSON list, sorted by name, of `{"name", "dir", "len", "modified_unix"}`. The path `"."` or an empty one is the opened folder. Returns the number of bytes. |
| `sha256_file` | `(path_ptr: i32, path_len: i32, out_ptr: i32, out_cap: i32) -> i32` | Writes `sha256:` and 64 hexadecimal digits. Returns the number of bytes. |
| `find_sha256_window` | `(path_ptr: i32, path_len: i32, start: i64, end: i64, fingerprint_ptr: i32, step: i32) -> i64` | Looks between `start` and `end`, at most 512 MiB, in steps of `step`, for 32 bytes whose SHA-256 is the 32 bytes at `fingerprint_ptr`. Returns their offset in the file, or -1. It finds a known key without having the key in the package. |

A negative result is an error:

| Code | Meaning |
|---|---|
| -1 | Not found. |
| -2 | Refused: the path leaves the opened folder. |
| -3 | Too large. |
| -4 | The buffer is too small. Nothing useful was written. |
| -5 | Could not be read, or an address lies outside the module's memory. |
| -6 | A negative offset, in `read_file_range`, `read_unpacked_range`, `read_deflate_range` and `read_lz4_range`. |
| -7 | What is packed is damaged or ends too early, in `read_unpacked_range`, `read_deflate_range` and `read_lz4_range`. |

**Paths** are relative to the one folder the host opens for the call, with `/` between folders. An absolute
path, a `\` and `..` are refused, and so is a link that leads out of the folder. For most operations the
folder is the game root; part 6 names the exceptions. A module can only read. There is no function to write
a file, start a program, open a network connection or ask the time.

**Answers are kept.** The host notes every path that a codec asks for and every folder that it lists. It
gives the same answer again without running the module, also after a restart, until the module, the request
or one of those files and folders is another one. A file counts as another one when its place, its size or
its times change. Saves, `map_drawing` and the operations of a world are left out: a save is never kept, and
a drawing and what is painted of a world are kept by `source_identity`. You have nothing to do for this, and an error is never kept.

#### The bytes of a world

For a game whose world is to be shown from above. In Rust, `world_response`, `shapes_response` and
`textures_response` of the guest crate write them from the types of `sa-mod-manager-world-scene`. All numbers have
four bytes, the lowest first; whole ones are `u32`, the others `f32`. A *text* is its length in bytes and then its
UTF-8, a *list* is its length and then its items. Every answer begins with the number `2`, the form of all this. A
`world` can begin with `3` instead, since contract `1.4`: then each thing has more to say, as noted below.

- **`world`**: the list of models; the list of what stands somewhere; the list of simple versions; how many of the
  first things of the list are only seen from close by; the list of water faces.
  - A model: the name of its shape and the name of its set of textures, both texts that you choose and get back;
    the middle of a ball around it as x, y, z, and the radius of the ball. A model can have its textures in several
    sets: set their names apart by blanks, and the first set that has a texture of the wanted name gives it. A set
    that many models share is then read once.
  - The first number of a place grows to the right of the map and the second one to its top. If those of your game
    run the other way, turn them around.
  - What stands somewhere: the number of its model in the list, counted from 0; its place x, y, z; and how it is
    turned, as x, y, z, w. `z` is up.
  - A game with a large world has simple versions of its things for the distance. The picture of the whole world is
    painted from these when you say how many things are only seen from close by: put those first in the list. From
    afar the simple versions and the rest of the list are seen, from close by the list alone. With `0` everything is
    seen from everywhere. In both cases a simple version also fills a place where nothing else is.
  - In the form `3` a thing goes on after its turn: how many times its own size it is, along the ground and upwards;
    the number of the simple version that stands for it, in the list of those and counted from 0, or `4294967295` for
    none; and, for a simple version, from how near in metres the game shows what it stands for, else `0`. A simple
    version can have a simpler one in the same way. Then exactly one level is ever drawn: in three dimensions a simple
    version gives way once one is near enough and all that names it has been read, and from above only the simple
    versions count that stand for no other ones. Say this when one simple version stands for several things, or stands
    elsewhere than they do. Without any links one belongs to the thing at the same place.
  - A water face: three corners as x, y, z.
- **`world_shapes`**: a list of shapes. A shape is the number of its corners; x, y, z of each; its place on the
  texture as two numbers of each; its light as red, green, blue and one byte more of each; the list of surfaces;
  the list of triangles; the list of textures that come with the shape itself, which go before those of its sets. A
  surface is the name of its texture, empty for none; red, green, blue and how solid it is, a byte each; and `1` when
  nothing is seen through it whatever its texture says, or `0`. A triangle is three corner numbers and the number of
  its surface.
- **`world_textures`**: a list with a list of textures for each name. A texture is its name; its width; its height;
  its form, `1`, `3` or `5` for DXT1, DXT3 and DXT5 and `32` for blue, green, red and how solid, a byte each; `1`
  when something can be seen through it, or `0`; and the list of its sizes, the largest first and each next one
  half as large. A size is the number of its bytes and then the bytes. Give the smaller sizes when the game has them:
  otherwise the manager makes them, which takes longer than reading them.

**A world that has to be looked for.** When the archives of a game have no index that can be read, finding its world means
looking through all of them. Answer `world` with `{"surveys": {"count": 18, "form": "skylark 1"}}` then. The manager asks
`world` again for each of them, several at a time, with `"survey": 0` and so on, and you answer
`{"survey": {"ptr", "len"}}` with whatever bytes you need later: what is in one archive, for example. At last it asks with
`"surveyed": 18`, and you read them all with `read_survey` and answer with the world. Each survey is kept until one of the
files you looked at for it is another one, or `form` is another text. It is *not* made again because your module is another
one, so change `form` whenever the same file would give another survey. Since contract `1.4`; `surveys_wanted`,
`survey_response` and `host_files::survey` of the guest crate do this in Rust.

### Limits

| | Most operations | `map_image` | `map_icons`, `map_drawing` | `source_identity` | The operations of a world |
|---|---|---|---|---|---|
| Memory | 64 MiB | 384 MiB | 128 MiB | 64 MiB | all that a module can have |
| Fuel | 10,000,000,000 | 20,000,000,000 | 20,000,000,000 | 20,000,000,000 | 16,000,000,000,000 and more |

**Fuel** is a budget of work: each instruction uses some of it, and the module is stopped when it runs out.
There is no limit on the time by the clock. The module file may have 32 MiB, the answer 64 MiB. A module has
one memory, at most 4 tables and at most 10,000 table elements. The WebAssembly proposals for several
memories, tail calls and extended constants are switched off.

### Contract version

The `contract` of a `[[codec]]` or `[[plugin]]` entry says which version of this part the module was written
for. The host has `1.4`. Version `1.1` added `read_unpacked_range`, `1.2` added `read_lz4_range`, `1.3` added `read_deflate_range` and
`1.4` added `read_survey` and the form `3` of a world. A module says
the version of the newest call it imports, in all of its entries. A module works when the first number is the same as the host's and the
version is not newer; anything else makes the loader refuse the package. It has nothing to do with the
`contract` of `package.toml`.

### Codec operations

The host picks the codec by the id that another file of the package names, and asks it one of the
operations its `[[codec]]` entry lists. A `?` after a field means that it can be missing.

| Operation | Asked for | Fields of the request | Answer |
|---|---|---|---|
| `source_identity` | whether the picture of the map has to be read again | `grid?`: `[columns, rows]`, `name?` | `{"identity": string or null}`. Any text that changes when the source files do. |
| `map_image` | the picture in `world-map.toml` | `grid?`, `name?` | `{"image": {"width", "height", "rgba_ptr", "rgba_len"}}` or `{"image": null}`. The two last fields say where in the module's memory the pixels are, 4 bytes each: red, green, blue, alpha. For a small picture `rgba_hex`, the pixels in hexadecimal, can stand in their place. |
| `map_drawing` | `[image] drawing` in `world-map.toml` | `part` | `{"drawing": {"ptr", "len"}, "parts"?, "finest"?}` or `{"drawing": null}`: the map as coloured triangles in the coordinates of the positions, as `len` bytes at `ptr` in the module's memory. First the number of corners; then for each corner its x and y as `f32` and its red, green and blue with one byte to fill up; then three corner numbers for each triangle, up to the end. All numbers have four bytes, the lowest first. A later triangle lies over an earlier one. When the highest bit of the number of corners is set, a height as `f32` for each corner follows the corners, and the higher triangle lies over the lower one. A large map can come in up to 4,096 parts: `parts` says how many there are, and the other ones are asked for with `part`, counted from 0, several at a time by different instances of the module. With `finest`, triangles that are hidden below others are left out, looked at that many units of the coordinates apart. In Rust, `drawing_response` and `drawing_part_response` of the guest crate write it. |
| `world` | `[image] satellite` in `world-map.toml` | – | `{"world": {"ptr", "len"}}` or `{"world": null}`: what stands where in the open, as [bytes](#the-bytes-of-a-world) in the module's memory. |
| `world_shapes` | the same | `names`: the shapes that are wanted, as `world` calls them; `least?`: triangles smaller than this can be left out, because the world is painted from afar | `{"shapes": {"ptr", "len"}}`: their [bytes](#the-bytes-of-a-world), one for each name and in the same order. One that cannot be read is empty. When all of them are more than you can hand over at once, answer with the first ones only, at least one: the rest is asked for again. |
| `world_textures` | the same | `names`: the sets of textures that are wanted; `longest?`: sizes with a side longer than this can be left out where there is a smaller one | `{"textures": {"ptr", "len"}}`: the [bytes](#the-bytes-of-a-world) of each set, in the same order, or of the first ones as above. |
| `map_icons` | `[icons]` in `world-map.toml` | `names?`: the ones that are wanted | `{"icons": [{"name", "width", "height", "rgba_ptr", "rgba_len"}, …]}` or `{"icons": null}`. The pixels are handed over as in `map_image`, with an alpha that the colours are not multiplied by. A name is in lower case and comes once. Give each picture as large as the game has it, cut to its own box when it lies on a sheet. Without `names`, give all marks of the map; a wanted name that the game does not have is left out. At most 2,048 icons of up to 512 pixels a side, together 64 MiB of pixels. |
| `decrypt_save`, `encrypt_save` | `decode` and `encode` in `save-layout.toml` | `bytes_hex` | `{"bytes_hex": string or null}` |
| `item_names` | items `from = "codec"` in `progress.toml` | `file`, `prefix` | `{"items": [[key, name], …]}` or `{"items": null}` |
| `marker_positions` | the places of a map layer | – | `{"positions": [[x, y], …], "ids"?: [string, …], "heights"?: [number or null, …], "ends"?: [[x, y] or null, …], "choices"?: [number or null, …]}` or `{"positions": null}`. An id that comes again is a further place where the same item can be begun; the map puts its mark at the one nearest to the player. `heights` says how high each of them lies, in the heights of `world`; `null` is for one that simply lies on the ground, and for one whose height the files do not say. In the 3D view the mark then stands on the roof or the ledge where the thing is. `ends` says where each of them ends, such as the landing of a jump. `choices` needs `ids` and numbers the places of one item, of which only one counts at a time; `chosen_by` of the layer says which. A number comes once for each id. The place with `null` stands for the item while the save has no number. |
| `roads` | the roads that routes go over | – | `{"roads": [{"ends": [a, b], "kind": "highway", "street" or "lane", "one_way": bool, "line": [[x, y], …]}, …]}` or `{"roads": null}`. `ends` are the numbers of the crossings at the first and the last place of `line`; roads that meet share one. One with `one_way` is driven from the first to the last place only. |
| `areas` | the districts of the map, and its closed areas | – | `{"areas": [{"name": string, "region"?: string or null, "outline": [[x, y], …]}, …]}` or `{"areas": null}` |

`null` means that this codec has nothing to give, for example because the user's game does not have the
file. An answer is refused when

- the pixels are not exactly width × height × 4 bytes, or more than 256 MiB;
- a hexadecimal text has an odd length or other characters;
- `positions`, `areas` or `roads` is an empty list (say `null`), or holds a number that is not finite;
- `ids`, `heights`, `ends`, `choices`, `names` or `notes` has another length than `positions`;
- an area has no name or fewer than three corners;
- a road has an unknown kind or fewer than two places.

### A minimal module in Rust

This plugin refuses to start the game when the file `Content/world.dat` is missing. It uses nothing but
Rust's standard library.

> **This example has not been compiled.** It was written from the interface described above. If your
> compiler objects, trust the tables and not the example.

`Cargo.toml`:

```toml
[package]
name = "skylark-module"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[profile.release]
opt-level = "s"
panic = "abort"
```

`src/lib.rs`:

```rust
use std::sync::Mutex;

#[link(wasm_import_module = "host")]
unsafe extern "C" {
    fn file_size(path_ptr: *const u8, path_len: usize) -> i64;
}

/// Why the last request was given up, for `failure`.
static REASON: Mutex<String> = Mutex::new(String::new());

/// The size of a file in the folder the host opened, or a negative error code.
fn size_of(path: &str) -> i64 {
    // Safety: pointer and length describe `path`, which lives until the call returns.
    unsafe { file_size(path.as_ptr(), path.len()) }
}

/// Leave `text` in memory for the host and return its address and length.
fn hand_over(text: String) -> i64 {
    let bytes = text.into_bytes().into_boxed_slice();
    let len = bytes.len() as i64;
    let address = Box::into_raw(bytes) as *mut u8 as usize as i64;
    (address << 32) | len
}

/// Give up. The host asks `failure` for the reason.
fn give_up(reason: &str) -> ! {
    if let Ok(mut text) = REASON.lock() {
        *text = reason.to_string();
    }
    std::process::abort()
}

fn answer(request: &str) -> String {
    // The host sends JSON without spaces. A module with more to do should parse it.
    if !request.contains("\"operation\":\"validate_launch\"") {
        give_up("this plugin only answers validate_launch");
    }
    if size_of("Content/world.dat") < 0 {
        return r#"{"accepted":false,"reason":"Content/world.dat is missing; repair the game first"}"#.to_string();
    }
    r#"{"accepted":true}"#.to_string()
}

#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: i32) -> i32 {
    let mut buffer = Vec::<u8>::with_capacity(len.max(0) as usize);
    let address = buffer.as_mut_ptr() as usize as i32;
    std::mem::forget(buffer);
    address
}

#[unsafe(no_mangle)]
pub extern "C" fn run(ptr: i32, len: i32) -> i64 {
    // Safety: the host wrote `len` bytes to the address that `alloc` returned.
    let bytes = unsafe { std::slice::from_raw_parts(ptr as usize as *const u8, len as usize) };
    match std::str::from_utf8(bytes) {
        Ok(request) => hand_over(answer(request)),
        Err(_) => give_up("the request is not UTF-8"),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn failure() -> i64 {
    match REASON.lock() {
        Ok(text) => hand_over(text.clone()),
        Err(_) => 0,
    }
}
```

`#[unsafe(no_mangle)]` and `unsafe extern` need Rust 1.82 or newer. Build it with:

```powershell
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
```

Copy `target\wasm32-unknown-unknown\release\skylark_module.wasm` to `skylark\modules\skylark.wasm`, add
`"plugins"` to `capabilities` in `package.toml`, and add this file:

```toml
# plugins.toml
[[plugin]]
id = "skylark.tools"
module = "modules/skylark.wasm"
contract = "1.0"
operations = ["validate_launch"]
```

A new build of the module is used at the next call; the host recognises it by its content.

## 6. Reference: plugin operations

### How to read this part

An operation is a question the host asks. It asks only plugins that list the operation in `plugins.toml`,
and only those of the game's own package and of the packages it depends on. The four
[tool operations](#tool-operations) are the exception.

- Every request also has `contract`, `plugin_id` and `operation`. The tables show the rest.
- `?` after a field: it can be missing. *Or null*: it is there and can be `null`.
- *Slot*, *bytes*, *files* and other counts are whole numbers.
- `…_hex` is a run of bytes in hexadecimal, two digits for a byte.
- The folder a module can read is the game root unless the text says otherwise.
- **"Logged"** means that the host writes a line in its log and goes on as if the plugin had not been
  there. **"Stops"** means that the action fails and the user sees the reason.

### Operations that allow or refuse an action

All of these ask: may this be done? The answer is always the same:

```json
{ "accepted": false, "reason": "why not, in a sentence for the user" }
```

`accepted` has to be there and be true or false; `reason` can be missing. `false`, a trap and an answer
without `accepted` all **stop** the action. So a plugin with a mistake blocks what it was meant to guard.

| Operation | Asked before | Request |
|---|---|---|
| `validate_proposal` | deployments, imports, patches, rollbacks and updates that were put forward as a proposal, and a permanent install | `proposal`: `{plan_digest, authorization_digest, items: [{mod_id, from_version?, to_version, source_kind, include, dependency_of?, download_sha256?, compatibility?}], skipped?, items_requiring_archive?}`. For a permanent install `to_version` is `verified-package` and `source_kind` is `install`. |
| `validate_launch` | the game is started | `executable` (relative to the game root, with `/`), `variant` or null, `launcher` or null, `args` (list) |
| `validate_deployment_plan` | a run puts its files in place | `plan`: `{profile, roots, total_files, skipped_files, suppressed_files, already_present_files, identical_files, existing_files, runtime_files, save_files, total_bytes, overwrites: […], missing_sources: […], option_choices: {mod: […]}, placements: [{mod_id, source, destination}], in_place: […]}` and further counts |
| `validate_rollback` | a run is taken back | `journal`, `cleanup`, `keep_loader_config` |
| `validate_import` | a mod is imported | `package`, `as_id` or null, `include_all_options`, `refresh_roots` |
| `validate_mod_removal` | an imported mod is removed | `removal`: `{id, config_dir, library_dir, local_package_dir, profiles, unreadable_profiles, bytes, trash_batches, bootstrap_files}`, `keep_library` |
| `validate_adopt` | a game folder is adopted | `report`: `{version, game_root, profile, candidates: [{folder, path, files, bytes, matched_mod, confidence, evidence}], bootstrap, root_plugins, script_files, direct_changes: [{path, bytes, mtime_unix}], warnings}`, `profile`, `activate`, `merge` |
| `validate_bootstrap_install` | loader files are installed | `mod_id`, `files`: `[{source, destination}]` |
| `validate_bootstrap_uninstall` | loader files are taken out | `manifest`: `{version, mod_id, installed_unix, in_progress, files: [{destination, action, backup?, sha256?, read_only?}]}` |
| `validate_environment_delete` | the separate game folder of a profile is deleted | `profile`, `environment_root` |
| `validate_save_restore` | saves are put back | `snapshot` (the id of the snapshot, or of the revision of a save set), `profile` or null, `set` (the name of the save set) or null, `reason`, `force`, `roots`: `[{path, label}]` (the save folders), `files`: `[{name, bytes, sha256}]` |
| `validate_state_restore` | a backup of the manager's own state is put back | `id`, `files` (how many) |
| `validate_trash_restore` | removed files are put back | `batch`, `force`, `entries` |
| `validate_trash_delete` | removed files are deleted for good | `batches` (list), `older_than_days` or null |
| `validate_update_apply` | updates are installed | `plan`: `{version, plan_id, created_unix, profile, items: [{mod_id, from_version?, to_version, source_kind, page_url?, include, is_dependency, dependency_of, confidence?, url?, name?, sha256?, size?, compatibility?}], skipped, notes}`, `redeploy`, `archives` (ids) |
| `validate_update_rollback` | an update is taken back | `batch_id`, `redeploy`, `status`, `mods` (list) |

### Finding and starting the game

#### `discover_install`

*Is this folder the game?* Asked before `discovery.toml` is used, with the examined folder open.

- Request: `root`, always `"."`.
- Answer: `{"matched": true, "executable": "Bin/Skylark.exe", "game_root": "Bin"}`. `executable` and
  `game_root` are relative to the examined folder; `game_root` can be missing or null, for the folder
  itself.
- Invalid: no `matched`; an executable that is no file, or not inside `game_root`. Logged, and then
  `discovery.toml` decides.

A package with this operation is the package of a game even without executables in `discovery.toml`.

#### `detect_game_version`

*Which version is installed?*

- Request: `path`, the executable, relative to the game root.
- Answer: `{"version": {"display": "Skylark 1.2", "supported"?: true}, "variant": {"id": "steam", "numeric"?: 2, "display": "Steam"}}`.
  `supported` is false if missing.
- Invalid or missing: the version counts as unknown.

#### `resolve_launch`

*What exactly is started?* The strategy operation for `launch`.

- Request: `strategy`, `variant` or null, `launcher` or null, `args` (list), `env` (object).
- Answer: `{"program": "Skylark.exe", "args"?: ["-windowed"], "env"?: {"SKYLARK_LANG": "en"}}`. `program`,
  which may also be called `executable`, is relative to the game root. `args` replaces the arguments; `env`
  is added to the environment.
- Invalid: no program, one that is not an existing file of the game, values of the wrong type. Stops.

### Importing and planning a mod

For these the plugin sees one mod: files and folders with their paths, sizes and kinds. It decides which
content is installed and where. A **component id** in an answer is the destination id that
`placement.toml` maps to a folder.

#### `detect_install_candidate`

*Is this file content, and what belongs to it?* Asked for each file and folder of a mod, before everything
else.

- Request: `path`, `size`, `is_dir`.
- Answer: `{"component": "skylark-script", "source_root"?: "Scripts", "notes"?: ["…"]}`. `source_root` is
  the file or folder of the mod to install; `path` itself if missing. An answer without `component` leaves
  the file to the next rule.
- Invalid: a component id of the wrong form, a `source_root` that leaves the mod. Logged, and the next rule
  decides.

#### `classify_entry`

*Which kind of file is this?* Asked after `detect_install_candidate`, before `components.toml`.

- Request: `path`, `size`, `is_dir`.
- Answer: `{"component": "skylark-script"}`, or an object without `component`.
- Invalid: logged, and the next rule decides.

#### `propose_operations`

*Is something missing from the plan?* Asked when a plan has been made. It can add to the plan; it cannot
take away. The folder open is the mod, if the mod is a folder, and the game root if it is an archive.

- Request: `package` (the mod id), `entries`: `[{path, is_dir, size}]`, `operations`:
  `[{source_root, target_kind, target_root, file_count, total_bytes, optional}]`.
- Answer: `{"operations": [{"source_root": "Extras", "target_kind": "direct-managed", "optional"?: true, "notes"?: ["…"]}]}`.
  The list can be empty.
- Invalid: no list; an entry without `source_root` or `target_kind`; a `source_root` that leaves the mod or
  has no files; the kind `bootstrap`; a kind other than `direct-managed` that `[destinations]` does not
  have; wrong types. Stops the plan. An operation that is already in the plan is left out quietly.

#### `transform_archive_entry`

*Should this file be changed on its way into the library?* Asked for each file when a mod is imported, from
an archive or from a folder. It changes the copy in the library; the folder the mod came from stays as it is.

- Request: `entry` (its path in the mod), `bytes_hex`.
- Answer: `{"bytes_hex": "…"}` with the new content, or null to keep it.
- Invalid: hexadecimal text that is none. This and a trap stop the import.

Every file of every such mod goes through this in hexadecimal, two bytes for one. The request has to fit into
the module's 64 MiB of memory, so a mod with a file of 32 MiB or more can no longer be imported. Do not
declare this operation unless the game cannot do without.

#### `readme_compatibility`

*Which versions of the game does this readme speak of?* Asked for each readme at import until one gives an
answer.

- Request: `adapter`, `name` (of the readme), `text`.
- Answer: `{"compatibility": …}` with null or
  `{"supported": [{"adapter"?, "variants"?: […], "min_build"?, "max_build"?, "predicate"?, "label"?}], "unsupported": […], "mode": "warn" or "block", "origin": "readme", "confidence": 0.8, "evidence"?: "…", "confirmed": false}`.
  Every field can be missing. A missing `origin` counts as `manual`, that is, entered by the user, so do
  write `"readme"`.
- Invalid: ignored, or logged.

### Strategies of your own

These carry out a step under a name declared in `strategies.toml`; [Level 3](#level-3-a-module-of-your-own)
shows how the files belong together. Each request has `strategy`, that name, so one plugin can have several.
`resolve_launch` is [above](#resolve_launch).

#### `resolve_placement`

*Where do things go?* Asked for the settings of `placement.toml`, not for single files.

- Request: `strategy`, `placement`: an object with `destinations`, `overlay_folders`, `root_aliases`,
  `root_phrases`, `game_directories`, `readme_asset_folders`, `readme_targets`, `readme_archive_targets`,
  `keep_unknown_folders`, `preserve_source_trees`, `runtime_providers`, `runtime_requirements`,
  `loader_destination`, `apply_order`, `destination_aliases`, `readme_target_roles`.
- Answer: an object with those of the fields that shall be different. `{}` keeps all of them. A field is
  replaced as a whole.
- Three names differ from the file: `overlay_folders` is `[overlay] folders`, `destination_aliases` is
  `[aliases]`, `readme_target_roles` is `[readme_roles]`.
- Invalid: what `placement.toml` could not say either. Stops.

#### `resolve_deployment`

*How is this file put in place?* Asked for every file of a run.

- Request: `strategy`, `mod_id`, `source`, `target`.
- Answer: `{"action": "copy"}`, `"link"`, `"skip"`, or
  `{"action": "archive-replace", "archive": "Content/world.skypak", "entry": "sky.dds", "payload"?: "…"}`.
  The last one puts the file into an archive of the game, in place of the entry with that name or as a new
  one. `payload` is the file of the mod to take, `source` if missing. It needs a plugin with
  [`archive_format`](#archive_format) for archives with that ending.
- Invalid: no action or an unknown one, an archive outside the game or one that a run may not touch. Stops.

#### `resolve_conflicts`

*Who wins?* Asked once for a profile, when two of its mods have the same file.

- Request: `strategy`, `conflicts`: `[{target, providers: […], winner, winner_override?, decided_by?, protected?, documentation?, mergeable}]`.
  `providers` are mod ids, `winner` is the one that the order of the mods gives.
- Answer: `{"decisions": [{"target": "…", "winner"?: "…", "mergeable"?: true}]}`. Files you leave out stay
  as they are. A choice the user made counts for more than yours.
- Invalid: no list, a target that was not asked about or comes twice, a winner that is not among the
  providers. Stops.

#### `resolve_load_order`

*In which order?*

- Request: `strategy`, `entries`: `[{id, load_order, config}]`.
- Answer: `{"order": ["first-mod", "second-mod"]}`, every id exactly once. Later mods win.
- Invalid: an id missing, unknown or twice. Stops.

#### `resolve_bootstrap`

*Is the game ready for mods?*

- Request: `strategy`.
- Answer: `{"checks": [{"id", "label", "path", "required", "present", "ok", "detail"}]}`. All seven are
  needed: `required`, `present` and `ok` true or false, the others strings. Each id once.
- Invalid: shown as one failed check, `package-bootstrap-strategy`.

#### `resolve_saves`

*Which files are saves?* One operation with four questions, told apart by `action`.

| `action` | Further fields | Answer |
|---|---|---|
| `matches_name` | `name` | `{"matches": true, "slot": 3}`; `slot` can be null |
| `scan` | – | `{"saves": [{"path": "slot3.skysave", "slot": 3}]}` |
| `snapshot_candidates` | – | `{"paths": ["slot3.skysave", "profile.dat"]}`, all files to keep together |
| `discover_root` | `candidates`: `[{path, exists, save_count}]` | `{"root": "…"}`, one of the paths offered, which has to exist |

For `scan` and `snapshot_candidates` the save folder is open, and paths are relative to it. For
`discover_root` the first candidate that exists is open, and the candidates are full paths. Invalid: a path
that is empty, leaves the folder or is no file. Stops.

### Conflicts

#### `analyze_conflict`

*Is there more to say about these conflicts?*

- Request: `conflicts`, as in [`resolve_conflicts`](#resolve_conflicts).
- Answer: `{"warnings": ["…"]}`, sentences for the user.
- Invalid: logged.

#### `semantic_merge`

*Can these versions of one file be put together?* Asked when several mods bring the same file.

- Request: `target`, `winner`, `providers`: `[{mod_id, role, bytes, content_hex}]` in load order. `role` is
  `winner` or `loser`, `bytes` the size.
- Answer: `{"merged": true, "content_hex": "…", "notes"?: ["…"]}`, or `{"merged": false}`.
- Limits: a version may have 2 MiB, the result 8 MiB. The result may not begin with `MZ`, that is, be a
  Windows program.
- Invalid: no `merged`, a result over the limits. Stops. When two plugins merge the same file differently,
  that is an error too.

### Saves

`save-layout.toml` is enough for most formats, with a codec if the save is encrypted. These operations are
for what it cannot describe.

#### `save_metadata`

*What does the save say about itself?* The folder of the save is open.

- Request: `action`, `path` (relative to that folder), `file` (the full path, to show), `file_name`.
- `inspect_save_metadata` answers
  `{"metadata": {"slot"?, "name"?, "money"?, "missions"?, "checksum_ok": true}}` or `{"metadata": null}`.
- `inspect_save_file` answers `{"file", "slot"?, "bytes", "checksum_ok", "block_markers", "version", "save_name"?, "money"?, "mission_count"?, "on_mission_address"?, "confidence": ["…"]}`.
- `{"error": "…"}` refuses the file.

#### `save_recency`

*Which save is the newest?* It is asked two things, told apart by `path`.

- With `name` alone: is this the name of a save? Answer: `{"is_save_name": true}`.
- With `name` and `path`, and the save's folder open: `{"key": [12, 5]}` or null. The larger key is the
  newer save; the first number counts most. Asked only when several saves were written within a few seconds
  of each other, as a cloud client or a restore does; when every one of them has a key, the key decides.
- Invalid: logged.

#### `save_codec`

*Read and change a save that a layout cannot describe.* All bytes travel as `…_hex`, and `{"error": "…"}`
refuses. The `action` is one of these:

| `action` | Further fields | Answer |
|---|---|---|
| `parse_save` | `bytes_hex` | `{"blocks": [{"number", "name", "payload_offset", "length", "gap_after"?: […]}], "notes": […], "checksum_ok"}`. Blocks have to lie inside the save. |
| `verify_bytes` | `bytes_hex` | `{"checksum_ok", "notes": […]}` |
| `list_fields` | `bytes_hex` | `{"fields": "…"}`, a text with one line for every value that has a name: `address`, `block`, `offset`, `kind` and `text_len` with a tab between them. `kind` is one of `U8`, `U16`, `U32`, `I32`, `F32`, `Bool`, `Text`. The program reads the values from the save itself. |
| `resolve` | `bytes_hex`, `address` | One such field: `{"address", "block", "offset", "kind", "text_len"}`. |
| `apply_edits` | `bytes_hex`, `edits`: `[[address, value], …]` | `{"bytes_hex", "changes": [{"address", "old", "new"}]}`. The host then asks `verify_bytes` and refuses a wrong checksum. |
| `preset_list` | – | `{"presets": [{"name", "description"}]}` |
| `preset_edits` | `bytes_hex`, `name` | `{"edits": [[address, value], …]}` |
| `copy_state` | `source_hex`, `target_hex`, `blocks`, `prefixes` | `{"bytes_hex", "copied": […], "notes": […]}` |
| `open_document` | `bytes_hex`, `label` | `{"name", "money"}` |
| `edit_document` | `bytes_hex`, `label`, and `name` or `money` | `{"bytes_hex", "name", "money"}` |
| `dump_save` | `bytes_hex` | An object of which every field can be missing. Its fields follow GTA San Andreas: `size`, `checksum_ok`, `stored_checksum`, `additive_checksum`, `padding_start`, `blocks`, `header`, `script`, `players`, `player_info`, `stats`, `tags`, `gang_wars`, `stunt_jumps`, `notes`. |

**A plugin for saves or archives is also asked about files of other games.** When the user names a file
and no game, the host goes through the packages with `save_codec`, `save_metadata`, `save_recency` and
`archive_format` and takes the one that knows the file. So refuse with `{"error": "…"}` whatever is not yours;
do not guess.

### Archives

An archive is a file of the game that holds other files. The plugin never writes one. It says how the new
archive is put together, and the host writes it.

A **segment** is one piece of the new archive: `source` bytes of the old one, `payload` bytes of the new
file, or `zero` bytes. `prefix_hex` is what comes before the first segment, for example a new table of
contents.

#### `archive_format`

*The format of the archives named in `archive_extensions`.* A deployment that puts a mod file into an archive
asks it, and so do the `asset` commands (`inspect`, `verify`, `extract`, `replace`, `remove`). The folder of the
archive is open. `root` and `path` in the request are full paths with `/`: take `root` off `path` to get
what the host functions accept. `{"error": "…"}` refuses.

| `action` | Further fields | Answer |
|---|---|---|
| `verify` | `root`, `path` | `{"valid": true, "problems": [], "entries": [{"name", "offset", "length", "packed"?}]}`. `packed` is true when the bytes in the archive are compressed or encrypted; such an entry is not extracted. |
| `plan_replace` | `root`, `path`, `edits`: `[{entry, payload_bytes, payload_head_hex}]` (the last one is the first 256 bytes of the new file) | `{"prefix_hex", "segments": […], "edits": [{"entry", "replaced"}]}`, with one entry in `edits` for each edit, in the same order |
| `plan_remove` | `root`, `path`, `entry` | `{"prefix_hex", "segments": […]}`: the archive without that entry. A format that needs all its entries refuses with `{"error": "…"}`. |

A segment is `{"kind": "source", "offset", "length"}`, `{"kind": "payload", "edit": 0, "offset", "length"}`
with the number of the edit, or `{"kind": "zero", "length"}`.

Invalid: `valid` false or any entry in `problems`; an entry with an empty name, a name that comes twice
(upper and lower case are the same) or a place outside the file; a segment outside its source; a result
larger than prefix, old archive and new files together plus 1 MiB and 64 KiB for each edit. Then the host
writes the file, asks `verify` about it, and compares every other entry with the old archive byte for byte.
The new entry may have zeros after its end.

### Diagnosis

#### `diagnose`

*What is wrong with this game?* Asked by `doctor`. The folder open is the one in `root`; all paths in the
request are full paths with `/`.

- Request: `root`, `game_root`, `inspected_root`, `install_root`, `active_profile`,
  `limits`: `{log_tail_bytes, control_file_bytes}`, `variants`: `[{executables, episodes}]`, `runtime_logs`,
  `adopt`: `{runtime_patch_names, runtime_patch_prefixes}`, `bootstrap_executables`,
  `infrastructure`: `[{label, relative, present, provider_files, requirement, from_settings, missing_severity, missing_title, runtime_kind}]`,
  `baseline`: `{changed, missing}` or null,
  `dependencies`: `[{id, name, found, optional, required_by, has_source}]`,
  `mods`: `[{id, name, targets}]`, `hints` (an object: file names joined by `|` = a sentence that names an
  imported mod with one of them),
  `runtimes`: `[{kind, name, capabilities, present, folder, config_file, library_names, folder_priorities?, script_inventory?}]`.
- Answer: `{"findings": […], "activated_profile"?: "…"}`. The second is the profile the game itself has
  active, one line of at most 256 characters, or null.

A **finding** is what `doctor` prints:

```json
{ "id": "skylark.shader-cache", "severity": "warning", "category": "game", "title": "The shader cache is damaged",
  "detail": "Skylark writes it again when the folder is empty.", "evidence": ["Content/Cache/shaders.bin"],
  "suggested_fix": "Delete Content/Cache." }
```

`id`, `severity` (`info`, `warning` or `error`), `category`, `title` and `detail` are needed. `evidence`,
`suppressed`, `suggested_fix` and `fact` can be missing. `id`, `category` and `title` are one line that is not empty;
`id` and `category` have at most 512 characters, any text at most 32,768.

An `info` that only states how the game is set up, where nothing is to be done, gets a `fact`: a label and a value of
one line each, as `"fact": { "label": "Program", "value": "Skylark.exe" }`. The Health page lists the facts in one
small table. An `info` without one stands among the notes, which somebody is meant to read.

At most 2048 findings, and at most 4096 lines of evidence. **One bad finding makes the whole answer invalid.** The user then sees a single
warning that the check failed.

### Tool operations

These four belong to a tool that several games share, not to one game. The host asks whichever loaded
package has the operation. If two packages have it with different plugins, none is asked. You need them only
if your package replaces the support for such a tool; for a new game leave them out.

Paths in the requests are full paths with `/`. `{"error": "…"}` refuses.

#### `special_k`

*Special K*, a tool that changes how games draw. An instance is
`{instance_id, root, manifest_name, common_folder}`.

| `action` | Further fields | Answer |
|---|---|---|
| `roots` | `program_files` or null | `{"roots": […]}`, where the tool may be installed |
| `status` | `special_k_root`, `instances` | `{"root", "blacklist_entries", "whitelist_entries", "profile_games": […], "instances": [{"instance_id", "root", "profile"?, "crash_log"?, "blacklist_matches": […], "whitelist_matches": […]}]}` |
| `logs` | `special_k_root`, `instances` | A list: `[{"instance_id", "profile", "log_folder", "files": [{"name", "bytes", "modified_unix"}], "crash_tail": […]}]` |
| `render_status`, `render_logs` | `status`; `games` | `{"text"}` |
| `injected_log` | `special_k_root`, `instances`, `launched_unix` | `{"log"}`, a path or null |

#### `tool_package`

The format behind a [`tool-package.toml`](#tool-packagetoml). The host reads and writes the files; the module
only sees and answers texts.

| `action` | What is asked | Answer |
|---|---|---|
| `read` | `manifest`: the text of the manifest | `{"name"?, "version"?, "author"?, "targets": [{"archive", "destination", "source"}]}`. `archive` is empty for a file outside an archive. |
| `write` | `target`, `game_name`, `archive`, `destination`, `additions`: `[{"source", "destination"}]` | `{"files": [{"name", "text"}]}`, with the manifest among them |

#### `loader_config`

*The settings file of Mod Loader for the GTA games.* Requests whose answer can depend on
what the package declares also have `loader`:
`{default_priority, priority_limit, default_profile, managed_prefix}`, from `[runtime.priorities]` and
`[runtime.profiles]` in [`infrastructure.toml`](#infrastructuretoml); the last two can be null. A failure or an
answer of the wrong form falls back to what the package says there.

| `action` | Further fields | Answer |
|---|---|---|
| `active_profile` | `text` | `{"profile"}` |
| `priority_limit` | `text` | `{"limit"}` |
| `set_profile` | `text`, `profile` | `{"text"}` |
| `ini_sections` | `text` | `{"sections": [{"name", "entries": [[key, value], …]}]}` |
| `parse_log` | `text` | `{"summary": {"version"?, "errors": […], "warnings": […], "truncated"}}` |
| `managed_profile_name` | `profile` | `{"name"}`, which has to begin with `managed_prefix` |
| `load_rules` | `text`, `profile`, `as_parent`, `folders` | `{"excluding", "skipped": […], "ignoring_entries": […], "ignore_files": […], "exclusion_setting", "include_section", "ignore_section"}`: which of the folders the loader skips, and the settings and sections behind it, as the config spells them. With `as_parent`, for a profile that inherits this one and gives every folder a priority of its own |
| `render_managed_profile` | `existing` or null, `profile`, `parent`, `limit`, `folder_priorities`, `ignore_folders`, `ignore_files` | `{"rendered"}` |
| `render_priority_ini` | `existing` or null, `profile`, `limit`, `folder_priorities` | `{"rendered"}` |
| `parse_priorities`, `parse_priorities_for` | `text`; also `profile` for the second | `{"priorities": {"default", "by_folder": {…}}}` |
| `sandbox_virtual_asset` | `target`, `loader_words`, `archive_extensions`, `streamed_extensions` | `{"asset"}` |
| `is_reserved_sandbox` | `folder` | `{"reserved"}` |
| `prune_stale_profiles` | `text`, `live_managed_profiles` | `{"removed_profiles": […], "reset_active_profile", "rendered"?}` |

#### `script_runtime`

*CLEO*, a script library for the GTA games. Asked for a runtime with the capability `script-inventory`.
Every request has `layout`, an object with full paths (`game_root`, `folder`, `plugins`, `modules`, `text`,
`saves`, `config_file`, `opcode_database`, `log`), with `asi_names` and `script_extensions`, and with
`blacklisted_plugins`, `bundled_plugins`, `config_highlights`, `script_version_labels` and
`script_version_default` of `[[runtime]]` in [`infrastructure.toml`](#infrastructuretoml). For each generation
it has `<id>_markers`, `<id>_plugin_prefix` and `<id>_plugin_extension`. A failure counts as "nothing found".

| `action` | Further fields | Answer |
|---|---|---|
| `detect` | – | `{"runtime"}`: `absent`, the id of a generation, or `present` if the generation is not known. |
| `legacy` | – | `{"legacy"}`, true or false: whether the `legacy` generation should be assumed. |
| `diagnostics` | – | `{"diagnostics": {"blacklisted_plugins": […], "fxt_conflicts": [{"key", "files": […]}], "script_issues": [{"script", "missing_plugins": […], "capabilities": […]}]}}` |

#### `game_doctors`

*Checks of `doctor` that are not about one game.* The answer is `{"findings": […]}`, as for
[`diagnose`](#diagnose).

| `action` | Further fields |
|---|---|
| `steam_integration` | `library`, `app_id`, `name`, `root_value`, `state_flags` |
| `special_k_integration` | `special_k_root`, `instances`: `[{root, profile, crash_log, blacklist_matches}]` |
| `special_k_local` | `environment_root`, `proxy` |
| `game_version` | `display`, `variant`, `build_id`, `evidence`, `changed`, `previous_display`, `incompatible_mods`: `[{id, reason, evidence, block}]` |

## 7. Checking a package and giving it away

Three commands work on a package as a whole. Each takes the package as a folder or as a zip file.

```powershell
sa-mod-manager packages validate D:\my-packages\skylark
sa-mod-manager packages install skylark.zip --dry-run
sa-mod-manager packages install skylark.zip
sa-mod-manager packages install skylark.zip --replace
sa-mod-manager packages remove skylark --dry-run
sa-mod-manager packages remove skylark
```

- `packages validate <folder|zip>` checks a package without installing it.
- `packages install <folder|zip>` installs it for this user. `--replace` allows it to take the place of an
  installed package with the same id. `--dry-run` only shows what would happen.
- `packages remove <id>` removes an installed package. `--dry-run` only shows what would happen.

Before you give a package away:

1. Run `packages validate`, and look at `packages` with yours installed. No other package may be refused
   because of it; see [Conflicts between packages](#conflicts-between-packages).
2. Go through [Trying it out](#trying-it-out) with a copy of the game: find the game, import a mod, look at
   the plan, start the game, and see that the folder is as before when it ends.
3. Try mods that are built differently: with a readme beside the content, with a folder around everything,
   and with nothing but the content folder.
4. With `save-layout.toml`, run `saves layout` and `progress` on several real saves. Mistakes in those files
   do not show when the package is loaded.
5. Leave out what is not yours to give: no files, pictures, coordinates or keys out of the game, and no
   saves.
6. Raise `version`, so that other packages can ask for the new one.

Zip the package folder itself, or give the folder away as it is.
