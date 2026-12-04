# Stress test: real mods as design input

Goal: import every installed mod for every supported game into a stress-test
profile, read each package's readme/metadata/docs, and turn the recurring
requirements into **generalized** manager capabilities. No per-mod hardcoding:
a fix is only kept when it is a rule about package structure, file classes or
readme phrasing that any package could exercise.

Working state: San Andreas install
`F:/SteamLibrary/steamapps/common/Grand Theft Auto San Andreas`, profile
`stress-test` (46 imported mods from `E:/Mods/GTa Sa` and earlier sessions).
The profile is a test fixture; restore the real profile with
`profile-use save-july-2026` when the run ends.

## Method

1. Inventory the archives on disk (`E:/Mods/<game>` and earlier download
   folders) and compare with `mod list`.
2. Import each package into the stress profile, collecting readmes and
   metadata.
3. For every genuinely new package construct, inspect the generated
   `install_roots`, then `dry-install` the package so the plan (not just the
   config) can be judged against the extracted tree.
4. Generalize the finding, add a regression test, and re-import the affected
   packages with `--refresh-roots`.
5. Record anything that needs real play testing or external tools instead of
   guessing.

## Batches

| Batch | Packages | Outcome |
|---|---|---|
| 1 | SA Essentials Pack, Open Limit Adjuster, Improved Streaming, SkyGfx Extended, Prop Vehicles, Missing Lampposts Fix, Silent's ASI Loader, Mod Loader 0.3.7 | 8 imported; `SAv2tov1.rar` refused as an installer payload |
| 2 | Re-import of the five affected packages with `--refresh-roots` after the fixes below | roots deduplicated and re-routed |
| 3 | Ethmods Graphics Preset, Real Weapon Sounds Sekiro, Loadscreens 4K, Mobile Font (PT-BR), ENB Series 0.430 | imported; variant folders became option groups (see F7) |
| 4 | GTA IV: NoCursorEscape, Sprint In Interiors, Bullet Penetration, Beaten & Bruised, Improved Animations, LibertyTweaks, Responsive Plus, ExtraOptions, map/radar, Hi-Res Misc, Trilogy HD Protagonists, Allagga, Radio Restorer, Realistic Handling & Physics | 14 in the GTA IV `stress-test` profile; overlay routing and alternative-folder detection fixed (F10, F11) |
| 5 | GTA V: WeaponLimitsAdjuster, HeapAdjuster, ExtendedCameraSettings, ResourceAdjuster, PackfileLimitAdjuster, MenyooSP, ScriptHookV, Lively World Expansion, ReShade GI preset, one add-on car | 10 in the GTA V `stress-test` profile; option-segment, folder-preservation, runtime-file guard and .oiv manual fixes (F13) |
| 6 | Saints Row 2: No-Intro fix, Gentlemen of the Row, FullModPack, Female Nude standalone (Resolution Fix refused as an installer) | 4 in the SR2 `stress-test` profile; readme path containment, nested alternatives and unrecognised-payload safety net (F14) |
| 7 | Saints Row 3: Female Nude, 100 Percent Save; SA `GTASAsf.zip` and GTA IV `IVSAVEGAMES.rar` save packages | save/user-data packages no longer install into the game root; archive listing header no longer counted as an entry (F15) |
| 8 | GTA V: More Gore 3.1.4.1 (`Readme.rtf` only), Ferrari Enzo add-on (`enzo02/dlc.rpf`), RER 1.2 (two nested `.oiv` + `pedhealth.meta`); RBFX 1.7 and RHS 1.1 bare `.oiv` packages | 3 imported into the GTA V `stress-test` profile (all payloads manual); bare `.oiv` import refused. RTF readme extraction and uncovered-payload naming fixed (F16, F17); dlclist and `.oiv` message recorded (F18, F19) |
| 9 | GTA V cars: Pagani Huayra BC (`[Add-On]`/`[Replace]`), Mercedes 300SL Gullwing (`Add-on`/`Replace` under a wrapper), Ford GT (`ADD-ON`/`REPLACE` under a wrapper + `INSTRUCTION.txt`) | 3 imported into the GTA V `stress-test` profile. Add-on/replace choices detected at any depth, documentation filtered from payload naming, and `dlcpacks/<name>/dlc.rpf` gives the registration guidance (F20-F22) |
| 10 | GTA V cars: Lamborghini Veneno (wrapper + single `.oiv`); `465626-LINK.zip` (a `.txt` link placeholder) | Veneno imported (nested `.oiv` is a manual OpenIV package). LINK.zip surveyed: it parses as an empty package, which the import now refuses (F23) |
| 11 | GTA V sounds: `RSE5.3_Full` (two `.oiv` variants, four `Fivem Files/*.rpf`, a readme table describing each) | Imported into the GTA V `stress-test` profile: 6 manual steps, each now carrying its readme description as evidence (F24) |
| 12 | GTA V car: `df3b5a-765ltv2` (`765ltv2/FiveM/…` server stream assets, `765ltv2/SP/dlc.rpf`, `765ltv2/SP - OIV/765lt.oiv`, `template.rar`) | Imported into the GTA V `stress-test` profile. FiveM, SP and SP-OIV are one mutually exclusive install-mode choice (F27) |
| 13 | GTA IV: `enbseries_gta4_v0163` (`Injector version/`, `Wrapper version/`), `stutter and low fps fix DXVK 2.3` (proxy DLL wrapper), `ZolikaPatch_v7.65` (`ZolikaPatch.asi` + `.ini`, bundled `PlayGTAIV.exe`) | 3 imported into the GTA IV `stress-test` profile. A config beside its plugin now follows it (F29); wrapper/injector and architecture folders recorded as the next option-family gap (F30) |
| 14 | GTA IV: `Fusion Fix-234`, `Rivers of blood v 4.3`, `iCEnhancer 3.0 Natural`; `_2026-pack` multi-volume `Installation.through.Fusion.Overloader.part1–3.rar` | 3 imported into the GTA IV `stress-test` profile (OpenIV `.img`/`.wtd` and `.oiv` manual steps). Later volumes are refused with guidance (F31); readme evidence no longer matches generic prose (F32). The 2.3 GB multi-volume set was integrity-tested (`7z t`: 51 files) but not imported — size |
| 15 | GTA IV: `_2026-pack/Console.HUD.zip` (`update/common/data/hud.dat` + `update/TBoGT/common/data/hud.dat`), `Console.Peds.zip`, `SupremacyArms` (`.asi`-less payload with `Sounds/WEAPONS`, `Sounds/EXPLOSIONS`, `WeaponInfo.xml`) | 3 imported into the GTA IV `stress-test` profile. Base+episode overlay trees are cumulative, not choices (F33); extensionless file names are no longer readme evidence (F34) |
| 16 | SA: password-protected `SA_-_MixSets_…zip`, `SA DirectX 2.0-Final` (`MTA`/`SAMP`/`Single Player` × quality tiers), `Atmosphere Interface Pack` (CLEO script + author-suffixed config), `Proper Vehicles Retex v2.1 2K` | 4 imported into the SA `stress-test` profile. Password route verified on the real archive; quality tiers are one choice (F35); a script's suffixed config follows it (F36); option contents collapse to one manual step per tier (F37) |
| 17 | SA: `RagDollPhysics` (`.asi` + matching `.ini`), `remastered-cj-insanity` (wrapper + ModLoader tree), `RealVehiclesSoundsII` (`to modloader/…` phrase + `to SA folder/gta_sa.exe`) | 3 imported into the SA `stress-test` profile. A phrased ModLoader folder is recognized (F38); audio/raw-texture payloads count as content so a bundled game exe no longer makes the package look like an installer (F39) |
| 18 | SA: `HD Ten Green Bottles` (`Mobile/HD Version`, `Mobile/SD Version`), `90s Atmosphere Weapons Pack Reborn` (ships `desktop.ini`), `Willowfield Retextured` (conditional folder named as a sentence), `HD CJ` | 4 imported into the SA `stress-test` profile. HD/SD are one choice (F40); filesystem metadata is never payload (F41); the conditional-folder class recorded (F42) |
| 19 | GTA IV `_2026-pack` remainder: `Console.Anims`, `Console.Clothing`, `Console.Fences`, `Console.Loading.Screens`, `Console.TBoGT.Hud.Colors`, `Console.Vegetation` | 6 imported into the GTA IV `stress-test` profile with no new findings. The episode-only package (`update/TBoGT/common` alone) routes as a normal ModLoader root — the F33 cumulative-variant rule holds on real data; remaining manual steps are `.wad`/texture OpenIV content |
| 20 | GTA IV leftovers: `simple_enb`, `Excellent ENB`, two `FusionFix` variants (512/regular); `Radio Restoration` (1 GB) analyzed; `IVDowngrader` (tool) surveyed | 4 imported into the GTA IV `stress-test` profile (ENB configs and FusionFix `.img`/`.wtd` are manual OpenIV steps). Radio Restoration is the standalone `IVCERadioRestoration.exe` tool with its `Resources/` data (including a bundled `7za.exe`), refused by the standalone-tool gate (F44), not by size. IVDowngrader exposes a tool-package misroute (F44) |
| 21 | GTA V gameplay: `DriveV 7.0` (folder: `Install.oiv` + `Uninstall.oiv`, a FiveM resource, `Optional Traffic Edits` whose `Uninstall/` holds the game's original files), `Realistic Weapon Play` (`R.W.P..oiv` + `Uninstaller.oiv`) | 2 imported and added to the GTA V `stress-test` profile (21 mods). Both `.oiv` installers had been swallowed as readmes because their names contain "install" (F46); uninstall artifacts were listed as install steps (F47) |
| 22 | GTA V util: `AddonSpawner 1.5.4` (root `.asi` + data folder), `GTAV Config v30` (version × traffic-multiplier `gameconfig.xml` trees under `Old Versions/`), `fwBoxStreamerVariable/DecalsLimit patch` (`.asi` + `.toml`) | 3 imported and added to the GTA V `stress-test` profile (24 mods). A plugin's `.toml` config now follows it like `.ini` (F48); "main GTA V folder" wording is the game root, so AddonSpawner's data folder is planned instead of left manual (F49); the import summary stopped counting steps the plan installs. GTAV Config's multiplier tree became structured choices and its old/backup trees became reference material (F50, partly fixed); stale analysis notes on re-import are fixed (F51) |
| 23 | GTA V graphics/util: `NaturalVision+Evolve...zip` (7.1 GB: two-part `.oiv` installer, `Optional Add-Ons/<numbered name>/INSTALL/UNINSTALL .oiv` pairs, nested trash-density choices), `300_openiv.zip` / `OpenIVSetup_offline.rar` / bare `ovisetup.exe` (OpenIV tools); `HeapAdjuster-ini` already imported (batch 5) | NaturalVision analyzed only (size); its Deflate64 zip was unreadable by the native reader, now listed and extracted through the 7-Zip fallback (F52). Tool packages are refused with guidance (installer payload for archives, generic unsupported type for a bare `.exe`) |
| 24 | GTA V graphics (`D:/GTA 5/Graphics`): `V Remastered World 2.0b` (`mods/update/x64/dlcpacks/vremastered/dlc.rpf`), `Sparky's Traffic Overhaul V1.8.1` (Realism and Variety `.oiv`, readme says pick one), `INTER 'QuantV' 2023 ReShade Presets + ENB Settings`, `INTER 'RESHADE PRESETS PACK' 2023` (four named presets, one with a no-letterbox optional), `E.R.O 1.9.4` (`Old ver. 1.9.3/` beside the current `.oiv`), `INTER_Preset_for_Extended_Camera_Settings` (`CameraPresets.xml` + `ExtendedCameraSettings.ini` at the game root) | 6 imported and added to the GTA V `stress-test` profile (30 mods). E.R.O's abbreviated `Old ver. 1.9.3/` was still offered as a step; superseded-folder matching now understands `Old/Previous/Outdated ver` (F55). Sparky's two mutually exclusive `.oiv` files and the RSE pair from batch 11 share a remaining gap: sibling *files* that are alternatives are not grouped (F56, open). The add-on `dlc.rpf` guidance and preset option families behave as intended |
| 25 | GTA V graphics: `QuantV SinglePlayer 21-12-30` (23 steps; `optionals/` tree with ENB performance-quality presets and named visual presets), `Custom Muzzle Core Effects` (`Optional Extras`, readme notes the NVE core.ypt overwrite), `f94ec8-citylights1_3` (HPS/LED × Low/Medium LOD × Manual/OIV installer); GTA IV `Compatibility Files for EFLC Vehicle Addon Pack` (`Paste to your GTA IV directory/common/data/…`); SA `realistichnye-hd-jeffekty-nextgen` (outer zip whose only entry is an encrypted `txt.zip`) | 4 imported and added (GTA V profile 33 mods; the compatibility files moved to the GTA IV install after the first import went to the wrong install). The encrypted nested archive first aborted with "not supported", though the password route exists; the error now names `--password-file`/`--password-env` and a nested encrypted probe imports with the password (F57). Two open findings: instruction-named path prefixes are kept as source paths (F58) and CityLights' readme-prose choices — HPS vs LED, Manual install vs OIV installer — are not detected as families (F59) |
| 28 | GTA IV `_2026-pack`: `Installation.through.FusionOverloader.part1–3.rar` (2.3 GB multi-volume; part 1 imported with its siblings beside it) | Imported into the GTA IV `stress-test` profile (36 mods) after earlier batches declined it by size; extraction through 7-Zip's multi-volume handling is verified end to end (2.3 GB library). Routes four `update/…` trees as `direct-managed` roots plus six OpenIV `.img` steps (Various Fixes for IV/TLAD/TBoGT); its 51 update files share no names with the FusionFix/console overlays, so no new file conflicts, and no documentation ships with the pack. The 1 GB `Radio.Restoration.Mod` set turned out to be a standalone tool package (root `IVCERadioRestoration.exe` + `Resources/`, bundled `7za.exe`) and is refused with tool guidance (F44), not by size |
| 27 | GTA IV `_2026-pack` remainder: `GTAIV.EFLC.FusionFix-v5.1.2.zip` (208 MB, newer FusionFix beside three already-imported versions); `Modded Files/` identified as the extracted copy of the already imported Realistic Handling & Physics; multi-volume `Installation.through.FusionOverloader.part1–3` (2.3 GB) and `Radio.Restoration.Mod.23-05-2025` (1 GB) were deferred by size (the multi-volume set was imported in batch 28; Radio turned out to be a tool package, F44) | FusionFix 5.1.2 imported and added (GTA IV profile 35 mods): update trees, `d3d9.dll`/`dinput8.dll` bootstraps, plugins and five OpenIV/manual steps, with `vulkan.dll` conservatively a manual step. Three FusionFix versions together exposed a visibility gap: their external-tool steps name the same four `.img` paths and `vulkan.dll`, but nothing reported it; `conflicts` and preflight now list shared external-tool step paths (F61) |
| 26 | SA large packages (`E:/Mods/GTa Sa`): `1637333951_Jefferson and Idlewood Retextured` (501 MB, two nested ModLoader loader folders), `Proper_Fixes` (527 MB, `(optionals)` conditional tree, plain and RoSA variants, four replacement `.img`s); preflight of the 64-mod SA stress profile afterwards | Both imported and added; no new structural findings. Jefferson is one `modloader/100_…` root; Proper Fixes needs review (img-pack), lists 14 honest OpenIV/manual steps (four `.img` plus `.ide`/`.ipl`/`.col` merge files) and its conditional optionals. Preflight validated the conflict knowledge base on a real pairing: `rules/sa-compat.json` fired "Storyline Improvement and Proper Fixes both replace the mission script; do not enable both" for the newly added mod alongside Storyline, and the review/runtime-layer warnings were accurate |
| — | Saints Row 2/3 archive folders (`E:/Mods/sr2`, `E:/Mods/sr3`) | Fully imported: 4 SR2 mods in the SR2 stress profile; SR3 Female Nude + 100% Save in the legacy SR3 stress profile (G: install). No archives remain |

### GTA V car pool coverage

All 108 archives in `E:/Mods/Gta 5/Cars` were marker-scanned (zip listings via
Python, rar/7z via 7-Zip) for shapes distinct from the ones already imported:
nested `.oiv`, loose `.rpf`, a `mods/` game tree, `dlclist.xml`, FiveM splits.
The pool is overwhelmingly the add-on/replace shape already exercised by
batches 5 and 8–12: `<folder>/dlc.rpf` or an `.oiv` inside a wrapper, with
`[Add-On]`/`Replace` or `FiveM`/`SP` alternatives where both are shipped. No
car archive carries a `mods/` tree, and only a handful contain a `dlclist.xml`
file; the rest register their pack by hand as before.

Those remaining cars therefore add no new structure; importing one repeats
"manual OpenIV step + dlcpacks registration guidance" with different names.
They are not imported individually, and any of them can be imported on demand
without new findings. The distinct GTA V shapes (root ASI, `scripts/`,
`mods/`, `lml/`, overlay prefixes, nested `.oiv`, add-on DLC, FiveM/SP,
quality-less variants) are all covered by the batches above.

## Findings and fixes

### F1. Readme prose overrode the package's own layout

`SA_-_Essentials_Pack.zip` produced eight roots: four identical
`modloader -> CLEO`, two `modloader -> modloader` and a catch-all `. -> .`.
They came from generic readme sentences:

- "How to install CLEO mods: … can be installed in the CLEO folder or inside
  modloader." (four separate lines became four roots)
- "Can't be installed on ModLoader, as this mod needs to be loaded first."
  (a **negation** became a placement root)

Once any readme instruction passed the confidence threshold the plan was built
from readme operations *instead of* the package-derived operations, so the
real payload (CLEO plugins, ASIs, ModLoader runtime, loader DLLs) never
reached the plan.

Fixes, all general:

- Generic guidance (`how to install`, `como instalar`, `when installing a`,
  `ao instalar`, `can be installed in`, `prefer/prefira …`) is not an
  instruction at all.
- Negated placement (`can't/cannot/cant be installed`, `should not be
  installed`, Portuguese variants) is a `do-not-install` note, never a copy.
- A readme instruction is **layered onto** the package plan and reconciled by
  specificity: it confirms an existing root (evidence attached), is skipped
  when the package has a finer layout, refines and replaces a coarser
  catch-all root when it is more specific, and is skipped with a warning when
  it disagrees at the same level.
- Readme operations whose source has no package files are skipped.

### F2. Duplicate roots

Several detectors can land on one root. `mod.json` wrote one root per
operation, so `Prop Vehicles`/`Missing Lampposts` had four identical roots,
Mod Loader had eleven. `make_install_plan` now deduplicates operations by
(source, resolved target, kind) before anything else consumes them.

### F3. Mixed folders were collapsed into one destination

Candidates were merged by source root alone. A folder containing both CLEO
scripts (`.cs`) and CLEO text (`.fxt`) merged into a single candidate whose
kind depended on component precedence — both file classes ended up in
`CLEO/cleo_text`. Candidates are now keyed by source **and** destination and
record the files that produced them; when one source root yields different
destinations the planner emits per-file operations, so each file lands where
its component loads.

### F4. Overlay trees hidden under wrapper folders

`233008-prop-vehicles-project-gtasa/To copy to game folder/modloader/…` was
not recognised as ModLoader content because detection only checked the first
path segment; the planner copied the wrapper into `modloader/` (nested
`modloader/modloader`). Detection now finds a `modloader` segment at any depth
and installs from the mod folder beneath it. A nested `modloader.asi` is a
bootstrap candidate for that file, not for the wrapper.

### F5. Loader/proxy DLLs disappeared from the plan

Silent's ASI Loader shipped `vorbisFile.dll` and `vorbisHooked.dll`; neither
was a candidate, so the package imported as a stray `scripts/global.ini`
direct copy. A data-driven list of loader/proxy DLL names now produces
`bootstrap` candidates at the package root; the risk classifier uses the same
list (previously a `vorbis`/`dinput8.dll` substring check). Bootstrap roots
remain blocked from ordinary materialization.

### F6. Re-import could not adopt corrected routing

Root `target`/`kind` were always preserved from the previous import, so a
planner fix never reached an already-imported package. `mod.json` now records
`generated_roots` (the planner's snapshot). On re-import, a root that still
matches the snapshot is planner-owned and is corrected (reported as
“refreshed by the planner”); anything else is a hand edit and is kept.
`import --refresh-roots` adopts corrected routing everywhere, for files that
predate the snapshot.

### F7. Variant folders were installed cumulatively

Several packages ship the same payload several ways:

- `Mobile Font (PT-BR)`: `- 720p/`, `1080p +/`, `720p ~ 1080p/`, each with the
  same `Mobile Font Fixed/` tree.
- `Loadscreens 4K Definitive`: `Loadscreens 2K Definitive/` and
  `Loadscreens 4K Definitive/`, both targeting one ModLoader folder.
- `ENB Series`: `AsiVersion/` and `WrapperVersion/` (the readme says "or").

Every variant became its own root, so the same files were installed over each
other and the last one won silently. Sibling top-level folders whose names
differ only by a variant marker — a resolution (`720p`, `1080p`, `2K`, `4K`),
or a `version`/`edition`/`variant`/`preset`/`alternative` word — are now one
mutually exclusive family, recorded as option groups and skipped unless
explicitly included (`import --include <folder>`, the profile option list, or
`--all-options` when every option is genuinely wanted). Readme sentences that
name one variant inherit the same optionality, and package folders whose name
contains `extra` are optional as a whole.

`mod.json`'s `available_options` is analysis-owned again (it was preserved as
user-owned and kept stale values), while options added by hand are unioned
into the detected list.

### F8. Conflicts named files but not what changed

`conflicts` identified the target and winner, and `explain` the providers, but
not which settings a losing copy would have contributed. `explain --diff` now
resolves each provider's source file through the same target mapping the
content index uses and, for text/INI-like targets, reports the lines the
winner adds and the lines it overrides, with line numbers and file paths.
Comment-only differences are ignored so OpenAL/ENB-style config prose does not
bury the settings. Detection is extension-based and adapter-neutral; a binary
or oversized file reports `binary`/`too-large` and its source path.

The design for constraint-based load order, external tool integration (LOOT,
MO2, Fabric/Forge metadata) and a fine-grained patch layer is in
`docs/plans/conflicts-and-load-order.md`.

### F9. Load-order rules named folders, not imported mods

The SA catalog says “Proper Fixes above RoSA Project Evolved”, authored
against ModLoader folder names. On the stress profile the rule silently
matched nothing (`rosa project evolved` vs id `rosa_evolved_june`), so the
order violated it. A generic solver now matches a rule token against the mod
id, display name and every install root's source/target with `_`/`-`/`.`
normalized to spaces. The same profile now resolves the rule to the two real
mods, proposes RoSA at 30 and Proper Fixes at 31, and reports the constraint
as applied with its catalog rule id. `load-order --apply` writes the solved
order; cycles are refused with the participating mods named.

### F10. GTA IV game trees were hidden by wrapper folders and container names

`Bullet Penetration/Main Files/common`, `Responsive Plus/.../IV/common` and
`Trilogy HD/GTAIV/pc` were not recognised as game trees: overlay detection
only looked at the first path segment and treated `GTAIV/`, `IV/`, `EFLC/` as
folders to preserve. The plans wrote `Main Files/common` to `plugins/` and
`GTAIV/pc` to `GTAIV/pc` under the game root.

Overlay detection is now depth-any and distinguishes two classes of
segment, both declared by the adapter: **overlay folders** (`update`,
`common`, `pc`, `TLAD`, `TBoGT`, …) preserve the segment and everything after
it; **root aliases** (`GTAIV`, `IV`, `EFLC` for GTA IV; `GTAV`, `GTA V`,
`Grand Theft Auto V` for GTA V) are stripped because they name the install
itself. `Some Mod/Main Files/common` now lands in `common/`, `GTAIV/pc` in
`pc/`, `EFLC/TBoGT/common` in `TBoGT/common/`.

### F11. Complete alternative payloads installed over each other

`Bullet Penetration` ships `Main Files/`, `Minimal Edition/` and
`Other/Backups/` with the same file names; all three were installed into the
same targets. Structural detection now treats sibling top-level payload
folders that contain the same file names as alternatives: each becomes an
option group, none installs by default, and the choice appears in
`available_options`. Folder names the adapter reserves for game variants
(`IV`, `EFLC`, `TBoGT`, `TLAD` for GTA IV; `legacy`/`enhanced` for GTA V) are
excluded — those are cumulative parts of one install, not alternatives.
`option`/`options` folder names are also optional now (`Additional options`).

### F12. IMG-only packages imported as empty

IMG-pack mods (map/radar replacement, Hi-Res misc, LibertyTweaks, Improved
Animations, loose `Beaten & Bruised` assets) produced **no install
operations**: loose `.img`, `.wtd`, `.dat`, `.wad` payloads have no detector
and the manager cannot patch an IMG/RPF, so the real payload silently
disappeared from the plan.

Analysis now records **manual payloads**: uncovered files whose extension the
adapter says needs an external tool (GTA IV/V: `.img`/`.rpf` and archive-bound
assets → OpenIV; `.xdelta`/`.vcdiff` → a compatible patcher; Saints Row:
patches only, since `.vpp_pc` archives are copied directly). Each entry keeps
the package path, tool and reason in `mod.json`, `analyze`, `mod info` and a
preflight warning (`N manual step(s) with OpenIV`). Files a planned operation
does install are filtered out, so a readme-driven root is never double-listed.

### F13. GTA V batch: three planning bugs and a safety gap

- `ExtendedCameraSettings.asi` was classified as an **option**, not payload:
  optional-source detection matched the word `settings` anywhere in a path,
  including file names. It now matches whole path segments only (plus detected
  option groups). `ExtendedCameraSettings` installs to the game root again.
- An unrecognised top-level payload folder in GTA IV/V (`menyooStuff/`) was
  flattened into the game root. Adapters without a ModLoader overlay now keep
  the folder name under the game root, unless the source is a single file.
- `ScriptHookV`'s `bin/` root contains `dinput8.dll` and `ScriptHookV.dll`,
  but only the trainer ASI was a candidate, so the operation would have copied
  the runtime layer as ordinary content. A copy-time invariant now blocks any
  file whose name is a known loader/proxy DLL or game executable, whatever
  root it arrives through, journaling `blocked_bootstrap` and warning
  (defence in depth alongside bootstrap roots).
- Lively World Expansion ships nested `.oiv` packages; `.oiv` is now a manual
  payload (`OpenIV`), so the package no longer imports empty.
- ReShade presets (`Shaders/`, `Textures/`, a license) still have no detector
  and no manual rule: they remain an open case for the unrecognised-payload
  safety net.

### F14. Saints Row 2 batch: escaping readmes, nested choices, empty imports

- Gentlemen of the Row's readme produced an install root whose source was the
  **absolute path `E:/Mods/sr2`**. Readme- and manifest-derived sources are now
  validated with the same containment rule as targets (no drive letters, no
  `..`); unsafe instructions are skipped with a warning instead of becoming
  operations.
- The standalone texture mod shipped alternatives several folders deep
  (`Defualt/Nipple 1/Bush`, `…/Trimmed`, `Pale/…`). Alternative detection used
  only the top-level folder, so nothing there could be compared. It now marks
  the whole candidate source root, at any depth: the package imports with 24
  options and zero default roots instead of installing every combination over
  itself.
- `SR2No-IntroFix` contains only `videos/*.bik` and a readme: no candidate, no
  extension rule, so it imported empty. A safety net now names top-level
  payload paths for any package with **no candidates and no recognised manual
  artifacts** (`Shaders`, `Textures`, `videos`, …) with tool `manual placement`;
  paths covered by an accepted install root are filtered at import. The same
  change closes the ReShade preset case in the GTA V profile.
- `Resolution Fix` is correctly refused as an executable installer payload.

### F15. Save packages installed into the game root, and a phantom entry

- `GTASAsf.zip`, `SR3 100 Percent Save` and `IVSAVEGAMES` produced readme
  roots copying save files into the game. Saves and the user-profile files
  written beside them (`.set`, `CINFO.BIN`, `Adjustable.cfg`, `stream.ini`,
  Fastman92 config/log for SA) are now **user data**: every file in such a
  package is a manual payload (`game saves`) and any operation whose source
  contains a save and only user-data files is dropped with a warning. A
  copy-time guard also refuses save files from any root (journal
  `blocked_save`), so a readme or folder root can never write them into the
  game.
- The 7-Zip `-slt` header (which names the archive itself) was being counted
  as an archive entry. That is why the SR3 texture package showed a bogus
  `E:` manual payload and every archive listed one entry too many. Absolute
  paths are no longer entries; extraction already refused them.
- ~~SR3 Female Nude still imports through a readme root
  (`SR3_Female_Nude_V.2/Pubic Hair -> .`); its `.xtbl`/`.str2_pc` payload and
  the `Waxed` alternative are not yet modelled as structured roots.~~
  **Done (F45)**: adapters declare loose-override extensions (Saints Row:
  `.xtbl`/`.str2_pc`/`.asm_pc`/`.crc`), so the package imports as six game-root
  files plus `Pubic Hair`/`Waxed` option groups; the readme root reconciles
  away rather than duplicating.

### F16. RTF and HTML readmes were read as raw markup

`E:/Mods/Gta 5/Graphics/665874-More Gore V3.1.4.1.zip` ships only
`Readme.rtf`. The readme was collected (name matches), but
`read_package_text_file` returned RTF control words
(`{\rtf1\ansi{\fonttbl…`), so context hints, instructions and the
injectable-table check analysed markup, not prose.

Fix (parsing layer, any package/game): `parsing/documents.rs` converts
documentation to plain text before readme analysis — `.rtf` drops control
words and skips `fonttbl`/`colortbl`/`stylesheet`/`info`/`pict`/`\*`
destinations, maps `\par`/`\line` to newlines, `\tab`/`\cell`, typographic
quote words, and decodes `\'hh` as Latin-1; `.html`/`.htm` drops tags,
`script`/`style` bodies and common entities; other extensions pass through
unchanged. Unit tests cover RTF, HTML and plain text. More Gore's readme is a
configuration guide with no placement sentence, so its `.dll` correctly stays
a `manual placement` payload.

### F17. Uncovered payloads vanished beside manual artifacts

`E:/Mods/Gta 5/Graphics/23a564-RER 1.2.zip` ships two `.oiv` files (manual
OpenIV payloads) plus `pedhealth.meta`. Its readme says: "If you have issues
with peds living for too long install pedhealth.meta into: mods/common.rpf/data
or mods/update/update.rpf/common/data". Because the package already had manual
payloads, `synthesize_unrecognized_payloads` returned nothing and the meta
silently disappeared from the plan.

Fix: the safety net now always runs against the full plan. A file inside a
top-level the plan already handles is named individually; any other uncovered
top-level is named once; documentation names are filtered and already-planned
files are excluded. `mod info 23a564-rer_1.2` now reports three manual steps,
including `pedhealth.meta [manual placement]`. Unit tests cover the
no-plan, partially-planned and uncovered-beside-manual cases.

### F18. Add-on DLC cars need a `dlclist.xml` entry inside an RPF (fixed)

`E:/Mods/Gta 5/Cars/05c1cc-2002 Ferrari Enzo.zip` reports `enzo02/dlc.rpf` as
a manual OpenIV step (correct; the manager does not edit archives). The
add-on also needs `<item>dlcpacks:/enzo02/</item>` in `dlclist.xml`, which
lives inside `update.rpf`/`update/update.rpf`. The package's own readme has no
installation section, so this cannot be read from its documentation.

The layout is a format convention, not a per-mod fact: GTA V add-on content
ships as `<folder>/dlc.rpf`. The adapter now recognizes that shape in
`collect_manual_payloads` and attaches the registration guidance to the
archive's manual step — copy the folder under `mods/update/x64/dlcpacks/` (or
insert the archive) and add the `dlcpacks:/<folder>/` item to `dlclist.xml`.
Verified on the real package (`mod info 05c1cc-2002_ferrari_enzo`); a loose
`dlc.rpf` without a folder keeps the generic OpenIV reason. Unit test covers
both. It remains a manual step, not a profile patch: the target is archive
content.

### F19. Bare `.oiv` packages are refused without OpenIV wording (fixed)

`RBFX 1.7.oiv` and `RHS_1.1.oiv` directly on disk were refused with
`unsupported package type; expected folder, .zip, .7z, .rar, or .wrap`. The
refusal is right, but nested `.oiv` was already recognized as an OpenIV
package; the package-kind gate now names the external tool for known
containers (`.oiv`, `.rpf`, `.img` → OpenIV; `.vpp_pc` → the game's packfile
tools) instead of calling them unsupported. Real packages now report e.g.
"`RBFX 1.7.oiv` is a .oiv package: an OpenIV package is applied inside
OpenIV…; import it with OpenIV on the game install instead". The install
discovery error also stopped omitting GTA V from its list of supported
executables. Covered by a unit test (`external_container`) and a CLI smoke
test (bare `.oiv` import refuses with OpenIV guidance).

### F20. Add-on and replace payloads were not treated as a choice

`E:/Mods/Gta 5/Cars/844709-2016 Pagani Huayra BC [Aero Flaps].rar` ships
`[Add-On]/` and `[Replace]/`; the 300SL and Ford GT packages ship `Add-on` /
`Replace` and `ADD-ON` / `REPLACE` one level under a wrapper folder. These are
mutually exclusive distributions (one adds a dlc pack, the other overwrites
vanilla assets), but no option group was detected, so nothing told the user to
pick one.

Fix: the variant-folder marker vocabulary gained the add-on/replace
distribution modes (`[Add-On]`, `Add-on`, `ADD-ON`, `Replace`, `Replacement`
map to one `install-mode` family), and sibling comparison now runs at **any
depth under a shared parent** rather than only at the archive top level, so
choices inside a wrapper folder are found. Verified on all three packages;
unit tests cover the top-level and wrapped shapes.

### F21. Documentation inside a planned top-level became manual payloads

When the uncovered-payload safety net names a file precisely (because its
top-level is already part of the plan), it filtered documentation only by the
top-level folder name. `[Add-On]/ENG Readme.txt`, `Template.png`, and `.url`
files were therefore reported as `manual placement` payloads. The filter now
checks the file's own name as well; the same three packages dropped from
14/19/10 manual steps to 10/15/5 with no real payload lost.

### F22. Registering an add-on pack missed prefixed `dlcpacks` layouts

The F18 rule only recognized `<folder>/dlc.rpf` at the package root, so
`[Add-On]/update/x64/dlcpacks/bc/dlc.rpf` and
`.../Add-on/x64/dlcpacks/300sl/dlc.rpf` fell back to the generic OpenIV reason.
The adapter now reads the dlc pack name from a `dlcpacks/<name>/dlc.rpf`
suffix as well (and still from a bare `<folder>/dlc.rpf`), so Huayra reports
folder `bc` and the 300SL reports `300sl` with the `dlclist.xml` entry. A
generic `Files/dlc.rpf` names no pack and deliberately keeps the generic
reason instead of inventing one.

### F23. Documentation-only packages imported as empty mods

`E:/Mods/Gta 5/Cars/465626-LINK.zip` contains a single `LINK.txt` whose whole
content is a download URL. Analysis correctly found no candidates and no
manual payloads (the text is documentation), but `import` still created a
library entry and a mod config with no roots — an empty mod that hides the
fact that the real payload was never downloaded.

Fix: `import` refuses a package with no install candidates, no manual
payloads and no option groups, naming the file count and telling the user to
download the real package or import the extracted folder. The guard is
structural (any documentation-only package, any game); a package whose only
content is inside detected option groups is still importable. Covered by a
CLI smoke test (a link-only zip is refused and no library entry appears) and
verified on the real `LINK.zip`.

### F24. A readme describing each payload was not attached to it

`E:/Mods/Gta 5/Sounds/e951f0-RSE5.3_Full.rar` ships two `.oiv` variants and a
`Fivem Files/` set. Its whole readme is a table:

```
RSE5.3_StandardFull.oiv => Full Mod
RSE5.3_OnlySound_NoMeta.oiv => Only Sound Version (no meta files edit)
Fivem Files Folder => Files necessary for the operation in Fivem
```

The manager recorded six manual steps but none of the author's descriptions —
readme prose was only used for install instructions, so the user could not see
which `.oiv` is the full mod, which is sound-only, or that the `Fivem Files`
archives are for the FiveM server runtime.

Fix (package-manager layer, any game): after synthesis, each manual payload is
matched against the readme documents by its file name and by its parent folder
name (generic names such as `files`, `data`, `mods` are ignored). The first
matching line, with its file and line number, is stored as the payload's
`readme_evidence` and shown by `analyze` and `mod info`. Verified on the real
package (every step names its line); an undescribed payload is left without
evidence. Analysis test covers file-name and folder-description matches.

### F25. Example and template folders were treated as payload

`E:/Mods/GTa Sa/silents_asi_loader_13.zip` ships
`advanced_plugin_management_example/settings.ini`; its own readme says
"ignore only some of the plugins - see 'advanced_plugin_management_example'
for more info", which the readme-evidence pass attached to the payload —
proving the folder is reference material. It still arrived as a
`manual placement` payload (and a readme root could install such a folder).

Fix (package-manager layer, any game): a documentation-path predicate now
treats any file under a folder whose name has an `example`/`sample`/
`template`/`docs` token as documentation, alongside documentation file names.
It is applied to candidate classification, manual-payload collection and
synthesized payload naming. Tokens are whole-separator matches, so a real mod
folder named `ExampleMod` keeps its payload (unit test). Verified on the real
package: the example folder no longer appears as a manual step, and the three
real roots (two proxy DLLs, `scripts/`) are unchanged.

### F26. A package shipping the game executable lost it silently

`E:/Mods/GTa Sa/SA_-_Essentials_Pack.zip` ships `gta_sa.exe` (and
`gta_sa.pdb`, `bass.dll`, a `(fix dependencies)` folder). The executable was
flagged as a risk but produced no operation and no manual payload, so it
vanished from the plan — exactly the file a Steam/downgrade user may need to
notice.

Fix (package-manager layer, adapter-supplied data): `collect_manual_payloads`
now compares each uncovered file name against the **target install's** declared
executables (every variant of the discovered install). A match becomes a
`game executable` manual step: "keep a backup and install it deliberately …
a run never copies it". Nothing about a specific mod is encoded; any package
shipping any supported game's executable is caught, and no executable name is
matched when the game root is unknown. Verified on the real package: the
executable step carries its readme line ("Somente para gta_sa.exe 1.0 US…"),
and the `.pdb`/DLL/folder now surface through the regular safety net with their
readme lines too. Unit test covers the executable listing rule.

### F27. Single-player and FiveM distributions were installed side by side

`E:/Mods/Gta 5/Cars/df3b5a-765ltv2.rar` ships the same car three ways:
`765ltv2/FiveM/…` (server stream assets), `765ltv2/SP/dlc.rpf` (single-player
archive) and `765ltv2/SP - OIV/765lt.oiv` (OpenIV package). No option group was
detected, so nothing marked them as alternatives.

Fix: the install-mode family (already used for add-on/replace, F20) now covers
distribution targets — `FiveM`, `SP`, `MP`, single-player/multiplayer
spellings — so sibling folders describing the same content for different
runtimes are one mutually exclusive choice, grouped at any depth under their
shared parent. Verified on the real package (`analyze` reports
`765ltv2/FiveM`, `765ltv2/SP`, `765ltv2/SP - OIV` as options); analysis test
covers the FiveM/SP pair. Both SP forms remain manual OpenIV/dlc-pack steps, so
the choice is informational until the user picks with `--include`.

### F28. Readme tables describing payload choices produced no insight

`E:/Mods/Gta 5/Sounds/e951f0-RSE5.3_Full.rar`'s entire readme is a table:
`RSE5.3_StandardFull.oiv => Full Mod`, `RSE5.3_OnlySound_NoMeta.oiv => Only
Sound Version (no meta files edit)`. The manager attached each line to its
payload (F24), but nothing said the two are alternatives, and readme insights
were computed then only written into mod.json — not shown by `analyze`, and
silently lost on re-import because `notes` was a user-owned field that the old
(empty) array overwrote.

Fix (package-manager layer, any game): rows of the form
`<package file> => <description>` (or `->`) name real payloads; two or more in
the same folder with the same extension whose names/descriptions carry choice
wording (`only`, `full`, `version`, `edition`, `lite`, `replace`, …) become one
`readme.choice-table` option-set insight listing the alternatives with the
readme line as evidence. `analyze` now prints readme insights, and re-import
unions analysis notes with hand edits instead of letting the old array win.
Verified on the real package (`analyze` and the mod's notes both report the two
`.oiv` alternatives); analysis and merge unit tests cover the positive, the
non-choice table and the note union.

### F29. A plugin's own config was a manual step, not part of the plan

`E:/Mods/GTA 4/ZolikaPatch_v7.65.zip` ships `ZolikaPatch.asi` with
`ZolikaPatch.ini` beside it. The plugin detected as an ASI candidate, but the
config became a `manual placement` payload because plugin-config detection is
a hard-coded name list (streaming, skygfx, …).

Fix (package-manager layer, adapter-neutral): after candidate classification,
any uncovered `.ini` whose file stem matches a candidate plugin
(`.asi`/`.dll`/`.cs`/`.cleo`) in the package is added as a
`same target as plugin` candidate with the plugin component, so it lands
beside its plugin instead of being reported as a manual step. Verified on the
real package (`ZolikaPatch.ini -> same target as plugin`, and the profile plan
routes it to `plugins` beside its ASI); analysis test covers the positive and
that an unrelated `.ini` is not claimed. The bundled `PlayGTAIV.exe` also
surfaced through F26.

### F30. Wrapper/injector and architecture folders are not options (fixed)

`E:/Mods/GTA 4/enbseries_gta4_v0163.zip` ships `Injector version/` beside
`Wrapper version/` (two ways to load the same ENB runtime), and DirectX-hook
DLL packs conventionally split `x64/` from `x32/`. Neither pair was treated as
a mutually exclusive choice the way add-on/replace and FiveM/SP are
(F20/F27).

Fix at the same layer: the install-mode family gained loader-delivery tokens
(`wrapper`, `injector`), and a new architecture family groups `x64`, `x86`,
`x32`, `win64`, `win32`, `amd64` and `64-bit`/`32-bit` spellings — both
grouped only among siblings under a shared parent, so a lone `x64` game-tree
folder is never turned into a choice. Verified on the real ENB package
(`available_options` now records `Injector version` and `Wrapper version`);
analysis tests cover the ENB delivery pair and an x64/x32 DLL pack.

### F31. A later volume of a split archive failed with a bare extractor error

`E:/Mods/GTA 4/_2026-pack/Installation.through.Fusion.Overloader.part1.rar`
(2×1 GB + 1 part, `7z t` clean: 51 files) is a multi-volume set. Importing
`part2.rar` directly produced `7-Zip failed to list …` with no explanation;
the first volume lists and extracts fine because extraction runs from the
source path with its siblings in place.

Fix (package-manager layer, format facts): the archive kind check recognises
`…partN.<ext>` names (any digits, zero padding) and refuses a later volume
with "is volume N of a multi-volume archive; import the first volume (…part1)
and keep every part beside it". The first volume is unchanged. Unit test
covers `part1`/`part01`/`part12`/plain names; verified on the real `part2`.

### F32. Readme evidence matched generic folder prose

`E:/Mods/GTA 4/iCEnhancer 3.0 Natural by DayL-178-2-0-1698296693.zip` put a
`Readme.txt` under `Optionals/Improvements/HD Blood Textures/` whose first
line ends "Better looking blood textures." Every `.wtd` under
`Main Files …/pc/textures/` inherited that line as evidence (F24) because the
parent folder key `textures` is a substring of ordinary prose.

Fix: parent-folder evidence keys must be distinctive — the folder name needs
a space, hyphen or underscore (`Fivem Files` qualifies, `textures` does not),
in addition to the existing generic-name list. Verified on the real package
(the 661 manual `.wtd` steps no longer carry the blood-textures line); analysis
test covers the generic-folder negative alongside the existing positive.

### F33. Base and episode overlay trees were marked as alternatives

`E:/Mods/GTA 4/_2026-pack/Console.HUD.zip` ships
`update/common/data/hud.dat` beside `update/TBoGT/common/data/hud.dat`. The
shared-payload alternative detector excluded variant folders only when they
were the **first** source segment, so `update/TBoGT/common` slipped through and
both overlay trees were marked mutually exclusive options — a reviewed import
would install neither unless one was explicitly included, although they are
cumulative (base game + episode).

Fix: a candidate whose source path contains a variant-token segment anywhere
(`IV`, `EFLC`, `TBoGT`, `TLAD`, GTA V `legacy`/`enhanced`) is never treated as
an alternative. Verified on the real package: no option groups, both
`update/common` and `update/TBoGT/common` roots enabled; analysis test covers
the pair.

### F34. Extensionless file names matched prose as readme evidence

`E:/Mods/GTA 4/SupremacyArms-338-3-0-1712580962.rar` ships extensionless
`Sounds/WEAPONS` and `Sounds/EXPLOSIONS`; the F24 evidence pass attached the
readme's intro sentence ("…balanced weapons…explosion sounds…") to both
because those ordinary words appear in prose.

Fix: only file names carrying an extension are evidence keys; an extensionless
name is an ordinary word. Verified on the real package (both manual steps now
have no readme line); analysis test covers it.

### F35. Quality preset tiers were installed cumulatively

`E:/Mods/GTa Sa/1527714240_SA_DirectX 2.0-Final.rar` ships the same ENB preset
as `1 - High`, `2 - Medium`, `3 - Low`, `4 - Very Low` under each of `MTA`,
`SAMP` and `Single Player`. None of those folder names carried a variant
marker, so all tiers installed over each other (the F7 problem).

Fix: a quality family (`high`, `medium`, `low`, `ultra`, `quality` tokens)
groups sibling tiers as one choice at any depth. Relatedly, shared-file
alternatives now collapse a candidate to its variant-family folder
(`option_family_root`) instead of every file candidate inside it, so one tier
no longer becomes dozens of per-file option roots. Verified on the real
package: 13 clean tier options, no `modloader.ini`-style noise; tests cover
the tier family and the alternatives expectation.

### F36. A config named after a script with an author suffix was not matched

`E:/Mods/GTa Sa/1526598318_Atmosphere_Interface_Pack.7z` ships
`Enhance ParticleTXD (Junior_Djjr).cs` with `Enhance ParticleTXD.ini`. The F29
sibling rule required equal stems, so the config stayed a manual step.

Fix: a plugin stem that extends the config stem at a word boundary (space,
`(`, `-`, `_`) also matches — exact stems still win. Verified on the real
package (the config is part of the CLEO root); test covers the suffix case.

### F37. Option contents became hundreds of per-file manual steps

After the tier fix, SA_DirectX reported **605** manual-placement entries: every
`.fx`, `.png` and `.ini` inside each quality tier. The tier is the choice, so
naming each file in it is noise.

Fix: synthesized manual payloads collapse to their longest detected option
folder — one `manual placement` step per tier. Verified on the real package
(605 → 21: one per tier plus the depth-of-field add-on and fix folder); unit
test covers the collapse. Adapter-ruled manual payloads inside options (GTA V
`.rpf`/`.yft`) keep their own precise entries.

### F38. A ModLoader folder named as a phrase was not recognized

`E:/Mods/GTa Sa/1682195427_RealVehiclesSoundsII_SekiroSF_Pack.zip` puts its
payload in `to modloader/GTA VEHICLE SOUNDS/…`. Detection matched only the bare
segment `modloader`, so the whole tree was a single `manual placement` entry.

Fix: a path segment whose whole words include `modloader` (`to modloader`,
`put in Mod Loader`) names the tree, using the same at-any-depth routing as
the bare folder; `ModLoaderAlternative`-style names still do not match.
Verified on the real package (187 files become one ModLoader content
candidate); analysis test covers the phrase.

### F39. Audio-only content made a real mod package look like an installer

The same package (188 files: 187 `.wav` plus `gta_sa.exe`) was refused at
import as an "executable installer payload", because the content-extension
list recognized no audio formats and the bundled game executable counted as
an installer clue. It is a vehicle-sounds mod whose readme says to copy the
executable manually (F26 already surfaces it).

Fix: the installer heuristic's content list now includes audio, video and raw
texture payloads (`wav`, `ogg`, `mp3`, `flac`, `aac`, `opus`, `wma`, `bik`,
`avi`, `mp4`, `wmv`, `mkv`, `dds`, `tga`). A setup executable with only a
license file is still refused. Unit test covers both sides; verified on the
real package (imports with 1 manual step, the game executable).

### F40. HD and SD versions were not treated as a choice

`E:/Mods/GTa Sa/1673904510_HD Ten Green Bottles.rar` ships
`Mobile/HD Version` beside `Mobile/SD Version`. HD/SD were not resolution
markers, so both were manual payloads installable over each other.

Fix: `hd` and `sd` join the resolution markers; the remaining words form the
family key, so `HD Version` and `SD Version` group as one choice. Verified on
the real package (both option groups detected).

### F41. Filesystem metadata was reported as payload

`E:/Mods/GTa Sa/90s_Atmosphere_Weapons_Pack_Reborn.7z` carries
`desktop.ini` files (and some packages ship `Thumbs.db`/`.DS_Store`); they were
listed as `manual placement` payloads, and a `desktop.ini` beside a planned
root could be copied.

Fix: a system-metadata name list (`desktop.ini`, `Thumbs.db`, `.DS_Store`,
`.gitkeep`, `.keep`) is non-payload, applied through the same predicate used
for documentation (candidates, manual payloads and synthesized names). Verified
on the real package (no payloads); unit test covers the planned-root case.

### F42. Conditional/support folders named as sentences (fixed)

`E:/Mods/GTa Sa/1536094768_WillowfieldRetextured.rar` ships a folder named
`If you also use 'K-Retexture El Corona' add this ->` containing a 23 MB
texture set. It imported as an ordinary root, so that content installed
unconditionally even though the name says it applies only with another mod.

Fix: a folder whose name starts `if ` or contains `add this if` / `only if`
is a conditional option — never installed unless explicitly included, with
the folder name as the option evidence (the extractor's sanitized name is
what records). Conditional folders are also excluded from shared-file
alternative grouping: the real package's add-on duplicates file names with the
main ModLoader tree, and without that exclusion the *main* payload became the
"other alternative" (nothing would install). Verified on the real package —
only the conditional is optional and the main tree stays a normal root; tests
cover the option and the alternative exclusion.

### F43. Doctor's adopt suggestion cannot model a matched live folder (fixed)

Doctor on the live SA stress profile reported three unmanaged ModLoader folders
— `Immersive Weapons Pack`, `LivelyTrailers`, `Open Limit Adjuster` — and
suggested `adopt --merge --apply --profile stress-test`. Running exactly that
adopted nothing for them: `adopt` matched each folder to an already-imported
mod (60% folder-name match) and reported "already in profile: 32". The live
folders stayed unmanaged because those mods' roots target the game root:

```
immersive_weapons_pack…  roots: [("To the GTA root folder", ".", "direct")]
livelytrailers           roots: [("Trailers", ".", "direct")]
open_limit_adjuster      roots: [("Open Limit Adjuster", ".", "asi")]
```

Fix at the profile/adopt layer (owner decided: implement it): a matched live
folder whose mod roots do not own it becomes a **per-profile identity root**.
`adopt --merge --apply` writes a profile `root_overrides` entry for each
enabled root of the matched mod — source unchanged, target
`modloader/<folder>` — and reports `identity roots for matched live folders:
N`. Re-applying is idempotent; the mod's own config is never modified, so
other profiles are unaffected. `doctor` now reads the active profile's
overrides when deciding ownership, so a modelled folder no longer produces the
matched-folder finding, and the finding's fix (for a profile that has not
adopted it yet) names the adopt command.

Verified on the live stress profile: adopt added three identity roots
(`modloader/Immersive Weapons Pack`, `modloader/LivelyTrailers`,
`modloader/Open Limit Adjuster`) and one unmatched local package
(`RoSA Project Evolved`); doctor then reports 0 unmanaged folders. Unit tests
cover the adopt override (including config-untouched and idempotence) and the
doctor ownership read.

### F44. A downgrader tool imported as a ModLoader payload (fixed)

`E:/Mods/GTA 4/IVDowngrader.v2.1.zip` contains only a standalone tool:
`IVDowngrader.exe`, `LaunchInOfflineMode.exe`, an `.exe.config` and
`Data/bin/*.dll` libraries. It is *not* refused as an installer (the DLLs
count as content) and imports with one root `Data -> plugins (modloader;
enabled)` plus the note "contains executable installer/script files". Copying
a downgrader's private libraries into `plugins/` is meaningless and the tool
itself never belongs in the game tree.

Layer analysis: the `Data` root comes from the generic known-game-directory
rule (`data`/`models`/`text`/…), which is SA vocabulary; GTA IV game trees are
`common`/`pc`/`update`/`platform`/`x64`, so `Data/` should not route as a
ModLoader tree for that adapter.

Fix (package-manager + adapter data):
- The known-directory rule is adapter-gated: for GTA IV/V a **top-level**
  `data`/`models`/… segment is not a game tree (tool data), while nested
  segments still route (`update/common/data/…` → `update/common`). SA keeps
  its historical top-level `data/` rule; verified by test and by re-analysing
  `Console.HUD` (both `update/...` roots unchanged).
- Import recognises a standalone tool: no install candidates, no option
  groups, and a root-level `.exe` that is not one of the target install's game
  executables. It refuses with "looks like a standalone tool (`IVDowngrader.exe`);
  run it directly and import the game content it produces instead". A real
  mod package that also ships a helper executable has candidates and is
  unaffected. Verified on the real archive; the bogus library entry was
  removed. CLI smoke test covers it.

### F45. Loose SR3 overrides were manual payloads, not plan content

`E:/Mods/sr3/SR3 Female Nude-22-2-1656145193.7z` ships loose
`customization*.xtbl` and `Female *.str2_pc` files, plus `Pubic Hair/` and
`Waxed/` alternatives (`customize_player.asm_pc` + a `str2_pc`). Its readme
says to move the STR2_PC and XTBL files into the install folder and pick one
hair option. The manager knew none of those extensions, so the whole package
became one manual step (F15's recorded gap).

Fix at the adapter layer: `GameAdapterId::loose_content_extensions()` declares
the formats a game loads as loose overrides from its install folder — evidence
is **legacy Saints Row 3 only** (`xtbl`, `str2_pc`, `asm_pc`, `crc`). SR2 mods
live in `Mods/<mod>/` (adopted identity roots) and Remastered shipped no
loose-override evidence, so both declare none until real-install testing says
otherwise; adapter-scope unit test covers the boundary. Detection
routes a top-level loose file as its own game-root source and a nested one via
its containing folder, so sibling delivery folders become shared-file
alternatives automatically. Verified on the real package: six game-root files,
`Pubic Hair`/`Waxed` option groups, no manual payloads, and the readme root no
longer duplicates them; analysis test covers a synthetic SR3 package.

### F46. A binary installer package was read as a readme (fixed)

`E:/Mods/Gta 5/gameplay/ab5ad3-DriveV 7.0` ships `Install.oiv` and
`Uninstall.oiv`. `analyze` listed both under `readmes` and dumped their
`PK`-zip bytes as readme excerpts, so the package's actual OpenIV payloads
appeared in **no** install root and **no** manual step — the two things a user
must run silently vanished. The cause was name-only readme detection:
`is_readme_name` substring-matched `install` with no extension check, so any
`Install.*`/`Uninstaller.*` file was treated as documentation and filtered out
of payload classification.

Fix at the name-vocabulary layer (`reporting/names.rs`): a readme must be a
text document (`txt`, `text`, `md`, `markdown`, `rtf`, `html`, `htm`, `nfo`,
`url`, or no extension). Unknown/binary extensions are payload again, so both
`.oiv` files now surface as OpenIV manual steps. Unit tests cover readme and
payload names.

### F47. Uninstall artifacts were presented as install steps (fixed)

The same package's `Optional Traffic Edits/Uninstall/popcycle.dat` and
`popgroups.ymt` are the game's **original** files kept so the mod can be
reverted, and `Realistic Weapon Play` ships `Uninstaller.oiv` beside
`R.W.P..oiv`. All of them were listed as ordinary OpenIV manual steps next to
the installer; applying them after installing would undo the mod.

Fix at the generic payload layer: a path whose segments name an uninstaller
(whole token `uninstall`/`uninstaller`, any depth) is reported as a removal
step — tool `uninstall`, reason "restores the game's original files; keep it
for removing the mod, do not apply it after installing" — and is never an
install candidate (so it can never be planned, option-included or loose-
installed). Verified on both real packages; unit tests cover install vs
uninstall classification and path token matching.

### F48. A plugin `.toml` config did not follow its plugin (fixed)

`E:/Mods/Gta 5/Util/61369d-experimentall_fwBoxStreamerVariable and decals
limit Patch.7z` ships `fwBoxStreamerVariable_DecalsLimit-Patch.asi` and a
same-stem `.toml`. The sibling rule (F29/F36) only recognized `.ini`, so the
config became a `manual placement` step while its plugin was planned — a user
who follows the plan installs the patch with its settings file missing.

Fix at the analysis layer: what binds a config to a plugin is the shared stem,
not the container format. `plugin_config_stem` accepts `.ini`, `.cfg`,
`.toml`, `.json`, `.yaml`/`.yml` and `.xml`, so any of them follows its
plugin. Verified on the package: both files now share the root plan; the
config-sibling test covers `.ini` and `.toml`.

### F49. "The main GTA V folder" was not recognized as the game root (fixed)

`E:/Mods/Gta 5/Util/5a8381-AddonSpawner-v1.5.4-rel.zip`'s `README.txt` line 8
says "Put AddonSpawner.asi and the AddonSpawner folder in the main GTA V
folder." The target vocabulary knew "main folder" but not a game-title
qualifier ("main GTA V folder"), so the `.asi` was planned at the root while
the folder it needs beside it stayed a manual placement (and the import summary
reported a manual step that the config did not contain).

Fix at the readme-target layer: "main <qualifier> folder/directory" names the
game root when the qualifier is a short game-title phrase. A qualifier naming a
game subfolder ("main mods folder", "main scripts folder") keeps its own
meaning and is not treated as the root. The import summary now counts only
manual steps the plan does not install (`manual_payloads_not_planned`, shared
with the mod-config writer), so its message cannot contradict `mod info`.
Verified on the package: roots `AddonSpawner.asi -> .` and
`AddonSpawner -> .` (direct-managed), no manual steps.

### F50. Multi-version config trees and archive destinations (fixed)

`E:/Mods/Gta 5/Util/7fe83b-GTAV Config v30.rar` ships
`Gta Config v30 for v 1.0.2802/{For Less Mods,For More Mods}/<multiplier>/gameconfig.xml`
plus `Old Versions/` (whole earlier version trees) and `Backup/`. Its
`Read Me.txt` gives the destination explicitly: "Gameconfig Installation path :
Mods/Update/update.rpf/common/data/" and says to pick whichever file you want.

Before this pass the package became three whole-folder `manual placement`
steps with no options — the user was told to handle `Gta Config v30 for v
1.0.2802` as one blob.

Fixed in two layers:

- Option vocabulary for goal-qualified alternatives and quantity tiers: the
  variant-family key recognizes degree words (`For Less Mods` / `For More
  Mods`, `Default` / `More` / `Remove`, `Stock`) and multiplier folders
  (`0,1x traffic`, `5x peds`), so siblings are one choice. Measured on the
  package: 44 options (2 goals × 21 multipliers + the 2 goals) and 42 manual
  steps, one per multiplier, instead of 3 opaque folders.
- Superseded-version trees and backup copies are reference material: an
  `old/older/previous/outdated versions` folder (whole phrase) or a
  `backup(s)` folder is excluded from candidates, option families, manual
  payloads and synthesized names. Without this the option list exploded to 754
  because every old-version tree produced families. Measured after the fix: no
  `Old Versions` or `Backup` option or payload; the files stay visible in the
  library. The rule is exempt under an explicitly optional ancestor: iCEnhancer's
  `Optionals/Miscellaneous/Older versions/` is a documented choice, not a
  superseded tree, and survives (its re-import keeps the tree under the
  Optionals option).
- Sweep of all 127 imported mods after the vocabulary change: only three
  configs have install roots whose paths carry a level word
  (`sa_urbanize` `(settings)/2- Medium (default)`, Gentlemen of the Row's
  `MY_CUSTOM_PATCH`, SR3 Female Nude's `customization_default_items.xtbl`).
  None is reclassified — the first is a quality family already, the second has
  no level-marked sibling, and the third is a file name, not a folder. Two
  configs carried reference-named payloads: `beaten_bruised`'s `2. Backups/`
  copies are now excluded (10 → 5 steps after re-import) and iCEnhancer's
  optional older-version entries are kept, as above.

Nested choice presentation is fixed in a later pass: the preflight manual-step
warning says when the count includes alternatives (`alternative installers —
apply one per choice`) or option-folder steps (`apply only when that option is
included`), verified on Sparky/RSE and the add-on/replace car packages; and
`mod info` / the UI Roots tab render the option list as an indented tree,
parents before children, so a goal → light-set → LOD hierarchy reads as a
hierarchy (verified on CityLights). No open items remain for this finding.

### F51. Re-import left stale, contradictory analysis notes (fixed)

Re-importing `AddonSpawner` after F49 kept both the old note "needs review:
AddonSpawner -> unknown target (78%)" and the fresh "will auto-propose:
AddonSpawner -> . (97%)", because `notes` unioned analysis output with hand
edits and could not tell them apart (18 notes where analysis produced 15).

Fix at the mod-config layer: `generated_notes` is now the analysis snapshot,
mirroring `generated_options`/`generated_roots`. On re-import a note still in
the snapshot is replaced by the fresh analysis (stale detections drop); a note
outside the snapshot is a hand edit and survives. `import --refresh-roots`
adopts the fresh set outright. A config written before the snapshot keeps the
old union so no user text is lost; one `--refresh-roots` re-import cleans it
(verified on AddonSpawner: 18 → 15 notes, then stable at 15 across further
re-imports). Unit tests cover stale-drop, hand-note survival, legacy union and
refresh adoption.

### F52. A Deflate64 zip was unreadable by the native reader (fixed)

`E:/Mods/Gta 5/Graphics/NaturalVision+Evolve...zip` (7.1 GB, 79 entries) is a
zip whose entries use **Deflate64** (7-Zip `-slt`: `Method = Deflate64`). The
native zip reader implements only the common methods, so `analyze` — and any
import — failed with a raw tool error ("unsupported Zip archive: Compression
method not supported") even though the configured 7-Zip backend reads the
archive fine.

Fix at the archive-backend layer: `is_native_zip_supported` probes the
archive's first entries (`native_zip_rejects`); when the native reader refuses
one as an unsupported zip feature, every zip operation routes through 7-Zip —
listing, readme previews and extraction stay consistent. Listing also falls
back to the 7-Zip listing on an unsupported-method error as a second line of
defense. Corrupt archives and encrypted-without-password archives keep their
own explicit errors. Verified on the real package (`analyze`: 79 entries,
readme parsed) and end to end on a synthetic Deflate64 zip (created with
7-Zip, analyzed, imported, files extracted, then removed); unit test builds
the same structure and asserts the backend choice.

### F53. A spaced "Read Me.txt" was not recognized as a readme (fixed)

GTAV Config's only install guidance is `Read Me.txt`: "Gameconfig Installation
path : Mods/Update/update.rpf/common/data/ back up your gameconfig then change
whichever you want." Readme-name matching looked for the joined word `readme`,
so the spaced name was not a readme at all — the file fell through as
documentation and its destination statement was invisible, which is why F50's
files stayed opaque manual placements. Portuguese forms have the same gap
(`leia-me`).

Fix at the name-vocabulary layer: `readme`, `read me`, `read-me`, `leiame`,
`leia me` and `leia-me` all name a readme (still text-extension-gated after
F46). Verified on the package: the guide is parsed and its destination line
reaches the new manual-step layer.

### F54. Readme archive destinations now become actionable OpenIV steps (fixed)

F50's remaining layer. When a readme line names an archive destination
(`Mods/Update/update.rpf/common/data/`, `models/gta3.img`) and names a shipped
file by stem, the manager records that file as a manual step with tool
`OpenIV`, the readme's destination in the reason, and the line as evidence.
Files already planned, documentation and uninstall artifacts are skipped; a
step built this way keeps its readme line even when the generic evidence pass
finds a later name match (specific evidence wins). Lines with a destination but
no matching file add nothing.

Verified on GTAV Config v30: 42 per-file steps, e.g.
`Gta Config v30 for v 1.0.2802/For Less Mods/2x traffic/gameconfig.xml` —
"readme states this file goes inside `Mods/Update/update.rpf/common/data/`;
apply it with OpenIV …", instead of 42 opaque folder placements. Analysis test
covers the README.txt → gameconfig.xml mapping.

### F55. An abbreviated old-version folder was still offered (fixed)

`D:/GTA 5/Graphics/d41ca8-E.R.O 1.9.4 by MiGGousT.zip` ships the current
`ERO1.9.4.oiv` beside `Old ver. 1.9.3/ERO1.9.3.oiv` and
`Old ver. 1.9.3/ERO1.9.3GRAB.oiv`. The reference rule matched the whole phrases
`old versions`/`old version`, not the abbreviation, so two superseded
installers were presented as steps.

Fix at the name-vocabulary layer: a folder whose first tokens are
`old`/`older`/`previous`/`outdated` followed by `version(s)`/`ver`/`vers` is a
superseded tree (`Old Versions`, `Previous Versions`, `Old ver. 1.9.3`).
`Legacy` is deliberately not included — it is a live build variant for some
games (`GTA V Legacy`). Verified on the package: 3 steps → 1 (`ERO1.9.4.oiv`);
unit test covers the abbreviation and the `Legacy`/`Old School Cars` negatives.

### F56. Sibling alternative files are not grouped as choices (fixed)

`D:/GTA 5/Graphics/9270b7-Sparky's Traffic Overhaul V1.8.1.rar` ships
`… - Realism Version.oiv` and `… - Variety Version.oiv`; its README says
"select one of the two mod versions to install". Batch 11's `RSE5.3_Full` has
the same shape (`RSE5.3_StandardFull.oiv` / `RSE5.3_OnlySound_NoMeta.oiv`,
described by its readme choice table). Both files appeared as independent
OpenIV steps — a reader could not tell that installing both is wrong.

Fix at the analysis/manual-payload layer: sibling payload files with the same
parent, extension and tool whose names carry a choice marker (the existing
`version`/`full`/`only`/`edition`/`replace`/`add-on` vocabulary) share a
`choice_group` recorded on each payload; `mod info` prints
"choice: <group> (apply one)" and the analysis adds the context hint
"N alternative `.oiv` packages under `<folder>` — apply one". Sequential
installers (`PART ONE` / `PART TWO`, disks, volumes) are cumulative and
excluded. `ManualPayload` gained the optional field; `mod.json` writes it only
when present and older configs load unchanged.

Verified on the real packages: Sparky's pair shares the group
`sparky's traffic overhaul v1.8.1`; RSE's pair shares `installer choice` while
its four FiveM `.rpf` files stay ungrouped (they are all needed for FiveM);
NaturalVision's `PART ONE`/`PART TWO` installers are not grouped. Analysis
test covers a version pair beside sequential parts.

### F57. An encrypted nested archive claimed passwords were unsupported (fixed)

`E:/Mods/GTa Sa/realistichnye-hd-jeffekty-nextgen_1678611309_111318.zip`
contains a single entry, `txt.zip`, which is password-protected. The outer
extraction succeeds, then the nested-archive pass fails and aborts the import
with "7-Zip could not extract … because it is password-protected/encrypted,
which is not supported" — untrue: `--password-file`/`--password-env` are
applied to every 7-Zip call, nested archives included, and a nested encrypted
probe imports correctly with the password supplied.

Fix at the extraction-message layer: the encryption error now says the archive
is password-protected and names the route — when a password was supplied, that
it did not open the archive (check the file/env), otherwise to re-run with
`--password-file`/`--password-env` (never stored). Verified end to end with a
nested encrypted zip: without a password the message is actionable, with
`--password-file` the inner files extract (then the probe mod and scratch were
removed). Unit test covers the message.

### F58. Instruction-named path prefixes are kept as source paths (decided)

`E:/Mods/GTA 4/Compatibility Files for EFLC Vehicle Addon Pack-195-1-1-1690468277.zip`
ships its files under literal instruction folders:
`Paste to your GTA IV directory/common/data/handling.dat` and
`…/vehicles.ide`. Installation lands correctly because the destination tail is
detected (root source `Paste to your GTA IV directory/common` → target
`common`, recorded `direct-managed` after the kind pass), but the source path
reads as prose.

Decision: keep it. Stripping the phrase would require renaming the extracted
folder during staging and keeping the analysis and staging renames in lockstep;
any divergence would point a root at a path that does not exist. The source is
also the package's own truth — it shows where the files really came from and
reminds a reader that the author encoded the instruction in the folder name.
When a package's tail is ambiguous, the readme parser and manual steps carry
the destination; only the display is prose, not the placement.

### F59. Readme-prose install choices are not detected (fixed)

`D:/GTA 5/Graphics/f94ec8-citylights1_3.7z` ships every combination of HPS or
LED lights × Low/Medium LOD × Manual install or OIV installer, and its readme
states the model: "File contains two main different install options, HPS
(4139 lights) and LED (4421 lights). You also have the option to choose
'Medium LOD' or 'Low LOD'." LOD already forms a quality family, but the light
set and the install method do not: the package presents 8 manual steps spanning
all combinations with no HPS/LED or Manual-vs-OIV choice.

Two generalizable gaps: (a) a readme sentence that enumerates "two/three/N
main … options, X and Y" names alternatives the folder vocabulary does not
know (a prose counterpart of the `readme.choice-table` insight); (b) an
install-method pair named `Manual install` / `OIV installer` is an install
mode just like wrapper/injector, but the marker list only knew runtimes.

Fixed (b) at the variant-family vocabulary: `manual`, `install` and
`installer` join the install-mode markers, so sibling delivery folders are one
choice. Verified on the package: the option tree now lists
`CityLights by VisualParadox/Manual install` and `…/OIV installer` beside the
four per-method LOD choices (10 options). Unit test covers the pair.

Fixed (a) at the readme-analysis layer: a line that talks about install
choices (`install option`, `option to choose`, `choose one of`, `choose
between`) and names sibling folders by a distinctive word makes those folders
option roots, with a context hint ("readme names install choices; those folders
are options — include one"). Generic words (`install`, `options`, `files`,
`version`, …) never count as labels, and a choice only forms among at least two
siblings under one parent. Verified on CityLights: the option tree now carries
`Manual install/HPS Lights`, `LED Lights` and their `OIV installer` counterparts
beside the eight LOD choices (14 options), matching the readme's stated
model. Analysis test covers the prose rule and a negative pair the line does
not name.

A sweep of all imported readmes using choice phrasing found five mods;
re-importing them changed only CityLights and Storyline (the latter is F60,
pre-existing and unrelated to this rule: HEAD reproduces it).

### F60. The main payload folder became an option in Storyline Improvement (fixed)

`E:/Mods/GTa Sa/New/Storyline Improvement-2952-v1-1766614258.7z` ships the
core mod as `Storyline Improvement/` (`gta3.img`, `audio/`, `data/`, `text/`)
beside `.Recommended/` (HTML pages describing recommended add-ons) and
`.Bonus/` (AI-upscaled character textures; readme line 27). Its `ReadMe.txt`
lines 26/28 say "copy Storyline Improvement -> modloader" at 97%, yet
`analyze` listed `Storyline Improvement` as an option and left `install_roots`
empty, so the main content was both an optional choice and a manual placement.

Cause: the shared-file-name alternatives rule treated `.Bonus` as an
alternative to the main payload because every bonus file name (29 of 29) also
exists in the main tree (69 names). A candidate whose file names are a strict
subset of another's is an **overlay of the same files**, not a different
complete choice.

Fix at the alternatives layer: a strict-subset candidate is dropped from the
family (equal name sets stay alternatives, so HD/SD-style pairs are unchanged).
Verified on the package: `Storyline Improvement -> modloader/100_…` is now an
install root, `.Bonus` and `.Recommended` remain options, and the manual
placement is gone. A sweep re-imported the nine mods that had used the
alternatives rule: six were unchanged; Proper Fixes lost one redundant
nested option (its conditional `Proper Fixes/Map` still installs under the
option parent) and Excellent ENB lost a false pairing (the two standalone
extras are now independent roots instead of one being an "alternative");
`sa_mixsets` could not be re-imported because its archive password was not
supplied in this run, so its 12 options are unchanged. Unit test covers the
subset/overlay case.

### F61. Conflicting external-tool steps were invisible (fixed)

The GTA IV stress profile ends up with three FusionFix versions
(`cm3nxsvk_gtaiv-eflc-fusionfix-512`, `gtaiv.eflc.fusionfix`,
`gtaiv.eflc.fusionfix-v5.1.2`). Each applies four archives with OpenIV at the
same package paths (`update/GTAIV.EFLC.FusionFix/…img`, the IV/TBOGT/TLAD
variants) and two of them also ship `vulkan.dll`. Planned content conflicts
were reported, but these steps are never materialized by a run, so nothing
said that applying more than one version writes the same destination.

Fix at the conflict-reporting layer: `collect_manual_step_collisions` groups
enabled mods' external-tool steps by normalized package path (case-insensitive;
save data excluded) and reports paths shared by two or more mods. `conflicts`
prints them after the file conflicts (and still when there are no file
conflicts), and preflight warns "N external-tool step(s) name the same path in
more than one mod; apply one" with examples. Verified on the real profile: five
shared paths across the three FusionFix versions plus `vulkan.dll`. Unit test
covers the case-insensitive grouping.

Follow-up from the health audit: the GTA V profile reported one collision —
`Uninstaller.oiv` shared by two unrelated mods. Uninstallers are removal steps,
and unrelated packages often use that generic name; a shared name is not a
shared target. Save data and uninstall steps are both excluded from collision
grouping (unit test covers the uninstall case); the GTA V profile now reports
none, while the IV FusionFix collisions remain.


### F62. A component token matched inside an unrelated file name (fixed)

Re-analyzing the real SR2 `Gentlemen_of_the_Row_..._Super_Mod_v1.9.2` folder
(batch 6) with `analyze` reported `component_paths: CLEO`, though the package
ships no CLEO content: the CLEO rule's `contains` token matched inside
`optional_mod_stuff/original_patch/CustVehicleOther.xtbl` ("vehi**cleO**ther").
Component `contains` matching is now boundary-aware — a token must start the
path or follow a non-alphanumeric separator — so the SR2 package reports no
components while the real SA Urbanize source still reports CLEO, ASI, IMG/DFF/
TXD replacement and the ModLoader runtime. Unit test covers both sides.

### F63. Two OpenIV packages edited the same game files invisibly (fixed)

The GTA V stress profile's 48 `.oiv` packages declare their true destinations
in `assembly.xml`, but the manager treated each package as one opaque manual
step, so `conflicts` reported zero conflicts while mods genuinely overlapped:
120 shared in-archive targets after excluding uninstaller-named steps (122
before; several mods shipped `Uninstaller.oiv` with a stale `OpenIV` tool tag
that would otherwise count as writes), e.g. Realistic Euphoria Reactions and
E.R.O both write `update/update.rpf::x64/data/tune/physicstasks.ymt`, the
traffic overhaul and DriveV both write
`common/data/ai/vehiclemodelsets.meta`, and three weapon mods share
`common/data/ai/weapons.meta`. Manual steps are now read through their
package manifests during `conflicts`: `conflicts` (text and `--json`) reports
every target written by more than one mod, plus manifests it could not read, so
silence no longer looks like agreement. Removal and save steps stay excluded.
Preflight warns with the shared-target count and three examples before a run,
so a launch cannot ignore 120 overlapping OpenIV steps just because no loose
file collides. `mod info` shows each `.oiv` step's declared write list (capped
in text, complete in JSON), so the step can be inspected where it is chosen;
`assets --external` lists the whole inventory (630 targets on the real profile,
including loose files such as `QuantV.asi` that OpenIV adds outside an archive),
and `explain` resolves an archive path or file name against that inventory when
nothing in the content index matches (e.g. `physicstasks.ymt` lists both archive
targets with their providers).
`step-choice <profile> <archive::destination> <mod-id>` records which package
the user will apply for one target: the decision shows in `conflicts` and the
GUI, and preflight's warning counts only targets still undecided (the real
profile reads 119 undecided after one decision, and the profile round-trips
byte-identically when the choice is cleared). A decision left behind for a
target that is no longer shared is stale rather than silently resolved: both
doctor and preflight warn with the target and name `step-choice`/
`step-unchoice` as the fix.

### F64. An author's incompatibility list was not read at all (fixed)

`iCEnhancer 3.0 Natural` ships `Incompatible Mods.txt` — a heading ("These
mods are NOT compatible with iCEnhancer 3.0 Natural:") followed by a bullet
list naming DXVK/DxWrapper/Wined3d/dgVoodoo, the newest FusionFix with color
filters, Shader Fixes by ParallelLines, decompiled shaders, other ENB/visual
mods and anything replacing `d3d9.dll`. The file was neither recognised as a
readme (the name check knew "compatibility", not "incompatib…") nor would its
bullets have been classified once read. Now:

- `is_readme_name` treats `incompatib*` documents as readmes;
- "not compatible" is a conflict marker, so the heading itself is evidence;
- a bullet line inside a paragraph that declares incompatibility inherits
  that meaning, so every list item becomes its own quoted conflict insight
  (paragraph context, not section context, so a "Compatibility" section
  heading alone marks nothing).

Re-imported the real package with `--refresh-roots`: all seven lines are now
recorded (`readme.conflict`, 74%), e.g. "evidence: -Latest FusionFix version
with color filters…", where the file previously produced no notes at all. The
IV profile's plan and health are unchanged after the refresh (79 roots / 763
files / 0 missing; conflicts 162; doctor 0/0), so the refreshed roots did not
alter the running plan.

### F65. The ENB instructions file was unread, and a download was blamed on a package folder

The same package's main install document is `ENB Files (READ or nothing will
work!).txt`: download ENB's `d3d9.dll` from enbdev.com, then "ONLY move
\"d3d9.dll\" from the Wrapper version folder to your GTA IV main folder". The
name has neither "readme" nor "install", so the file was not read at all
(two real misses in one package). Once read, the move line produced a copy
instruction whose source was inferred from the package contents as
`Optionals -> .` at 97% — the package has no `d3d9.dll`, and `Optionals`
merely happened to contain an `.ini`. Two general fixes:

- a standalone word "read" in a text document's name makes it a readme;
- when a copy line quotes a file name (`"d3d9.dll"`), the contents-based source
  fallback only accepts a package folder that actually contains that file, so
  a download stays `unknown source` (84%, needs review) instead of
  auto-proposing an unrelated folder. Unquoted names such as `gta_sa.exe` in
  "the folder where gta_sa.exe is" still locate the target normally.

Re-imported with `--refresh-roots`: the file now yields the dependency insight
("You'll need to download ENB's d3d9.dll"), and the move line reads "unknown
source -> . (needs review)" with the real evidence. Roots, plan and health are
unchanged (79/763, 0 missing, doctor 0/0).

### F66. Instruction documents with arbitrary names were still unread (fixed)

Two more documents in the same package name no readme keyword:
`Optionals/Improvements/Map Detail Improvements/Informations.txt` (which says
"You need OpenIV to install these files") and a non-Latin-named file that
extracted as `?????? ??????.txt`; both open with installation instructions but
were skipped by the name check. Analysis now probes unnamed text documents
(≤64 KiB, up to 512 in-process zip reads or 12 external 7-Zip reads) and
promotes any whose opening lines declare installation instructions; promoted
documents are placed first in the bounded 12-document readme sample so a
package with dozens of option readmes cannot push them out. Re-import of the
real package: `Informations.txt` now records its OpenIV dependency insight
while the mod keeps its three roots and the profile keeps its exact plan and
health (79/763, 0 missing; conflicts 162; doctor 0/0).

A first attempt raised the zip readme sample to 128; parsing dozens of option
readmes let their "copy Optionals -> ." prose collide with the package layout
and the mod imported with **zero roots** (plan 76/760). The sample stayed at
12 with content-detected documents ordered first, and the underlying option
ancestor bug is fixed below.

### F67. Author-declared incompatibilities were evidence only, never checked (fixed)

F64 made the incompatibility list visible in the mod's notes, but nothing
compared it with the enabled profile. Import now persists the author's lines
as `readme_conflicts` (`text` + file/line evidence), and preflight warns when
another enabled mod's id or name shares a distinctive token with a line —
numeric fragments, short words and generic vocabulary (enb, reshade, shader,
preset, settings, …) are ignored so "any other ENB preset" cannot accuse every
ENB mod. On the real IV profile this yields four evidence-backed warnings:
the FusionFix line flags all three enabled FusionFix variants (the author's
"old version is still compatible" nuance stays in the quoted line), and the
DXVK line flags the enabled stutter/DXVK fix. No ENB mod was falsely accused;
preflight warnings went 30 → 34 and doctor/plan are unchanged (0/0;
79/763, 0 missing).

### F68. A negated need became a dependency and a needed tool was unnamed (fixed)

Reading `Informations.txt` (F66) exposed two requirement-parser faults. The
line "the added props/assets work like default IV props/assets and no
additional mod like a map loader is needed" contains "needed", so it became a
dependency insight for something the author says is **not** required.
Meanwhile "You need OpenIV to install these files" was recorded with target
`unknown`, although the sentence names the tool. Requirement lines now skip
negated clauses ("no … is needed", "not required", "don't need", …) and name
the needed tool from the original text up to a stop word — the same import now
records `dependency requirement: OpenIV` for the real line and no note for the
negated one. Plan and health are unchanged (79/763, doctor 0/0).

## Open GTA IV findings

- ~~Readme-vs-plan reconciliation is fragile when many option readmes are
  parsed: readme "choice" lines could mark the package's main payload as
  optional.~~ **Done**: raising the zip readme sample from 12 to 128 made
  iCEnhancer 3.0 Natural parse dozens of option readmes; one named "Main
  Files" among readme install choices, and because an option path that is an
  ancestor of a candidate source marks that candidate optional, the import
  wrote **zero** install roots (profile plan 79→76 / 763→760).
  `add_readme_install_options` now drops any readme-derived option that
  strictly contains an install-candidate source, so the main payload can never
  be made optional by option prose. Stress proof: with the sample temporarily
  back at 128, the package keeps its three TBoGT/TLAD roots instead of zero;
  at the shipped sample of 12 with content-detected documents first, the plan
  and profile health are exact (79/763, conflicts 162, doctor 0/0).

- ~~Operations created from GTA IV overlay trees still record `kind:
  modloader` even though no ModLoader exists for IV; placement is correct but
  the kind vocabulary should map to an adapter-neutral "game tree" kind.~~
  **Done**: an operation whose target is not inside a `modloader/` tree is
  relabelled `direct-managed` at plan build, so GTA IV/V game-tree copies stop
  claiming a runtime that does not exist while SA ModLoader roots keep their
  kind. Verified on the EFLC compatibility-files overlay (`common` →
  `direct-managed`) and Storyline (`modloader/100_…` stays `modloader`); unit
  test covers the rule.
- ~~Inside an optional `Additional options` tree, `IV/` and `EFLC/` copies
  target the same base-game paths; choosing the optional tree still needs a
  variant decision.~~ **Done**: `mark_edition_option_families` treats adapter
  edition folders (`IV/` beside `EFLC/`) as one choice when they sit inside an
  explicit option tree, and keeps episode trees inside an edition (`TLAD/`,
  `TBoGT/`) cumulative — the two-level model the first attempt lacked
  (an earlier variant-as-choice rule split EFLC into three options and was
  rejected; see status). Verified on
  `E:/Mods/GTA 4/Responsive Plus (GTA IV).7z`: options are now
  `Additional options`, `…/Clean Color Filters/{IV,EFLC}`,
  `…/Improved Animations Pack compatibility/{IV,EFLC}` and
  `…/The Hardcore Lost MC compatibility/{IV,EFLC}`, with no TLAD/TBoGT options;
  analysis test covers the family and the cumulative-episode negatives.

## Observed requirements not yet generalized

- ~~Essentials ships `gta_sa.exe` and a `.pdb`. The executable is flagged as a
  risk but produces no operation, so it silently vanishes from the plan.~~
  **Done (F26)**: a package file matching the target install's game
  executable is an explicit `game executable` manual step (with readme
  evidence); the `.pdb` and other uncovered artifacts surface through the
  payload safety net.
- ~~`silents_asi_loader_13` ships an `advanced_plugin_management_example/`
  folder; example/template folders are a general “documentation, not payload”
  class.~~ **Done (F25)**: example/sample/template/docs folders are excluded
  from candidates, manual payloads and synthesized payload names.
- ~~Multilingual readmes contribute the same instruction several times in
  different languages; deduplication now hides it in the plan, but the
  evidence list still carries all translations.~~ **Not pursued**: comparing
  translations as if identical needs language detection or machine
  translation, and guessing could merge two genuinely different instructions.
  The plan already deduplicates equivalent operations, and each insight keeps
  its own line as honest evidence.
- ~~Option groups represented as sibling folders (`EN/`, language packs,
  presets) are imported as roots; packages that expose options only through
  readme tables still need manual `--include`.~~ **Done (F28, F59, F56)**: a
  readme table describing two or more same-kind payloads with choice wording
  is an explicit `readme.choice-table` insight; readme prose that names
  install choices now becomes option folders automatically (F59); and
  alternative installers named in a table share a `choice_group` (F56). Only
  RSE5.3 in ~140 imports produced a choice-table insight, and its `.oiv` pair
  is already grouped by the name-marker rule, so no table-specific
  application was added without further evidence.

## Verification

- `cargo test` at the time of the first batches: 306 unit + 16 smoke tests
  green. Current suite (end of run): 436 unit + 25 smoke, gate at its
  400-finding baseline (the running log is `status.md`).
- `dry-install` on the affected packages: no duplicate roots; Prop Vehicles
  becomes one `modloader/<pkg>` operation; Essentials becomes ten precise
  roots (CLEO plugins, four ASIs, ModLoader runtime, two loader DLLs as
  bootstrap).
- Live re-import with `--refresh-roots` updated the five affected configs;
  `generated_roots` is present in each.

## Health audit (after the stress run)

Run across all five stress installs (SA 64 mods, GTA IV 35, GTA V 33, SR2 4,
SR3 2):

- `doctor`: SA, GTA IV, SR2, SR3 report 0 errors / 0 warnings; GTA V reports
  its two known install-state warnings (no ASI loader, `ScriptHookV.dll`
  missing) with provider hints.
- `preflight stress-test --json`: SA 8 blockers / 12 warnings, GTA IV 20/29,
  GTA V 9/26, SR2 3/3, SR3 0/1 — blockers are the deliberately unreviewed
  img-pack/installer packages, warnings are manual steps, runtime-layer skips
  and conflict summaries.
- `conflicts`: SA 1 file conflict, GTA IV 162 file conflicts + 5 external-tool
  collisions (FusionFix versions), GTA V 0 after the uninstaller exclusion
  below, SR2 3, SR3 0.
- `report state --json` parses on every profile (warnings go to stderr), and
  each mod entry carries targets, manual steps, option groups and readme
  constraints.
- Later tooling audit (after the workbench additions): `assets --family
  texture` lists 1,647 targets on the SA profile and none on GTA V (its
  textures are inside archives), `preset diff-profile` resolves the
  `alsoft.ini` winner/overlay, and the DMC5 manager reads remain healthy
  (`foreign scan` 22 archives, `foreign state` 6 mods, `foreign diff` 433
  installed files).
- `plan-run stress-test --json` builds the full plan on every profile with
  **zero missing sources**: SA 93 roots / 4,135 files / 5.4 GB, GTA IV 79 /
  763 / 4.0 GB, GTA V 18 / 78 / 26 MB, SR2 2 / 334 / 396 MB, SR3 6 / 6 / 13 MB.
  Overwrites match the `conflicts` counts (SA 1, IV 165, V 2, SR2 3, SR3 0); the
  GTA V root count is small because most of its mods are manual OpenIV steps,
  not copied files.


## Health re-audit (2026-12-01, after the workbench and F62 fixes)

Re-run across the real installs:

- `doctor`: SA 0 errors / 0 warnings (6 info), GTA IV 0 / 0 (9 info), SR2
  0 / 0 (9 info), SR3 0 / 0 (7 info); GTA V 0 errors and its two known install
  warnings (no ASI loader, `ScriptHookV.dll` missing).
- `conflicts`: SA 1 file conflict (1 with line evidence, `alsoft.ini` winner
  nextgen weapon sounds); GTA IV 162 (33 with line-level differences,
  `TBoGT/common/data/handling.dat` resolving per vehicle); GTA V 0; SR2 3;
  SR3 0.
- `assets --family texture`: 1,647 targets on SA; 0 on GTA V (textures live in
  archives), unchanged.
- F62 fix verified on real data: the SR2 Gentlemen of the Row folder reports no
  components (was a false `CLEO` from `CustVehicleOther.xtbl`), while the SA
  Urbanize source still reports CLEO, ASI, IMG/DFF/TXD replacement and the
  ModLoader runtime.
- `compose --skip '*_1a.txd'` over the SA texture family reduced 1,647 targets
  to 1,643, removing exactly the four matching files.


## Health re-audit (2026-12-02, after the adapter-strategy sweep)

Every real install re-checked after the strategy migration, activation import
and UI moves:

- `doctor`: SA 0/0 (6 info), GTA IV 0/0 (9), SR2 0/0 (9), SR3 0/0 (7); GTA V
  0 errors and its two known install warnings.
- `plan-run stress-test --json`: SA 93 roots / 4,135 files, GTA IV 79 / 763,
  GTA V 18 / 78, SR2 2 / 334, SR3 6 / 6 — zero missing sources on all five.
- `conflicts stress-test --json`: SA 1 file conflict, GTA IV 162 plus its five
  external-step path collisions, GTA V 0 files plus 120 shared external-step
  targets, SR2 3, SR3 0.
- The live prepare/cleanup probe on SA (dev-linked scratch profile) materialized
  and restored its file at the strategy-computed ModLoader target; probe state
  removed, active profile `stress-test`, doctor clean.

## Health re-audit (2026-12-02, after the identity and step-decision work)

- `doctor`: SA 0 errors / 0 warnings (6 info), GTA IV 0/0 (9), SR2 0/0 (9),
  SR3 0/0 (7); GTA V 0 errors / 2 warnings — the known real install state
  (no `dinput8.dll`/`version.dll` ASI loader, `ScriptHookV.dll` missing).
- `plan-run stress-test --json`: matches the recorded plan — SA 93 roots /
  4,135 files / 1 overwrite, GTA IV 79 / 763 / 165, GTA V 18 / 78 / 2,
  SR2 2 / 334 / 3, SR3 6 / 6 / 0; zero missing sources on every profile.
- `conflicts stress-test --json`: SA 1 file conflict, GTA IV 162 plus its five
  external-step path collisions, GTA V 0 files plus 120 shared external-tool
  targets, SR2 3, SR3 0.
- `step-suggest stress-test --json`: GTA V 120/120 shared targets still
  undecided (72 defaulting to Sparky's Traffic Overhaul, 39 to Custom Muzzle
  Core Effects, 8 to Realistic Weapon Play, 1 to E.R.O); every other profile
  has no shared external-tool targets.
- Preflight warnings: SA 12, GTA IV 30, GTA V 26, SR2 3, SR3 1 — zero
  blockers everywhere (the review-gated img-pack/installer packages are
  approved or gone).

## GTA SA / Saints Row 2 findings (2026-12-02, after the F67 real-data re-import)

F67 was verified by re-importing every SA/SR2 package whose source text
mentioned incompatibility (`--refresh-roots`): `first_person_mod_fixed`,
`sa_skygfx_extended`, `rosa_evolved_june`,
`storyline_improvement-2952-v1-1766614258`,
`gentlemen_of_the_row-43-v1-9-2-1708090388` and `saintsrow2-fullmodpack`.
`sa_mixsets` stays skipped (password-protected archive). The re-imports did
persist the expected evidence — Storyline's "not compatible with other mods
that replace the main.scm and script.img files", RoSA's SAMPFuncs note and
GotR's German-version warning — and exposed the four faults below. Health
after F72: SA 86 roots / 4,136 files / 1 conflict, SR2 2 / 334 / 3
(unchanged); doctor 0 errors / 0 warnings on both; SA preflight readme
warnings 4 → 0; SR2's two `* Nude Mod` feature entries were removed by F74
below.

### F69. GPL license prose was read as installation guidance (fixed)

`saintsrow2-fullmodpack` ships `GameFiles/license.txt` (GPLv3). The text says
"Installation Information" and "fundamentally incompatible with the aim of",
so the content probe promoted it to a readme and the conflict parser persisted
"can do so. This is fundamentally incompatible with the aim of" as an
author-declared incompatibility. `is_legal_document_name` now recognises
license/licence/COPYING/GPL[v…]/AGPL/LGPL/EULA/copyright names, and both
`is_readme_name` and the content probe refuse them. Re-import: the licence
entry is gone; the two GotR lines remain. Tests: a names unit test over real
legal file names and a zip fixture proving GPL text is never probed into
readmes.

### F70. An inherited conflict named the bullet, not the rule (fixed)

GotR's install instructions list `* Nude Mod` with
`## WARNING Incompatible with German version!` in the same paragraph. The
bullet inherited the conflict, but the persisted text was only `* Nude Mod`,
which reads as if the label itself were the incompatibility. Inherited
entries now quote the declaring line:
`* Nude Mod — ## WARNING Incompatible with German version!`. F64's
heading-plus-bullets evidence is unchanged (each item still carries its own
label). Unit test covers the real paragraph shape.

### F71. Incompatibility warnings accused mods by ordinary prose and subject (fixed)

Preflight matched a conflict line against every enabled mod sharing any token
of 4+ characters. On the real SA profile that produced four false warnings:
"always start a new game … for the first time" accused
`first_person_mod_fixed` through `first`; "replace the main.scm" accused
`hd_carl_johnson_main_file-…` through `main`; and "RoSA is not compatible with
servers that …" accused `local_rosa_project_evolved` and
`proper_fixes_for_rosa_evolved` through `rosa`/`evolved`, which are the
owner's own name tokens (the sentence subject, not a target). The owner's
distinctive tokens are now excluded from matching, and `first`/`main` join the
generic vocabulary. Re-run: SA readme warnings 4 → 0; the genuine
alpha/Beta smoke case and the FusionFix/DXVK matches still pass. Tests: the
extended matcher unit test plus a regression test built from the real
sentences.

### F72. A readme's "not ModLoader" placement rule was overridden, and folder roots fragmented (fixed)

Re-importing `first_person_mod_fixed` planned source `.` →
`modloader/100_first_person_mod_fixed`, plus `FirstPersonModFix.asi` and
`Hooks.asi` at `.`, although its readme says "Extract the files to your GTA SA
folder (not compatible with ModLoader installation)." The line was stored as a
readme conflict rather than a layout constraint, so the data/models mirror
heuristic still classified the package as modloader content and the ASIs were
delivered twice. A second fault appeared on `sa_skygfx_extended`: its readme's
97%-confidence "Extract the 'SkyGfx' folder to the ModLoader folder" was
discarded as coarser than the per-file candidates that one source folder
produces when its files map to different kinds, leaving 11 file-level roots.

Both are fixed:

- `GameAdapterId::placement_veto_phrases` gives the SA adapter the phrases its
  readmes use to rule out the loader layout; after the readmes are read,
  `apply_readme_placement_vetoes` rewrites every loader-strategy candidate to a
  direct game-tree root and absorbs candidates the whole-package root already
  delivers (merging their component/notes evidence). The rewritten target
  strategy is not `game root`, which maps to the bootstrap kind and would never
  run. `first_person_mod_fixed` now plans exactly one operation `.` → `.`
  (10 files, 2.1 MB).
- When a readme names a real folder and every finer operation is one of its
  files, and any of those operations would land outside the named target, the
  sentence is applied as one folder operation and the alternative placements
  are dropped with plan warnings. If every candidate already lands inside the
  named target (a CLEO script to `CLEO/`, its text to `CLEO/cleo_text/`), the
  split is the more precise plan and still wins. `sa_skygfx_extended` re-imports
  to one root `SkyGfx` → `modloader/100_sa_skygfx_extended` (13 files).

SA plan 96 → 86 roots, files 4,134 → 4,136 (the 11 per-file operations become
one 13-file folder copy), conflicts 1, doctor 0/0 (6 info); GTA IV 79 / 763 /
165 and SR2 2 / 334 / 3 unchanged. Tests: the first_person-shaped fixture
asserts the veto, absorption and no double planning; the SkyGfx-shaped fixture
asserts one folder root, and the existing CLEO split test still passes. GTA V
and SR3 were not re-checked because their stress profiles are not available in
this environment now (`D:/GTA 5` holds mod downloads only; the SR3 install root
has no `stress-test` profile).

## GTA IV cross-kind conflict finding (2026-12-02)

### F73. A copied file and an OpenIV step could claim the same game file invisibly (fixed)

`conflicts` compared copied files with copied files, and external-tool steps
with external-tool steps, but never the two against each other. On the real
GTA IV stress profile, Rivers of Blood's OpenIV package declares it writes
`pc/data/timecyclemodifiers2.dat`, while `responsive_plus_gta_iv` and
`simple_enb` copy the same file; nothing reported the overlap. `conflicts` now
intersects physical copy destinations with the external-target inventory
(case-insensitive; archive-internal `archive::destination` labels and
ModLoader virtual paths excluded), reports each collision with both provider
sets, and preflight warns before a run. Real data: IV 1 collision (that
file), SA cross-kind 0, doctor unchanged at 0/0 (9 info); IV preflight
warnings 30 → 31. Unit test covers the real path's case difference and the
archive-target exclusion. `explain pc/data/timecyclemodifiers2.dat` on the
real profile lists the copied winner providers, the step provider and the
collision line together. Recording a decision with `step-choice` (tested
with the Rivers of Blood provider) adds `chosen` to the report and removes
the preflight warning; `step-unchoice` restores the warning and the
profile to its previous state.

## Live materialization probe for the consolidated folder root (2026-12-02)

The F72 root change was verified end to end on the real SA install with a
scratch `probe-skygfx` profile holding the imported `sa_skygfx_extended`
config. `prepare-run probe-skygfx --no-modloader-profile` materialized exactly
13 files under `modloader/100_sa_skygfx_extended`, preserving the `data/`,
`models/` and `neo/` subtrees — the single consolidated root, not the former
11 file-level operations. `cleanup-run` rolled the run back and the directory
was gone. The scratch profile, its automatic save snapshot and the journal
were removed; the active profile remains `stress-test` and doctor is 0 errors
/ 0 warnings (6 info).


### F74. A warning-shaped conflict accused every mod sharing the bullet's words (fixed)

GotR stores the conflict entry `* Nude Mod — ## WARNING Incompatible with
German version!`. Preflight matched the whole entry, so
`sr2_female_nude_standalone_1-1-1558318499` was reported as listed-incompatible
although the author's warning is about the German version, not that mod. A
stored entry that combines a bullet with a warning/note rule now matches only
the rule's object; a list-shaped rule ("These mods are NOT compatible with
this preset:") keeps the whole entry because there the bullet is the named
target. Real data: SR2 readme warnings 2 → 0 and SA stays 0; the genuine
alpha/Beta smoke case and the FusionFix/DXVK matches are unchanged. Unit test
covers the GotR entry (the standalone nude mod no longer matches, a
`german_version_patch` id still does), the list shape and plain prose. Tests
513 unit + 49 smoke; clippy 0; gate 397.


### F75. Case-variant paths were two targets, so their conflict was invisible (fixed)

The GTA IV stress profile has `simple_enb` writing
`common/data/visualSettings.dat` and `responsive_plus_gta_iv` writing
`common/data/visualsettings.dat`. On Windows those are the same file, but the
content index keyed targets by exact spelling, so `conflicts` showed two
single-provider targets and no collision. Target identity is now case-folded
(the first spelling is kept for display), which merges the pair: IV conflicts
162 → 163 (`common/data/visualsettings.dat`, winner `simple_enb` by load
order) and `explain common/data/visualsettings.dat` lists both providers.
SA (1) and SR2 (3) conflict counts are unchanged. Unit test builds two roots
whose `Data/Thing.cfg` and `data/thing.cfg` differ only by case and asserts
one conflict. Tests 514 unit + 49 smoke; clippy 0; gate 397.

## Health re-audit (2026-12-02, after the readme, conflict-identity and decision work)

Re-checked every profile whose install is present in this environment. GTA V
and SR3 are not re-checked: `D:/GTA 5` holds mod downloads only and the SR3
install root has no `stress-test` profile.

- `doctor`: SA 0 errors / 0 warnings (6 info), GTA IV 0/0 (9), SR2 0/0 (9).
- `plan-run stress-test --json`: SA 86 roots / 4,136 files / 1 overwrite,
  GTA IV 79 / 763 / 165, SR2 2 / 334 / 3; zero missing sources.
- `conflicts stress-test --json`: SA 1, GTA IV 163, SR2 3; GTA IV also reports
  5 shared external-step paths and 1 copy-vs-step file
  (`pc/data/timecyclemodifiers2.dat`), both other profiles 0. SA and SR2 counts
  are unchanged from the pre-session audit; IV rose 162 → 163 when
  case-variant destinations became one identity (`visualSettings.dat`).
- Preflight (`preflight stress-test --force`, warning lines counted): SA 12,
  GTA IV 35, SR2 5, zero blockers; readme-declared incompatibility warnings
  are 0 on both SA and SR2 after F71/F74.


### F76. Runtime/bootstrap files shipped twice were invisible (fixed)

Bootstrap roots are never copied by a run, so two enabled mods shipping the
same loader were only reported as separate "has bootstrap root(s)" warnings.
Walking every enabled mod's bootstrap roots to file destinations shows SA
ships `modloader.asi` twice (Mod Loader 0.3.7 and SA Essentials Pack) and
`vorbisFile.dll`/`vorbisHooked.dll` twice (Essentials Pack and Silent's ASI
Loader); GTA IV ships `d3d9.dll` (Simple ENB plus two FusionFix versions) and
`dinput8.dll` (three FusionFix versions); SR2 has none. `conflicts` now
reports the collisions in text, JSON (`bootstrap_collisions`) and `--by-mod`,
the profile panel lists them, and preflight warns that runs never copy these
so the user must install one provider's layer. Preflight warning counts:
SA 12 → 13, IV 35 → 36; doctor 0/0 unchanged. Unit test covers the real
case-variant file names, single-provider filtering and the recorded choice.
`step-choice` accepts a bootstrap file, records and canonicalizes the provider,
and preflight then counts only undecided duplicates: recording Silent's ASI
Loader for `vorbisFile.dll` on the real profile changed the warning from 3 to
2 collisions; `step-unchoice` restored it. Tests 515 unit + 49 smoke; clippy
0; gate 397. `explain modloader.asi` on SA and `explain d3d9.dll` on
GTA IV now list the duplicated runtime providers instead of "no content target
matched". The profile panel lists both conflict classes with a "Use N" button
per provider (full id on hover) plus a "clear" button for a recorded choice,
recording the same decision as `step-choice`/`step-unchoice`.

## Full-profile activation probe and save-history truthfulness (2026-12-02)

The SA `stress-test` profile was launched the way Play does it:
`prepare-run stress-test --activate --force` (force because five review-gated
packages are still unapproved) materialized the profile in ~2 minutes, wrote
`Profile = SAMM_stress-test` into `modloader.ini`, and created
`modloader/100_sa_skygfx_extended` with 13 files; the two img-pack packages
awaiting review were skipped with explicit messages. `cleanup-run` rolled the
whole run back: the `modloader.ini` SHA-256 returned to the recorded
`a349233d…`, the ModLoader directory was back to its 35 entries, the
skygfx folder was gone, and doctor read 0 errors / 0 warnings (6 info).

Probe side effect, recorded plainly: each `prepare-run` takes an automatic save
snapshot, and snapshots are pruned to a retention of 10. Four probe attempts
took four snapshots, so the two oldest entries were pruned:
`save-save-july-2026-1796099256` (a manual snapshot from 2026-11-30) and
`save-e2e-check-1796104329`. The live save files were never touched. All four
probe snapshots and the run journal were removed afterwards.

### F77. `saves history` listed pruned snapshots as if restorable (fixed)

Provenance is append-only, so a snapshot entry outlives its pruned directory
and `saves history` printed it identically to a live one (9 entries are
currently in that state, two of them from the probe above). `save_history` now
annotates each snapshot with `available` (directory present), and the text
output closes with the pruned count so a stale entry cannot be mistaken for a
restore point. Unit test writes one present and one missing snapshot
directory plus an observed save and asserts the annotations.

### F78. Repeated automatic snapshots evicted real save snapshots (fixed)

The activation probe took an automatic save snapshot on every `prepare-run`
attempt, including the attempt that preflight refused, and retention keeps 10
— so four unchanged snapshots pushed two older ones out (F77 context). An
automatic (`prepare-run`) snapshot now compares the current saves by name and
SHA-256 with the newest existing snapshot for the profile for the profile and
reuses it when they match, logging `save snapshot unchanged: … (reusing)`.
Manual snapshots still always create a new entry, and a changed save file takes
a fresh snapshot. Unit test takes two unchanged automatic snapshots (one
directory, same id), then changes a save and asserts a new one.

### F79. A refused prepare-run still took the automatic save snapshot (fixed)

The probe's first `prepare-run` was refused by preflight for unapproved
review-gated packages, yet it had already written a save snapshot (and the
retention accounting in F78 followed). The snapshot is now taken inside
`prepare_run`, after preflight, the launch target and materialization all
succeed but before the game starts, so a refused preflight, unresolvable
launch target or failed materialization leaves the backup directory untouched
and `--launch` cannot race the game's own save writes (a first attempt that
snapped after the spawn was
corrected). Smoke test: a profile with a missing mod config fails preflight and
leaves zero snapshots, then the same profile made valid prepares and leaves
exactly one. Unit coverage for unchanged/changed saves remains in F78.

### F80. The UI launch path never took a save snapshot (fixed)

The CLI `prepare-run` snapshotted saves, but the UI's Play button
(`materialize_and_launch_profile`) launched the game with no automatic save
snapshot at all — real use through the UI depended on remembering the manual
button. The launch path now resolves the profile's save policy and snapshots
after materialization succeeds and before the executable starts (a failed
preflight, unresolved launch target or materialization error returns first).
The snapshot uses reason `launch`, which shares the automatic-snapshot reuse
rule with `prepare-run`, so launching repeatedly without saving does not evict
older snapshots. The reuse unit test now covers the `launch` reason for the
unchanged case and `prepare-run` for the changed-save case.

## GTA IV full-profile prepare/cleanup probe (2026-12-02)

The GTA IV `stress-test` profile was materialized and rolled back on the live
install: `prepare-run stress-test --no-save-backup --force` (one review-gated
img-pack package skipped, `installation.through.fusion.overloader.part1`),
journal 27 copy/new lines, 1.7 s; `cleanup-run` took 0.3 s. Counts before →
after prepare → after cleanup: `plugins/` 3 → 9 → 3 (FusionFix, ZolikaPatch,
menu/ASI files), `update/` 260 → 260 → 260 (existing overlay files replaced and
restored), `scripts/` absent throughout. Doctor 0 errors / 0 warnings (9 info)
before and after; the probe journal was removed. This is the GTA phase's
equivalent of the SA activation probe (F79/F80 above), and `--no-save-backup`
kept it from touching save snapshots.

## Saints Row 2 prepare/cleanup probe and review state (2026-12-02)

The SR2 `stress-test` profile was probed the same way
(`prepare-run --no-save-backup --force` → `cleanup-run`). Re-imports had reset
its three img-pack mods to `needs-review`; with `--force` the run correctly
skipped all three and copied nothing, which surfaced the wording fixed in F81.
The mods were then reviewed and approved (`gentlemen_of_the_row…`,
`saintsrow2-fullmodpack`, `sr2_female_nude_standalone…` — the last has no
install roots), restoring the profile's intended reviewed state. The re-run
showed 2 roots / 334 planned files, but the live game root already held the
same content: only `juiced.ini` differed (backup + copy), 330 files were
incremental no-ops, and the package's `d3d9.dll` runtime layer was protected
(`blocked_bootstrap`, by design). `cleanup-run` restored `juiced.ini`; file
count stayed 522 before/after, doctor 0 errors / 0 warnings (9 info), no
review blockers remain, and the probe journal was removed.

### F81. `--force` wording implied review-gated mods would materialize (fixed)

The preflight override said "X is a img-pack package awaiting review; run
`review <id> approved`", which reads as if `--force` had let X run. The run
then skipped it (`blocked_review` in the journal). The message now says "this
run will skip it until you run `review <id> approved`", matching what happens;
the CLI already prints one such line per skipped mod. No behavior changed.

## Saints Row 3 (original) imports and F82 (2026-12-02)

The two `E:/Mods/sr3` archives were imported into the **original** Saints Row:
The Third install at `G:` (the `F:` install is Remastered and rejects loose
`.str2_pc` content by design; a first import into it was removed). A copy was
corrected: `Saints Row 3 - 100 Percent Save` imports to three `game saves`
manual steps with the right guidance (save files never become install roots),
and the stress profile now holds both mods.

`SR3 Female Nude` exposed F82: the readme says "Navigate pubic hair options
(Waxed or with Pubic hair) and move files into install folder", and its two
sibling folders are alternatives. Before the fix, the plan installed the six
base body/xtbl files but offered no choice at all (the pubic-hair folders were
neither roots nor options). After the fix the profile shows
`available_options: [SR3_Female_Nude_V.2/Pubic Hair, SR3_Female_Nude_V.2/Waxed]`,
the base six roots stay planned, and re-importing with
`--include "SR3_Female_Nude_V.2/Waxed"` adds that folder's two files (plan 7
roots / 8 files). The default import was restored afterwards.

The profile was also prepared and rolled back on the live install:
`prepare-run stress-test --no-save-backup --force` copied the six base files
(234 → 240 files) and `cleanup-run` restored them (back to 234); doctor is
0 errors / 0 warnings (8 info) and the probe journal was removed.

### F82. Prose alternatives beside "options" were not an option family (fixed)

`mentions_install_choices` only recognised explicit cues ("install option",
"choose one of"). The SR3 line names "pubic hair options (Waxed or with Pubic
hair)", so the two sibling folders were never offered as a choice. A line with
the word `option` next to an explicit alternative (" or ", "choose") now counts
as an install choice; the existing sibling-folder and main-payload guards still
decide which paths actually become options. Unit test builds the SR3-shaped
package (nested wrapper, both variant folders, one base file) and asserts both
option groups; real import verified as above. The other two SR3 archives and
the save package behave as before.

## Preset mixing against real configs (2026-12-02)

The E2 preset tools were exercised on the live libraries without writing:

- `preset inspect` on `simple_enb`'s `enbseries.ini` lists sections, keys,
  values and line numbers.
- `preset diff` between `simple_enb` and GTA IV Excellent ENB (Medium) reports
  the differing keys with both values and lines (e.g. `[ADAPTATION]
  AdaptationMax: base=0.8 (line 180) overlay=99.0 (line 195)`).
- `preset mix ... --only "EFFECT/*" --dry-run` selects 3 overlay values and
  writes nothing.
- `preset diff-profile` on the SA `alsoft.ini` conflict names the winner
  (nextgen weapon sounds) and the losing provider (earshotmod) with per-key
  lines/sections; `preset mix-profile ... --only "general/*" --dry-run`
  produces 4 patch operations without writing. `--only "GLOBAL/*"` correctly
  matches nothing (the file's sections are `[general]`, `[decoder]`, …).

This confirms the ReShade/ENB mixing path on real ENB and OpenAL configs; no
profile state was changed.

## Texture picking and compose against the real SA library (2026-12-02)

E3 was exercised on the live SA stress profile:

- `assets --family texture --json` lists 1,647 texture targets with their
  provider mod (`CLEO/Urbanize/_Props/Urbanize.txd`, `modloader/...` paths, …).
- `compose <out> --take "*wheel*.txd" --dry-run` selected 6 files across three
  mods (Atmosphere Interface Pack, Proper Vehicles Retex, Santa Maria Pier
  Extended) and wrote nothing.
- A real compose wrote those 6 targets plus `README.txt` and a compose
  manifest, and `--save-plan` recorded the pick as `{"picks":[{"take":
  "*wheel*.txd"}],"version":1}`. The output, manifest and plan were deleted
  afterwards; no profile changed.

That covers the texture-pack remix path end to end on real data.

## GTA V car packaging check and F83 (2026-12-02)

With no GTA V install available, a temporary stub root (`GTA5.exe`) was used
only to run the V adapter over real car archives from `E:/Mods/Gta 5/Cars`;
the root and its library were deleted afterwards. The Mercedes-Benz 300SL
archive (`[Add-on & Replace]`) classifies well: the two variant folders become
mutually exclusive options, the add-on `dlc.rpf` becomes an OpenIV step with
correct `dlcpacks`/`dlclist.xml` guidance, and the replace parts are OpenIV
steps. One defect was visible: the Replace readme's generic lines ("To install
the car go to …", "And drop the files") borrowed
`…/Add-on/x64` as their source, pointing a Replace instruction at the sibling
variant's files.

### F83. A variant readme borrowed its sibling option's files (fixed)

Option groups were only discovered after readme instructions were parsed, so
instruction source inference could not respect variant boundaries. Install
options are now discovered *before* instructions, and a readme inside one
option variant refuses a source inferred inside a different option of the same
package (sources inside its own variant, or outside every option, still pass).
Real data: the Replace readme lines now stay `unknown source` warnings instead
of naming `Add-on/x64`, while the Add-on readme keeps its own `Add-on/x64`.
Unit test builds the two-variant package and asserts both directions. Tests
522 unit + 50 smoke; clippy 0; gate 397.

### F84. A wrapped absolute readme path did not become a destination (fixed)

The Miura add-on readme wraps its destination onto the next line:

```
copy miura folder to
x:\Grand Theft Auto V\update\x64\dlcpacks
```

The line ended in "to", so the path was never associated with the copy
instruction, and the folder/`dlc.rpf` became manual steps only. Three general
pieces now handle this: a line ending in a connector (`to`, `into`, `in`,
`at`, `:`) takes the next non-empty line as its continuation; the adapter
exposes its overlay-folder and install-name vocabulary, so an absolute path in
a readme maps to the game-relative destination (drive letter and `Grand Theft
Auto V` stripped: `update/x64/dlcpacks`); and a sentence that names the folder
("copy the miura folder to …") places that folder inside the destination
(`update/x64/dlcpacks/miura`) instead of flattening its contents. Because a
literal path can name an archive-internal location (update.rpf, gta3.img), a
literal-target instruction is capped just below the auto-install confidence and
stays "needs review".

Real data: the same import now records `miura -> update/x64/dlcpacks/miura`
at review confidence (84%, below the 85% auto threshold) instead of `unknown
target`; the OpenIV `dlc.rpf` guidance is unchanged. Unit test builds the
wrapped-line package and asserts source, target and folder append.

## Scratch audit and pending owner-gated state (2026-12-02)

A leftover `refactor-probe` run from an earlier loop pass was cleared: its
`probe.dll` was already absent, `modloader.ini` already matched the pre-run
backup, and `cleanup-run` correctly refused on its hash check rather than
rewriting a file that changed after the transaction. The journal, profile,
mod config and `F:\build\refactor-probe-src` are gone.

What remains is owner-gated, not scratch: the SA install has two historical
`run-save-july-2026-*` journals (2026-11-30) that doctor lists as pending
cleanup, the real `save-july-2026` profile to restore when the stress run is
declared finished, and `F:\build\stress` (2.5 MB) to delete then. All four
in-scope installs currently have `stress-test` active (SR3 Remastered has no
active profile and is not part of the run).

### F85. Prose after a readme path leaked into the destination (fixed)

F84 mapped literal readme paths, but the tail after a path was only trimmed at
closing punctuation: a line such as `…\dlcpacks and copy the files` would have
produced a destination containing the prose. The tail now also stops at prose
connectors (` and `, ` then `, ` to `, ` into `, ` from `, ` with `, ` so `,
` for `) once a slash has been seen, then trims trailing punctuation. A
game-strategies test module covers GTA V (drive + alias, closing punctuation,
trailing prose, forward-slash path), GTA IV (`GTAIV/pc` → `pc/data`), SA
(`…\GTA San Andreas\data\maps` → `data/maps`), Saints Row (`mods/…`), and the
negatives (plain "copy the data folder", "install the scripts folder
manually"), so ordinary prose cannot invent a destination.

### F86. A bundle re-import called an existing in-place source "missing" (fixed)

The real 65-mod SA stress profile round-trips through `profile-export` /
`profile-import` semantically intact (mods, enabled flags, load order and root
overrides all equal), but the re-import reported `missing library source: 1`
for `local_rosa_project_evolved`. That mod is a package adopted in place — its
`source_root` points at the live `modloader/RoSA Project Evolved` folder, which
is outside `library/<id>/source` by design. The importer only checked the
library layout, so an existing source was announced as missing.

Import now keeps a bundled `source_root` (or `package`) path when it still
exists on this machine, counts it as `in_place_sources`, and reserves
`missing_library` for mods whose source exists in neither place. The CLI prints
`in-place sources kept: N`. The unit test exports a profile whose source lives
outside the library, removes the profile and config, re-imports, and asserts the
in-place path survives with no missing entries. Real re-run: 65 mods,
`imported 0, kept existing 65, in-place sources kept 1, missing 0`. The temp
profile and bundle were deleted afterwards. Tests 526 unit + 50 smoke; clippy 0;
gate 397.

### F87. Line pairing and "Keep mine" ignored INI sections (fixed)

Reviewing the real `alsoft.ini` conflict (winner nextgen weapon sounds,
loser earshotmod) showed both files use `[Section]` headers around their
settings. The conflict diff paired changed lines by bare key and labelled them
by key alone, and the "Keep mine"/patch-template path built `set-key` with no
section — which the patch engine applies to every matching line in the file.
A config that legally repeats a key under two sections would therefore pair
the wrong lines and rewrite every copy instead of the chosen one.

Config comparisons now track the enclosing section: uniqueness and pairing are
keyed by `Section/Key` (a bare key when the file uses no sections), lines carry
their section in text and JSON reports, and generated `set-key` operations
include the section, so a sectioned value is patched where it lives. Real
evidence: `conflicts --diff` now prints `override `general/hrtf`` and
`override `general/sources`` for alsoft, and `explain alsoft.ini
--patch-template` emits `{"key":"hrtf","section":"general",…}` instead of a
section-less operation. Unit tests cover section-scoped uniqueness, pairing and
the template/single-value documents. Tests 529 unit + 50 smoke; clippy 0;
gate 397.

### F88. Single-file install roots previewed the game-root directory (fixed)

The real GTA V stress profile has 13 install roots whose source is one file and
whose target is the game root (`Menyoo.asi`, `HeapAdjuster.asi`,
`AddonSpawner.asi`, several `.ini`/`.toml` siblings, …). `plan-run` derived a
file's destination as `target_root.join(source-relative path)`; for a
single-file root the relative path is empty, so all of them collapsed onto the
game-root directory itself. The preview therefore listed the game root as an
"overwrite", could not match `skip_files` or `winners` by the real file name,
and could not name a genuine same-name collision between two root-level files.
Materialization already copies a single-file root into the target directory
under its own name, so the preview disagreed with what a run would do.

`planned_destination` now mirrors the materializer: a single-file root's
relative path is its file name and its destination is
`target_root/<file name>`; directory roots are unchanged. Re-running the real
GTA V plan drops the bogus game-root overwrite (only the genuine `readme.txt`
collision remains) and the new unit test proves two root-level `.asi` files
with the same name collide at the file, distinct names do not, and
`skip_files: ["Shared.asi"]` counts both copies as skipped. Tests 530 unit + 50
smoke; clippy 0; gate 397.

### F89. Case-variant writes broke cleanup of a real GTA V run (fixed)

The first live prepare of the GTA V stress profile (78 files, 26.5 MB) ran
cleanly, but `cleanup-run` refused: `readme.txt changed after this transaction
(expected fnv64:5b42…, found fnv64:6cde…)`. Two mods ship that root file —
`8167ab-gtav.resourceadjuster` as `readme.txt` and
`inter_preset_for_extended_camera_settings` as `ReadMe.txt`. Windows resolves
both spellings to one file, but the journal recorded them as distinct
destinations: the first write logged `new=…readme.txt`, the second (dest now
existing) logged `backup=…ReadMe.txt` of the intermediate copy plus its own
`copy=` hash. Rollback then checked the created file against the *first* copy's
hash and refused to delete it — and even without the guard, the recorded backup
would have restored the intermediate bytes as a stray file.

Rollback now keys destinations by a case-folded identity (forward slashes,
lowercase, matching the content index): only the first record for an identity
decides the action (a later backup of a transaction-created file is dropped),
and `copy=` hashes are stored per identity with the last write winning, so the
hash guard checks the state the transaction actually left. Re-running
`cleanup-run` on the same journal completed: the GTA V root returned from 75 to
51 files, `menyooStuff/` was removed, and neither `readme.txt` nor `ReadMe.txt`
remained. The probe journal and its backup set were removed afterwards. Unit
tests cover both directions (created-then-rewritten → deleted; original backed
up then rewritten → original restored). Tests 532 unit + 50 smoke; clippy 0;
gate 397.

### F90. Single-file install roots were rewritten on every run (fixed)

The directory copy path skips a destination that already holds the source
bytes, but the single-file path (root-level `.asi`/`.ini`/`.toml` roots) did
not: it backed up and re-copied even when nothing had changed. The GTA V stress
profile has 13 such roots, so a repeat `prepare-run` was not incremental for
them and an adopted file in place would have been copied onto itself.

`apply_single_file_with_journal` now runs the same
`destination_is_identical` check as the tree path before staging, backing up or
writing. Real evidence: two consecutive `prepare-run stress-test --force
--no-save-backup` runs on the live GTA V profile; the second run's journal held
3 state lines instead of 153, all three from the genuine `readme.txt`/
`ReadMe.txt` collision between two mods (that collision still rewrites the file
twice within a run because each provider's copy is applied in load order, but
the final bytes are unchanged). `cleanup-run` on both journals restored the
root to 51 files, removed `menyooStuff/` and both readme spellings; journals,
backup sets and plan/probe files were removed. Unit test covers the identical
and changed cases for a single-file root. Tests 533 unit + 50 smoke; clippy 0;
gate 397.

### F91. plan-run counted files a run never copies (fixed)

`plan-run` iterated every enabled install root and counted every file, but a
run refuses to materialize three classes: bootstrap roots (loader DLLs, the
ModLoader runtime), loader-proxy/executable file names inside ordinary roots,
and save data (the adapter's save-file names). It also counted files belonging
to packages still marked `needs-review`, which a forced run skips entirely. The
preview therefore overstated the work, listed runtime layers as installable,
and could report conflicts a run would never create.

The plan now mirrors materialization: review-blocked packages, bootstrap roots,
runtime-layer files and save files are excluded from `total_files`,
`total_bytes` and overwrite detection, and reported as separate
`review_blocked_files`, `runtime_files` and `save_files` counters (text and
JSON). The predicates are the copy engine's own (`is_runtime_layer_file`,
`is_save_file`), exposed through planning so the preview cannot drift from the
guard.

Real data: GTA IV 763 files → 21 planned, 742 held by `needs-review`
img-packs, 0 runtime (FusionFix/ENB bootstrap roots belong to those packages);
GTA V 78 → 77 planned with 1 runtime file (a loader DLL inside an ordinary
root); SA 2,999 planned with 8 runtime files and 1,129 held by unapproved
packages. Unit test covers a runtime DLL in an ordinary root, a bootstrap root,
an SA save file beside a script, and a needs-review package. Tests 534 unit +
50 smoke; clippy 0; gate 397.

### F92. plan-run could not tell what a repeat run would skip (fixed)

The preview counted every planned file as a copy even when the destination
already held identical bytes, which materialization skips. On a real install
that overstates the work dramatically: while the GTA V stress profile was
materialized, `plan-run` reported 77 planned files although a repeat run would
rewrite only the one genuine `readme.txt` collision (the winner's copy is
identical; the losing copy replaces then is replaced).

`plan-run --check-identical` hashes each destination through the copy engine's
own `destination_is_identical` (size-cached, so a repeat preview re-stats rather
than re-reads) and reports `identical_files` (a run skips them) and
`existing_files` (the run backs them up and replaces them) in text and JSON.
Without the flag the counters stay zero, so an unverified destination is never
claimed identical; the default preview remains cheap.

Real evidence, GTA V while materialized: `planned 1, identical 76,
existing 1, runtime 1`; after `cleanup-run` the root returned to 51 files and
the probe journal/backup set were removed. Unit test covers an identical, a
changed and an absent destination through both entry points. Tests 535 unit +
50 smoke; clippy 0; gate 397.

### F93. The profile list showed every legacy profile twice (fixed)

The real SA state folder carried header-only `.profile` files from an older
format (`version=1`, `name`, `created_unix`) beside the modern `.json`
profiles: `default` and `vanilla-plus` each existed in both forms, so
`profiles` printed `default` twice and listed two names no command can load
(only `.json` profiles are read). The listing now includes only `.json`
profiles and prints `ignored N legacy .profile file(s); only .json profiles are
listed and loadable`, so the list matches what the manager can actually open.
Unit test covers a shadowed legacy header and a legacy-only name. Tests 568
unit + 50 smoke; clippy 0; gate 397.

### F94. A root readme's "extract the folder X" resolved to an option's namesake (fixed)

Proper Fixes (the real 583-file, 1.5 GB SA package) ships `Proper Fixes/` at
the package root and several option variants that each contain another
`Proper Fixes/` folder. Its root readme line 14 says `Extract the folder
"Proper Fixes" to your ModLoader folder`, and the dry run proposed
`(optionals)/(optional - Avery and Candy neon and anim)/Proper Fixes` — an
option variant the readme never names — because source inference kept the
longest matching candidate path. The quoted name also meant only the
root-level candidate matched at all (the quote turned the name into two
tokens), so the readme-relative answer was never considered.

Inference now distinguishes a written-out path from a bare folder name. A
multi-segment path that appears in the line still wins by specificity. A bare
name is resolved beside the readme that says it; when same-named folders exist
and none is beside the readme, no source is claimed (the instruction stays
`unknown source` for review) instead of picking one by path length. Quoted and
single-quoted names match as names. Real evidence after the fix: fresh
`analyze` of the imported source reports `copy 97% Readme (or die).txt:14 —
source: Proper Fixes, target: modloader` (previously the option path), while
the optionals readme's own object.dat instruction still resolves
`(optionals) -> modloader`. Unit tests cover root-vs-nested, beside-the-readme,
ambiguous namesakes and written-out paths. The three new tests pushed
`part_04_tests_02.rs` past the 1500-line trigger, so they live in
`part_04_tests_01.rs` (1,049 lines); the gate stays at the 397 baseline.
Tests 574 unit + 50 smoke; clippy 0; gate 397.

### F95. A loader proxy inside a modloader root was planned into a folder the game never reads (fixed)

The real Ethmods ENB preset maps its `-Main` folder to
`modloader/100_1604209571_ethmods_graphics_preset`, so `bootstrap-plan`
reported the preset's `d3d9.dll` missing at
`modloader/100_…/d3d9.dll` and `bootstrap-install` would have copied it there.
Windows finds a loader-proxy DLL beside the executable; a copy under
`modloader/<mod>/` is never loaded, so the plan and the install were both
misleading. The install note itself says "Copy the contents the -Main in your
GTA San Andreas" — the game root.

The shared `plan_bootstrap_files` (used by `bootstrap-plan`,
`bootstrap-install`/`-status`, doctor, the completion gate and support
bundles) now gives every runtime-layer file its basename at the game root and
says why in the reason column; bootstrap-root files that are not loader
proxies keep their mapped destination. Real evidence after the fix: SA's plan
reads `1604209571_ethmods_graphics_preset: d3d9.dll [missing] <- …\-Main\d3d9.dll`
instead of the modloader path, while IV's FusionFix and GTA V's ScriptHookV
entries stay at the root they already had. Unit test maps a `-Main` folder to
`modloader/100_x` and asserts the proxy lands at `d3d9.dll` with its config
left out of the runtime plan. Remaining limitation (next step): the rest of
this ENB package is still routed to modloader or manual placement, so the
preset's ini/fx files need the same package-level placement review; the
runtime installer alone does not make ENB run. Tests 575 unit + 50 smoke;
clippy 0; gate 397.

### F96. A readme that places a folder in the game folder was diluted into file-level splits (fixed)

After F95, the real Ethmods ENB preset still did not install as its author
intended. The package ships `-Main/` (enbseries.ini, enblocal.ini,
`enbseries/…`, `data/timecyc.*`, a proxy `d3d9.dll`) and its `Installation.txt`
says `Copy the contents the "-Main" in your GTA San Andreas`. Four separate
gaps kept that from becoming one game-root install:

1. The name was quoted and, in the real file, surrounded by lossy-decoded
   characters (`�-Main�`); the token matcher saw `�-main�`, not `-Main`.
2. `normalize_readme_line` turns `-` into a space, so even a clean `-Main`
   appeared as `main` and matched no candidate.
3. `has_line_path` matched a one-word candidate as a substring, so `Mod`
   matched inside `modloader`; this could outrank the correct source and did for
   wrapper-shaped packages.
4. "in your GTA San Andreas" named the game, not the root; the root phrase
   list only knew "game folder"/"gta sa folder" forms.

Parsing now trims punctuation at word edges, compares a candidate's *words*
(`-Main` → `main`) against normalized prose, matches multi-segment paths only
as paths (never a one-word name as a substring), and accepts the detected
game's own display-name aliases (`GTA IV / EFLC` → `gta iv`, `eflc`) as the
install folder unless a path separator follows. A high-confidence placement
sentence for a folder the detector mirrored into the loader now collapses that
folder's split candidates into one whole-folder root at the game root;
loader-proxy DLLs stay out of the ordinary file list (F95 plans them at the
root), so the folder root keeps the right kind and the run copies the tree
with its relative subpaths intact (`-Main/data/timecyc.dat` → `data/timecyc.dat`).

Real evidence: `import … --refresh-roots` on the stress profile produced one
root `-Main -> . (asi)` (previously three single-file roots, before that a
`modloader/100_…` mirror); manual payloads fell from 42 to 1 (`-Extra`, a
genuine option folder); `plan-run` reports `[49] -Main -> . (asi): 44 file(s),
4.7 MB`; `bootstrap-plan` still names `d3d9.dll` at the game root. The profile
kept its 65 entries, one ethmods entry enabled, and `review: auto`. Unit tests
cover quoted/lossy names, the hyphen-word form, game-name aliases,
subfolder-after-name rejection, and the collapse to one root that excludes the
proxy. Tests 578 unit + 50 smoke; clippy 0; gate 397.

### F97. A readme's payload folder was reported as the destination wrapper (fixed)

The real Real Vehicle Sounds II package ships `to modloader/GTA VEHICLE
SOUNDS/` and its readme says `Put "GTA VEHICLE SOUNDS" to "modloader" folder`.
The parser reported the source as `to modloader` — the wrapper folder — because
a name-only match beside the readme outranked the nested payload, and the
wrapper's name contains the destination words. Copying the wrapper happened to
land the files under `modloader/GTA VEHICLE SOUNDS/`, but the instruction no
longer said what the author said.

A naïve "longest name wins" rule was rejected by the existing SkyGfx fixture:
its paragraph says `Extract the "SkyGfx" folder … Place "skygfx.asi" in the
game folder`, so the longer `skygfx.asi` match would dismantle the author's
one-folder root. The ordering that fits both is positional: among bare-name
matches, the name that appears first in the normalized line is the source —
prose names the payload before its destination. Equal positions fall back to
the folder beside the readme, then to a single match, else unknown.

Real evidence: `analyze` now reports `source: to modloader/GTA VEHICLE SOUNDS`
for line 5 (previously `to modloader`), the SkyGfx test still plans one folder
root, and the Ethmods `-Main` placement is unchanged. The stored root for the
sounds package was already correct, so this is an attribution fix rather than
a plan change.

Observed limitation (next step): `proper_vehicles_retex` line 23 is a
Portuguese recommendation ("it is recommended to lower this folder's
priority"), yet it is recorded as a 97% copy instruction: the parser reads the
verb and location from the whole paragraph, which also contains the real
install sentence. The duplicate names the same source and target as the real
instruction, but the evidence line is wrong. Requiring the instruction line
itself to carry the verb or a path — while still supporting wrapped lines —
is the next parser change. Tests 579 unit + 50 smoke; clippy 0; gate 397.

### F98. A tutorial URL made an advice line a 97% install instruction (fixed)

F97 recorded the real `proper_vehicles_retex` line 23 as a false 97% copy
instruction and guessed that the line inherited its verb from the paragraph.
The verb was on the line (`instalar novos veículos`), but the source and
target were not: the next line is a MixMods tutorial URL containing
`modloader-gta`, and paragraph context reads adjacent non-blank lines. The URL
became the destination, and the target-based source fallback then picked the
package's `ECG - VehicleTXD` folder. The line was recorded as
`ECG - VehicleTXD -> modloader` at 97% — a duplicate of the real install
sentence with the wrong evidence and wrong attribution.

`normalize_readme_line` now drops whole URL tokens (`http://`, `https://`,
`www.`) before any instruction matching. A URL is a link, never an install
path, and its words ("modloader", "dlcpacks") must not be read as a
destination. The raw line remains the instruction evidence.

Real evidence: the same line now reports 47% with no source or target
(previously 97% with `ECG - VehicleTXD -> modloader`); the real instruction on
line 14 still resolves `Proper Vehicles Retex -> modloader` at 97%; Proper
Fixes and the Ethmods `-Main` placement are unchanged. Unit tests cover the
normalizer and an advice line followed by a tutorial URL, which must stay
below the auto-install threshold. (The English readme's "It's recommended…"
line still records an `optional` insight at 62%, which creates no install
root; treating recommendation wording as advice rather than an optional
component remains a possible refinement.) Tests 581 unit + 50 smoke; clippy 0;
gate 397.

### F99. There was no way to preview an import's roots before writing them (fixed)

Adopting planner corrections meant running `import <package> --refresh-roots`
blind: the analysis and plan were computed only inside the import, after the
library extraction and state writes. The Ethmods re-import (F96) was the first
time this mattered enough to be uncomfortable — a wrong planner change would
have been adopted before it could be seen.

`import <package> --dry-run` now runs the identical analysis, refusals and
`build_install_plan` as a real import, prints the plan (operations, kinds,
file counts, notes, warnings) and writes nothing: no extraction, no `mod.json`,
no profile edit, no state directory. A real import and a preview share one
`prepare_import`, so they cannot disagree about the roots.

The first real dry run also exposed a diagnostics bug: when the detector's
operation already landed at the readme's destination but with a different
target *kind* (ASI vs direct-managed at the game root), the readme operation
was reported as "package layout sends -Main to  instead of ." — an empty path
and a false conflict. Confirmation now compares the destination root, not the
kind label, so the same plan says "readme instruction confirms package layout"
and attaches the readme notes.

Real evidence: `import F:/build/preview-test.zip --game <SA> --profile
stress-test --dry-run` printed `-Main -> <game root>, kind: asi, files: 2` and
"readme instruction confirms package layout", left the stress profile file
byte-identical, and removed no state; unit test asserts `prepare_import` plans
the folder root and creates no state directory. Tests 582 unit + 50 smoke;
clippy 0; gate 397.

### F100. A dry-run audit found two readme-attribution plans that would have installed the wrong thing (fixed)

Used the new `import --dry-run` to audit every SA package with a modloader root
(48 mods). Thirteen previews matched their stored roots; thirty-three differed,
mostly because stored configs predate planner changes (priority-prefixed
`modloader/100_<id>` folders, ASI-at-root classification). Two were real
misplacements, not stale plans:

1. **SkyGfx Extended**: `Readme (ORIGINAL).txt` is one long unbroken paragraph.
   Line 10 ("use a DLL/ASI loader … place the inis into the same directory")
   inherited the target `data` from a sentence much later in the block ("place
   colorcycle.dat into your data directory"), so the preview planned the whole
   13-file `SkyGfx` folder into the game's `data/` directory at 97%. The
   paragraph is now used for source/target inference only when it is a short
   installation thought (≤400 normalized characters); a long block contributes
   only the line and its wrapped continuation. Real evidence: the preview now
   plans `SkyGfx -> modloader/100_sa_skygfx_extended`, matching the author's
   "Extract the SkyGfx folder to the ModLoader folder"; the compact two-line
   fixture ("Copy the files." / "Destination: CLEO folder.") still fuses.
2. **Mod Loader**: its own `.data/CHANGELOG.md` line "* CLEO files aren't
   copied and pasted anymore, they're injected into CLEO.asi searches" became a
   97% copy of the entire `modloader` folder (34 files, 6.1 MB) into `CLEO/`.
   Changelog, release-notes, history and news documents are now excluded from
   instruction parsing (they remain readme documents). Real evidence: the
   preview no longer contains the CLEO operation; it lists `modloader.asi` and
   `modloader/.data` as the package's actual roots.

No stored roots were refreshed during the audit: the remaining differences are
planner-version drift that needs per-package review. Recorded next steps: the
Mod Loader's own `modloader.asi` should be bootstrap content at the game root
(its readme line 17 says so), but the detector routes it into
`modloader/<mod>`; and generic usage prose ("To install a mod in Mod Loader…")
still parses as copy lines, though those resolve to the same loader folder and
did not change a plan. Tests 584 unit + 50 smoke; clippy 0; gate 397.

### F101. The ModLoader ASI was planned inside the loader folder it creates (fixed)

F100's audit left one recorded issue: the Mod Loader package's own
`modloader.asi` previewed into `modloader/100_mod_loader_…`. The detector had
an explicit rule that any `.asi` whose path contains "modloader" is ModLoader
content, and it ran before the runtime-layer detector that sends known loader
files to the game root. That destination cannot work: the ASI loader must find
the ModLoader ASI at the game root before `modloader/` can do anything.

`modloader.asi` now belongs to the runtime loader list, and the runtime-layer
check runs before the ModLoader-content check. Nested mod ASIs are not named
`modloader.asi`, so they still route to loader content; the rule is about the
loader file itself, not a package. Real evidence: the Mod Loader preview now
reads `modloader.asi -> <game root>, kind: bootstrap` plus
`modloader/.data -> modloader/100_…`, and SA Essentials places `modloader.asi`,
`vorbisFile.dll` and `vorbisHooked.dll` at the root. Because `F95` already
sends runtime files to the root, bootstrap plans and installs agree without a
second rule. The risk text now says "loader/proxy runtime files" instead of
"DLL files", since one of them is an ASI.

Tests: the detector test asserts `modloader.asi` is a game-root candidate, and
an analysis/build test asserts the plan's loader operation targets the root and
never its own `modloader/` folder. Tests 585 unit + 50 smoke; clippy 0;
gate 397.

### F102. A loader's usage prose was read as this package's install instructions (fixed)

The Mod Loader readmes and their copies under `modloader/.data` document how to
install *any* mod ("To install a mod in Mod Loader…", "The usage is simple…",
"…an easy way to install and uninstall your modifications", Portuguese
equivalents). Each sentence became a 97% copy instruction from `modloader` to
`modloader` — six per readme set — polluting the review insights even though
the plan ignored them because the package layout was more specific.

`has_generic_install_guidance` now recognizes loader usage prose: "install and
uninstall", "instalar e desinstalar", "install a mod", "instalar um mod",
"usage is simple" and "deseja instalar". Real evidence: the Mod Loader analyze
now reports only the two real placement sentences (line 17, "extract
modloader.asi and modloader folder into your game directory", at 97%; line 23's
scripts variant at 78%), where it previously emitted six usage-line copies per
readme. Proper Fixes' three auto-proposals and the Ethmods `-Main -> .` placement
are unchanged.

Correction (F103): line 17's target `modloader` is right, not a mislabel. The
folder keeps its name under the game root (`<root>/modloader/...`); a bare `.`
would flatten its contents into the root. No target-precedence change was
needed. Tests 586 unit + 50 smoke; clippy 0;
gate 397.

### F103. A multi-folder drag-and-drop sentence installed models/ into data/ (fixed)

F102's recorded refinement turned out to be false: the Mod Loader sentence
"extract modloader.asi and modloader folder into your game directory" should
target `modloader`, not `.` — the folder keeps its name under the game root,
and a bare `.` would flatten its contents into the root. An attempted
target-precedence change broke the existing CLEO fixture, so it was reverted;
the loader-usage regression test now pins the `modloader` target and explains
why.

Auditing the remaining drift found the real defect instead. The real HD CJ
package says `Drag and drop "models,anim,data" folders into your GTA SA
directory` — one sentence with three sources. The parser picked `models` as
the source and the sibling name `data` as the target, planning the 224 MB
models folder into `data/`. A sentence naming several asset folders is now
recorded for review with no source or target (confidence at the review
threshold, reason "the sentence names 3 asset folders; map each folder
explicitly"), so it cannot auto-apply. Real evidence: the line is 60%
`needs review before use: unknown source -> unknown target`, and the plan falls
back to the package layout (`. -> modloader/100_1499718013_hd_cj`, 5 files,
227.1 MB) instead of `models -> data`.

Multi-source support landed as F104: such a sentence now expands into one
root per listed folder rather than only refusing to guess. Tests 587 unit + 50 smoke; clippy 0;
gate 397.

### F104. A multi-folder sentence now expands into one root per folder

F103 left "expand models,anim,data into one root per folder" as the next step.
A sentence naming several asset folders now produces one copy instruction per
folder, each with its own resolved source and destination:

- Destination: a loader word named by the sentence (`modloader`, `CLEO`)
  applies to every folder; a game-root phrase (`your GTA SA directory`) means
  each folder keeps its own name under the root; no readable destination keeps
  the line review-only.
- Source: each folder name resolves against the package's own candidate paths,
  preferring the folder beside the readme and then the shallowest match.
- All-or-nothing: if any named folder cannot be resolved in the package, the
  expansion is abandoned and the single review-only instruction from F103 is
  kept, so a partial list never drops the unlisted files silently.

Real evidence: HD CJ's "Drag and drop \"models,anim,data\" folders into your
GTA SA directory" now yields three 97% instructions — `models -> models`,
`data -> data`, `anim -> anim` — and the dry-run plan reads
`models -> <game>/models` (1 file, 224.2 MB), `data -> <game>/data` (2 files,
48.8 KB) and `anim -> <game>/anim` (1 file, 2.2 MB), instead of the F103
`models -> data` misplacement. The package's `text/american.gxt` and attached
save files are not named by that sentence, so they remain manual payloads
rather than being invented. The expansion is a package-format-neutral readme
reading (any package whose readme lists several asset folders), not a mod rule.

The added branch pushed the instruction collector past the nesting limit, so
the per-document line loop moved into `readme_document_instructions`; gate is
back at the 397 baseline. Tests 588 unit + 50 smoke; clippy 0.

### F105. A superseded readme in the same package overrode the current instructions (fixed)

Enterable Hidden Interiors ships its current readme ("Extract the folder
"Enterable Hidden Interiors" to your Modloader folder") plus a
`Readme (original).txt` from an older layout: "Drag all files from the 'GTA San
Andreas' folder to the root game folder" and "Run the 'INSTALL - EHI.bat' file
located in the root game folder". Both stale sentences parsed at 97% and split
the package: the CLEO scripts went to `CLEO/`, and the whole folder was planned
to the game root instead of the author's ModLoader folder. A folder named `GTA
San Andreas` does not exist in this package (the quote names the old layout),
and the `install` in `INSTALL - EHI.bat` was read as an install verb.

Two general readme rules now apply:

- A quoted folder name ("the 'GTA San Andreas' folder") must exist in the
  package. If it does not, the sentence is recorded for review with no source
  or target instead of borrowing an unrelated folder; a quoted name after a
  destination preposition ("to \"modloader\" folder") is a destination and is
  not treated as a source. Several quoted sources in one sentence are left for
  review rather than guessed.
- A line telling the reader to run a batch/shell installer (`.bat`, `.cmd`,
  `.ps1`, `.sh` with run/execute/executar/ejecutar) is a manual step, not a
  copy; the manager never runs scripts and its filename is not a verb.

Real evidence: the Enterable Hidden Interiors preview now has one operation,
`Enterable Hidden Interiors -> modloader/100_enterable_hidden_interiors`, and
only one 97% instruction, matching the current readme. The stale "drag all
files" sentence is 60% review-only; the `.bat` sentence contributes nothing.
Regression checks: Real Vehicle Sounds' `Put "GTA VEHICLE SOUNDS" to
"modloader" folder` still resolves `to modloader/GTA VEHICLE SOUNDS ->
modloader`, and SkyGfx's `Extract the "SkyGfx" folder…` still targets
`modloader`.

Boundary: quoted-folder recognition checks the English words "folder" and
"directory"; a Portuguese `pasta` suffix is not yet covered (the real Portuguese
readme in this package still parses through its normal folder-name token, which
is correct here). Moving the stale-readme test into `part_04.rs`'s test block
keeps the analysis test parts under the 1500-line trigger (1499 and 1496
lines). Tests 590 unit + 50 smoke; clippy 0; gate 397.

### F106. A dry run could show the plan but not whether it differed from the stored roots

`import --dry-run` (F99) printed the plan, but the question that actually
matters before `--refresh-roots` is whether the stored mod.json would change.
The preview now reads `state/mods/<id>/mod.json` (when it exists), normalizes
both sides (case-folded, forward slashes, game-relative targets) and prints
`roots: match the stored config`, `roots: new package`, or a diff of added,
removed and changed (same source, different target) roots.

Real evidence against the stress profile: the Mod Loader package reports
`roots: match the stored config`; Enterable Hidden Interiors reports
`changed: enterable hidden interiors: modloader/enterable hidden interiors =>
modloader/100_enterable_hidden_interiors` (the old folder-name style vs the
current priority-prefixed sandbox); HD CJ reports `added: anim -> anim`,
`added: data -> data`, `added: models -> models`, `removed: . ->
modloader/100_1499718013_hd_cj` — exactly the F104 expansion. Unit tests cover
added/removed/changed, identical roots, and path normalization.

The comparison is read-only and side-effect-free; no stored config was
refreshed. Tests 592 unit + 50 smoke; clippy 0; gate 397.

### F107. An "(old)" folder installed with the current build by default (fixed)

The real Combat Improvement and Melee Overhaul package ships its current
payload plus an `(old)` folder holding functions from previous versions. Its
readme says the old functions are optional ("Não é necessário, mas se você
deseja funções das versões antigas do mod, instale-as da pasta "(old)""), but
the preview planned `(old)` into the same ModLoader folder as the current
build: `(old) -> modloader/100_combat_…` (6 files) beside the current 6 files,
so both generations would land together.

A folder named exactly a superseded-version word (`Old`, `(old)`, `Older`,
`Previous`, `Outdated`, `Legacy`) is now an option group, like "Optional" and
"Recommended": skipped by default and included with `--all-options`. A
versioned reference tree (`Old Versions`, `Old ver. 1.9.3`) and a `Backup`
folder stay documentation, not choices; a longer name such as `Old Town
Textures` is ordinary content. The rule is name-based and package-format
neutral, not tied to this mod.

Real evidence: the default dry run now lists `(old)` under "skipped selectable
options" and plans only the current folder plus its CLEO script; the same
preview with `--all-options` includes `(old)` as a third operation targeting the
same ModLoader folder, matching the readme's optional offer. Unit test covers
`(old)`/`Old` as options and `Old Versions`/`Old Town Textures` as not.
Tests 593 unit + 50 smoke; clippy 0; gate 397.

### F108. A translation container installed by default with the wrong shape (fixed)

Myths Maker ships a `(translation)` folder holding `(en - default)` and
`(pt-br)` language folders (CLEO `.fxt` text). The preview planned the whole
container into `CLEO/cleo_text`, which would create
`cleo_text/(en - default)/…` subfolders — CLEO text is loaded flat — and put
both languages in place at once. The English readme never mentions translations;
they are additional language choices.

A folder named exactly `Translation`/`Translations`/`Localization`/
`Localisation`/`Tradução`/`Traduções`/`Traducao`/`Traducoes`/`Languages`/`Lang`
is now an option group: skipped by default and listed as a selectable option,
like Optional and (old). Real evidence: the default Myths Maker dry run lists
`(translation)` under "skipped selectable options" and plans only the
`Myths Maker` folder; the same preview with `--all-options` includes the
translation operation.

Recorded next step: language-level roots — split the container into one option
per language folder and copy that language's files directly into `cleo_text`
(flat), instead of copying the container with its language subfolders. Until
then, selecting the option keeps the pre-existing flat-container behavior.
Tests 594 unit + 50 smoke; clippy 0; gate 397.

### F109. Translation languages now install as flat per-language choices

F108 stopped a translation container from installing by default, but selecting
it still copied `(translation)/(en - default)/text.fxt` and the Portuguese
sibling as subfolders under `CLEO/cleo_text`, a layout CLEO does not read.
A translation container with two or more immediate language folders is now
split into one candidate per language; each is an option, and selecting it
copies that language's files directly into `CLEO/cleo_text`. The container
itself drops out of the option list because it no longer names a source. A
container with a single child keeps the F108 behavior (there is no choice to
make).

Real evidence: Myths Maker's default dry run lists exactly
`(translation)/(en - default)` and `(translation)/(pt-br)` under "skipped
selectable options"; `--all-options` plans
`(translation)/(en - default) -> CLEO/cleo_text` and
`(translation)/(pt-br) -> CLEO/cleo_text`, each with 1 file and the note
"language folder of (translation)". A workspace-level test builds a synthetic
package, asserts the language folders are options, that the default plan skips
them, and that selecting English installs one file flat into `cleo_text`.

The split helpers live in `part_03.rs` and `part_04.rs` is exactly 1500 lines
after the move; gate stays at 397. The import tests that had drifted outside
their `mod tests` block were moved back inside. Tests 595 unit + 50 smoke;
clippy 0.

### F110. A base pack the readme instructs was treated as an optional alternative

ESRGAN Original Peds Vary ships the 149-file base pack, a two-file
`(alt - bmydj v2)` texture variant, and a two-file `(chars)` pack. The base and
the alt share one file name (`bmydj.txd`), so the shared-payload heuristic
grouped them as mutually exclusive alternatives; the base became an option
while the alt was skipped by default. With no option selected, the preview
installed only `(chars)` (2 files) and not the base pack (149 files) even
though the readme explicitly says `Extract the folder "Original Peds Vary" to
your Modloader folder`.

A high-confidence readme instruction that quotes its source folder now
overrides a shared-payload option grouping for that exact source — but only
when the package has exactly one such instructed source and the sentence
really quotes the folder. Prose that describes choices ("Navigate pubic hair
options (Waxed or with Pubic hair)…") quotes nothing, so the existing prose
alternative test still marks both siblings as options.

Real evidence: the default dry run now plans `Original Peds Vary` (149 files)
plus `Original Peds Vary (chars)`, with `(alt - bmydj v2)` remaining a skipped
selectable option; previously only `(chars)` was planned.

Recorded next step: selecting the alt beside the base is still ineffective for
the one shared file, because candidate operations apply in source order
`(alt - …)` sorts before `Original …`, so the base overwrites the alt's
`bmydj.txd`. Ordering an overlay after the pack it overlays is the next
load-order-of-operations slice. Helpers moved to `part_03.rs`; `part_04.rs`
stays at exactly 1500. Tests 595 unit + 50 smoke; clippy 0; gate 397.

### F111. A selected overlay copied before its base and lost its shared file

F110 stopped the readme's base pack being hidden by the alternative grouping,
but selecting the `(alt - bmydj v2)` overlay beside it still did nothing for
the one shared file: operations apply in source order, and `(alt - …)` sorts
before `Original …`, so the base copied last and overwrote the alt's
`bmydj.txd`. The same applies to any small alternate texture shipped beside a
larger base pack.

Within one install target, a candidate that shares destination-relative files
with another and ships fewer files is now treated as an overlay and sorted
after the candidates it overlays; unrelated candidates and true alternatives
(same file counts, no direction) keep their existing order. The comparison is
destination-relative (source prefix stripped) and scoped to the same target
strategy, so it applies to ordinary modloader or direct roots without
inventing cross-target rules.

Real evidence: ESRGAN Original Peds Vary with `--all-options` now plans
`Original Peds Vary`, `Original Peds Vary (chars)`, then `(alt - bmydj v2)` —
the alt last, so its `bmydj.txd` wins while the base's other files remain.
Previously the alt was first and the base overwrote it. A workspace test builds
a three-file Base and a two-file Alt sharing one name, selects both, and
asserts Base precedes Alt in the plan.

Boundary: this orders copies within one package. Two true alternatives both
selected with `--all-options` still resolve by their existing order (last
wins), unchanged. Tests 596 unit + 50 smoke; clippy 0; gate 397.

### F112. Selecting a language folder did not select the folder's contents

The real Improved Streaming package offers the same mod under `EN/` and `PT/`
language trees. Both language folders are option groups, so every source under
them is optional; but the "included" check compared each candidate source
against the option list exactly. `--all-options` included `EN`, `EN/(settings)`
and the Portuguese leaves, yet no source equalled `EN`, so the whole English
tree (including `EN/Improved Streaming/ImprovedStreaming.SA.asi`) was skipped.
The Portuguese side installed only because `PT/Improved Streaming` was itself
an option entry.

Option selection is now ancestry-aware: an include selects a source when it is
the source or a parent folder of it, and the rule is used for manifest roots,
readme operations, split operations and ordinary plan operations. Selecting a
language or option container selects its subtree, which is what the option list
promises; choosing a nested path still selects only that path.

Real evidence: the default preview still plans nothing because no language is
chosen (the package is a language choice), while `--all-options` now plans
seven English operations — `EN/(settings)/0…6` and `EN/Improved Streaming` —
plus the Portuguese trees; previously only Portuguese installed. A workspace
test builds an EN/PT package, asserts the default plan is empty, and that
including `EN` installs the English child and nothing from `PT`.

Boundary: including a container intentionally includes every nested option
under it; a user who wants one nested variant lists that path instead.
Tests 597 unit + 50 smoke; clippy 0; gate 397.

### F113. Two stored plans still carried the old literal "modloader" target (refreshed)

Several stress configs predate the priority-prefixed ModLoader target. Two were
refreshed after their previews showed the only difference was the stale target:

- Enterable Hidden Interiors: `modloader/Enterable Hidden Interiors modloader`
  became `modloader/100_enterable_hidden_interiors`; the readme's one-folder
  ModLoader placement is unchanged (F105). The new analysis classifies the
  package as `img-pack` (loose `models/gta3.img/*` content), so the shape
  changed from the legacy config's none and the merge correctly reset the
  package to `needs-review` — the stress gate now lists 7 awaiting-review
  packages instead of 6. That is the review gate doing its job, not an error.
- ESRGAN Original Peds Vary: `modloader/Original Peds Vary modloader` became
  `modloader/100_esrgan_original_peds_vary`. The refresh excluded
  `Original Peds Vary (chars)` so the profile keeps its previous intent (base
  pack only); the alt remains a selectable option.

Evidence: both dry runs now print `roots: match the stored config`; the profile
still has 65 entries with both mods enabled at load orders 6 and 7, their
reviews (`needs-review` and `auto`) and notes intact; `plan-run` plans 150 files
for the peds base at its new sandbox and 0 for Enterable Hidden Interiors
because it is review-blocked. No other configs were refreshed — the remaining
preview differences need the same per-package review before adoption.

### F114. Two more plans were a pure ModLoader sandbox rename (refreshed; one adopted package deliberately kept)

A relaxed pass over the remaining drift found packages whose preview differs
from the stored config only by the old `modloader/<name>` target becoming the
priority-prefixed `modloader/100_<id>` sandbox, with identical sources and no
added or removed roots. That is a safe cleanup, and two were refreshed:

- Myths Maker: `modloader/myths maker` → `modloader/100_myths_maker`; its
  translation container now appears as the per-language options from F109.
- Myths Maker Animals Pack: `modloader/myths maker` →
  `modloader/100_myths_maker_animals_pack`.

Both dry runs now print `roots: match the stored config`; `plan-run` shows 254
files (33.5 MB) and 396 files (41.5 MB) at the new sandboxes; both reviews stay
`auto`, both profile entries stay enabled at load orders 18 and 19, the profile
still has 65 entries, and the completion gate remains `3 ok, 4 attention, 1
blocked, 3 manual, 0 unknown` with the single alsoft.ini conflict.

Deliberately not refreshed: `ped_run_fix`. Its package path is the live
`modloader/Ped Run Fix` folder it was adopted from; the preview's rename would
create a second `modloader/100_ped_run_fix` sandbox rather than move the live
folder, so the stored target stays until adoption/live-folder handling is
reviewed. The remaining preview differences are content changes (added or
removed roots), which each need their own read this way; no bulk refresh.

### F115. A confirmed author folder root still let its CLEO split install separately

Combat Improvement and Melee Overhaul's readme says `Extract the folder
"Combat improvement and Melee overhaul" to your Modloader folder.` The preview
kept two roots: the folder with its 6 model files, plus
`Combat improvement and Melee overhaul/CLEO` → `CLEO/` (1 script). The sentence
matched the folder's own operation exactly (same source, same target root), so
the reconciliation took the "confirms package layout" path — but that path only
dropped *same-source* alternatives and left the finer CLEO split standing.

The confirmed folder root now also absorbs finer splits inside it whose
destination differs, and the confirmed operation's file count and bytes are
recomputed from the whole folder (the fold previously counted only the
candidate's 6 files). Real evidence: the preview is now one operation,
`Combat improvement and Melee overhaul -> modloader/100_combat_…`, with 7 files
and 338.8 KB; `roots: match the stored config` after the refresh. The package
was then refreshed (the drift was only the old target plus the absorbed split),
and its fresh analysis classifies it as `img-pack`, so the shape change reset
its review to `needs-review`; the SA gate now lists 8 awaiting-review packages.
That is the review policy, recorded rather than bypassed.

A workspace test builds `Main/model.dff` plus `Main/CLEO/script.cs` with the
readme sentence and asserts one folder-root operation with 2 files.
Tests 598 unit + 50 smoke; clippy 0; gate 397.

### F116. A dry run encouraged refreshing adopted live folders (guarded)

SkyGfx and Ped Run Fix are adopted mods whose package path is a live folder
inside the game (`modloader/SkyGfx`, `modloader/Ped Run Fix`). Previewing them
showed large root diffs — `skygfx.asi` and six `skygfxN.ini` files to the game
root, `neo/` to a priority-prefixed sandbox — and the dry run's standard advice
("run import --refresh-roots to adopt these roots") would have copied the live
folder into the library, created a second ModLoader sandbox beside the live one,
and duplicated ASI/ini content at the root. That is exactly the wrong action for
an in-place package.

The preview now detects that the package being analyzed is inside the game root
and prints: "the package is a live folder inside the game; a refresh can copy it
into the library and duplicate the folder — review before adopting", instead of
the stored-root diff. Archive and library packages are unchanged.

Real evidence: both live-folder previews print the caution; Myths Maker (an
archive in `E:\Mods`) still reports `roots: match the stored config`. A unit
test covers Windows and POSIX separators and rejects an archive outside the game
and a sibling root with the same prefix. Tests 599 unit + 50 smoke; clippy 0;
gate 397.

### F117. A refresh without an option selection would silently drop stored roots (guarded and applied)

The PedSkills drift preview showed `removed: en/pedskills` because the package
offers EN and PT language trees and the dry run selected none; following the
standard "run --refresh-roots" advice would have deleted the profile root that
was imported with the English tree. The drift report now names the problem and
suggests the smallest include that keeps each removed root — the deepest option
path that selects it: `roots: a refresh without the right selection would
remove the roots above` / `keep it with: --include "EN"`.

Selecting a language also no longer drags in every nested settings variant:
ancestry-aware option selection (F112) now treats a nested option group as its
own choice, so `--include EN` selects `EN/PedSkills` (the payload) but not
`EN/(settings)/…`. Real evidence: PedSkills with `--include EN` plans exactly
one operation, `EN/PedSkills -> modloader/100_pedskills`, with no settings
variants; the package was then refreshed with that include, so its stored
source is `EN/PedSkills`, `review` stays `auto`, the profile keeps 65 entries
and load order 23, and the same dry run reports `roots: match the stored
config`. Without the include, the dry run still warns and suggests EN.

Tests: the include suggestion picks the deepest selecting option; a language
selection installs its payload but leaves nested settings choices unselected.
Tests 601 unit + 50 smoke; clippy 0; gate 397.

### F118. A language wrapper's files blocked the author's named folder root

Real Skybox ships the same mod under `EN/` and `PT/`; inside each is
`Real Skybox/` with the ASI, its ini and a `realskybox/` asset folder. The
readme says `Extract the folder "Real Skybox" to your Modloader folder.` but
the detector split the payload: a loose DFF/TXD candidate rooted at the
language wrapper `EN`, and the ASI/config candidate at `EN/Real Skybox` to the
game root. The readme sentence was skipped as "package layout is more
specific" because the wrapper operation is a *parent* of the named folder, so
it did not count as contained even though every one of its files sits inside
`EN/Real Skybox`.

An overlapping operation now counts as part of the author's folder when its
candidate files all lie inside that folder; the folder root then absorbs every
overlapping operation (including the language wrapper) and installs the whole
folder with the full file count. Real evidence: with `--include EN` the plan is
one operation, `EN/Real Skybox -> modloader/100_real_skybox`, 5 files /
32.3 MB, and the readme's evidence is attached; previously it was
`EN -> modloader` plus `EN/Real Skybox -> .`. The package was refreshed with
that include (drift then only the target rename), review stays `auto`, the
profile keeps 65 entries and load order 28, and the dry run matches.

A workspace test reproduces the wrapper layout (EN/Real Skybox/realskybox with
dff+txd, ASI, readme) and asserts one folder root with 3 files. Tests 602 unit
+ 50 smoke; clippy 0; gate 397.

### F119. Drift messages now tell a missing selection from a real plan change (and Água was refreshed)

The F117 warning fired for every removed stored root, even when no option could
keep it. Água com Repetição Perfeita is the counter-example: its old plan copied
the package root to `modloader/water fix`, while the current readme and planner
install the single `particle.txd` to a priority-prefixed sandbox. There is no
selection that reproduces the old whole-package root; it is a plan change.

When a removed root lies under no option, the drift report now says
`roots: the removals are a plan change, not a missing option; review them
before refreshing` instead of implying a missing selection, and only prints
`--include` suggestions when an option actually keeps a removed root.

Real evidence: Água's preview shows the added `particle.txd` root and the
removed package-root root with the plan-change message; it was reviewed and
refreshed, so the stored root is
`particle.txd -> modloader/100_agua_com_repeticao_perfeita_auto`, review stays
`auto`, the profile keeps 65 entries and load order 2, and the dry run now
matches. The suggestion test also asserts that a root outside every option
yields no include. Tests 602 unit + 50 smoke; clippy 0; gate 397.

### F120. Three more stale plans refreshed; two language choices used the include guard

Continuing the per-package drift review:

- SA Wind Farm Mod was a pure target rename (`modloader/wind farm` →
  `modloader/100_sa_wind_farm_mod`); refreshed, its fresh classification is
  `img-pack`, so the legacy none shape changed and the review reset to
  `needs-review`. The SA gate now lists 9 awaiting-review packages.
- Praia Realista and Ragdoll Bullet Physics are language-choice packages
  (`EN/` beside `PT/`). Their default previews printed F117's guidance
  (`keep it with: --include "EN"`); reviewed with that include, each showed one
  language folder root whose only difference was the target rename
  (`modloader/realistic beach` → `modloader/100_praia_realista`,
  `modloader/ragdoll bullet physics` → `modloader/100_ragdoll_bullet_physics`).
  Both were refreshed with `--include EN`, keep `review: auto` and their
  profile entries (load orders 25 and 27), and their dry runs now match.

No code changed this tick; the SA gate summary remains `3 ok, 4 attention,
1 blocked, 3 manual, 0 unknown` with the single alsoft.ini conflict. The
remaining archive drifts (Prop Vehicles, Urbanize, Real Vehicle Sounds) are
content changes that still need their own read before adoption.

### F121. A "CLEO and modloader folders" sentence was read as copying one folder into CLEO

Urbanize's readme says `Extract the "CLEO" and "modloader" folders to your GTA
SA folder. Does not edit any game files.` The parser produced one instruction,
`modloader -> CLEO`, and the plan split `CLEO/Urbanize/*` into `CLEO/` while
copying the whole `modloader` folder into `CLEO` — the opposite of the
sentence. Three general mechanisms were wrong:

1. Multi-folder expansion only recognized asset folders (models/data/anim/…),
   not loader folders quoted as sources. It now includes quoted `CLEO` and
   `modloader` names, and a game-root destination ("to your GTA SA folder")
   wins over a loader word that merely names a source. Each folder keeps the
   name the author gave it.
2. A confirmed folder root did not collapse splits that all landed at the same
   target, because the old rule treated any split inside the target as "more
   precise". It now keeps a split only when it routes part of the folder
   *deeper*; equal-target splits are flattened by the split and are absorbed
   by the folder copy.
3. The author-source option override (F110) only handled a single quoted
   source. It now removes every quoted, non-alternative ("or"/"ou"),
   non-optional ("optional/opcional/extras") instructed source from the option
   groups, including option groups inside that folder — the author's named
   folder is the install. A quoted `"or"` alternative keeps its option
   grouping.

Real evidence: Urbanize now plans `CLEO -> <game>/CLEO` (215 files, 7.9 MB)
and `modloader -> <game>/modloader/100_sa_urbanize_12-25_final_1` (18 files,
6.1 MB), each carrying the readme sentence as evidence; per-subfolder splits
and the `modloader -> CLEO` operation are gone.

Not refreshed: the stored profile selected `(settings)/2- Medium (default)`,
whose CLEO settings now classify as a root-level ASI config rather than a CLEO
overlay; refreshing would either drop that stored selection or add a stray ini
at the game root. The config-follows-plugin targeting for CLEO settings needs
its own review. Tests: multi-loader roots and quoted alternatives (604 unit +
50 smoke; clippy 0; gate 397).

### F122. A settings variant's config was rooted at the game folder, not its loader tree

F121 left Urbanize's `(settings)/2- Medium (default)` selection un-refreshed:
the variant's `CLEO/Urbanize/Urbanize.ini` was detected as a plugin config
whose "same target as plugin" strategy fell through to an ASI at the game root,
so the ini landed beside the executable instead of beside the CLEO script, and
a refresh would have dropped the stored selection or added a stray root file.

A plugin config nested below a variant root now roots at the game-tree segment
it mirrors: `(settings)/2- Medium (default)/CLEO/Urbanize/Urbanize.ini` becomes
the source `(settings)/2- Medium (default)/CLEO` targeting `CLEO`, so the copy
preserves `Urbanize/Urbanize.ini`. `modloader` mirrors likewise; an
asset-tree segment (`data`, `models`, …) copies the variant root to the game
root so the tree name survives. Plans also order a smaller same-target
operation after the larger one, because a settings variant is an overlay that
must win its file even when the base operation came from a readme.

Real evidence: Urbanize with the stored selection previews `CLEO -> <game>/CLEO`
(215 files, 7.9 MB), `modloader -> modloader/100_sa_urbanize_12-25_final_1`
(18 files, 6.1 MB), then `(settings)/2- Medium (default)/CLEO -> <game>/CLEO`
(1 file, last). It was refreshed with `--include "(settings)/2- Medium
(default)"`; the stored roots are those three, review stays `auto`, shape is
`modloader-archive-root`, the profile keeps 65 entries and load order 36, and
the same dry run reports `roots: match the stored config`.

The mirror and plugin-stem helpers moved to `part_03.rs`/`part_02.rs`; the test
additions needed room in `import.rs`, so duplicate blank lines were removed to
stay at 1499 lines. A workspace test covers the variant mirror and its overlay
order. Tests 605 unit + 50 smoke; clippy 0; gate 397.

### F123. A readme-named executable replacement was missing from the stored plan (refreshed)

Real Vehicle Sounds II's readme says `Put gta_sa.exe to your GTA San Andreas
folder with replacement.` The stored plan only had the ModLoader sound-pack
root; the new analysis adds the readme's `to SA folder/gta_sa.exe -> .` root,
so the replacement executable is visible to the runtime plan instead of being
silently absent. The package was refreshed; its review stays `needs-review`
(shape `installer-payload` unchanged), the profile keeps 65 entries and load
order 750, and the dry run now matches.

Runs still never copy the executable (the copy guard skips game executables by
name), but `bootstrap-plan` now lists it: the SA profile has 9 runtime files,
8 present (4 identical, 4 differing), 1 missing (`d3d9.dll` from the Ethmods
preset), and the completion gate's runtime item reports the same. Coverage
updated from 8 to 9 runtime files. Installing the executable remains an
owner-gated runtime decision.

### F124. A parenthesized low-texture variant installed over the main pack by default

Santa Maria Pier Extended ships its main 57-file pack plus a six-file
`(low textures)` folder. The variant's name carries a quality marker, but it
had no same-family sibling for the variant grouper (the main folder's name
carries none), so it was treated as ordinary payload: the preview installed it
after the main pack at the same ModLoader target, silently replacing six
high-resolution files with low-texture ones.

A folder whose name is fully parenthesized and carries a variant key
(quality, level, install mode, architecture, version) is now a selectable
option: skipped by default and included deliberately. Real evidence: Santa
Maria lists `(low textures)` under "skipped selectable options" and plans only
the main folder; it was refreshed for the target rename, `review` stays `auto`,
its option is recorded, the profile keeps 65 entries and load order 33, and the
dry run matches. A parsing-side test builds Main + `(low textures)` sharing a
file name and asserts the variant is an option and absent from the default plan.

The audit also explains the remaining stored-plan differences: the whole-folder
roots for Essentials Pack, Mod Loader, Proper Fixes and Silent's ASI Loader are
the F121 author-folder collapse (the readme tells the user to extract the
folder); ESRGAN's `(chars)` exclusion is intentional; live adopted folders show
the F116 caution; and language-choice packages report their missing selection.
Tests 606 unit + 50 smoke; clippy 0; gate 397.

### F125. A cumulative install sentence dropped the unquoted data folder beside the file

Menyoo's readme ends with `Place Menyoo.asi and menyooStuff (and any other
important-looking files) in the GTA V directory.` The stored plan had two roots
(`Menyoo.asi -> .`, `menyooStuff -> menyooStuff`), but the current parser read
only the ASI: the multi-source expansion looked for quoted names and a fixed
list of game asset folders (`models`, `data`, `text`, `anim`, `audio`), and
neither of Menyoo's names is quoted. The dry run therefore reported
`removed: menyoostuff -> menyoostuff` as a plan change.

Multi-source expansion now also reads unquoted cumulative names from the
package tree: a root-level file the sentence names, and the folder an entry
lives in, resolving against every folder path the package stores rather than
only the detector's candidates (the detector makes no candidate for a menu's
data folder). A folder named only as the prefix of a mentioned file is not a
separate source — `Place "skygfx.asi" in the game folder` still does not claim
the `SkyGfx` folder. The Menyoo preview now plans both roots and reports
`roots: match the stored config`, so no refresh is needed. A parsing test builds
the same file-plus-folder fixture and asserts both targets. Tests 607 unit +
50 smoke; clippy 0; gate 397.

### F126. A folder sent into a game archive was read as a copy to the archive's path

Rivers of Blood's readme says `For GTA 4: Transfer files from anims folder:
GTAIV // pc // anim // anim.img`. The literal-path reader ran on the normalized
prose (dots stripped, `//` spacer kept), so the target became
` pc // anim // anim img/anims` and the named-folder append made it worse; the
line sat at 84% for review while the three `.wad` files either vanished from
the plan or appeared as generic OpenIV payloads with no destination evidence.
The stored root `anims -> anim` from an earlier import was also wrong: GTA IV's
animation archive is `pc/anim/anim.img`, not a folder named `anim`.

Literal paths are now read from the author's line (links still stripped) and
`absolute_path_target` trims the spaces readers put around `//` separators, so
the target is `pc/anim/anim.img`. A literal destination whose file name is a
container archive (`.img`/`.rpf`) is an archive insertion, never a folder copy:
the line becomes a review-only instruction naming the archive, and the files
are OpenIV manual payloads. Archive-destination claims also match a folder the
line names (`transfer files from the anims folder`), and an existing generic
payload is upgraded with the readme's evidence; a line naming the file itself
still wins over a folder-wide claim. Rivers of Blood was refreshed: review
stays `auto`, roots are empty (nothing is copied loose), the profile keeps it,
and all three WADs now say they belong inside `anim.img` with the readme line
as evidence. A parsing test covers the folder-in-archive fixture. Tests 608
unit + 50 smoke; clippy 0; gate 397.

### F127. A stepwise install guide lost its "Navigate to" and "Open … located in" context

SupremacyArms' install guide is a sequence of OpenIV steps: a header names the
folder or archive once (`Navigate to \common\data`, `Open weapons.img located
in \pc\models\cdimages`, `Open resident.rpf located in \pc\audio\Sfx`) and each
following line says only "drag & drop contents of the X folder into the
folder/archive". The parser read every line alone, so the Weapon Specs copy got
a fuzzy `models` target instead of `common/data`, the whole-package `Files`
root was planned as loose content, and the audio files had no destination
evidence (one, `WEAPONS`, was even attributed to `weapons.img` because its stem
matched the prose).

Readme scanning now carries the step's current destinations: a "Navigate to
<path>" line sets the folder, an "Open <archive> located in <path>" line sets
the archive, and each is cleared when the other kind of header appears. A drop
line saying "into the folder" uses the folder (so `Files/Weapon Specs ->
common/data`); a drop line saying "into the archive" uses the opened archive
and its whole named folder becomes an OpenIV manual payload. Archive claims now
require a transfer verb (a header naming an archive is not a claim), and an
extensionless file can only be claimed by its containing folder, not by a word
in the prose. Files a refined readme root leaves out of the plan are reported
by the preview and recorded as manual steps instead of disappearing.

SupremacyArms was refreshed: review stays `needs-review`, profile kept, the
single root is `Files/Weapon Specs -> common/data`, the two sound containers
cite `pc/audio/Sfx/resident.rpf`, and the three weapon-model files are OpenIV
steps. Tests cover the step-folder and step-archive sequences and the
leftover-file recovery. Tests 610 unit + 50 smoke; clippy 0; gate 397.

### F128. A refined root hid the ASI loader from the bootstrap plan

The GTA V audit of the runtime/ASI mods found three stale plans and one real
regression. AddonSpawner's readme ("Put AddonSpawner.asi and the AddonSpawner
folder in the main GTA V folder") now plans the folder under its own name
(`AddonSpawner -> AddonSpawner`, not the old flattened `.`), thanks to F125's
cumulative-name reading. ExtendedCameraSettings' plan now includes the config
that follows its plugin (`ExtendedCameraSettings.ini -> .`). ScriptHookV's
readme names one DLL inside `bin/`, so the plan refined the coarse `bin` root to
`bin/ScriptHookV.dll -> .` — but `bootstrap-plan` only scans install roots, so
`bin/dinput8.dll`, the ASI loader the readme calls part of the distribution,
disappeared from the runtime list and became a generic manual step.

A plan refinement now rescues runtime-layer files from the coarse root it
drops: each becomes a bootstrap root at the game root. ScriptHookV refreshed to
two roots (`bin/ScriptHookV.dll` managed, `bin/dinput8.dll` bootstrap), its plan
matches, and `bootstrap-plan` again reports the loader (0 present, 1 missing)
while the game is not claiming it copied. The sample trainer
(`NativeTrainer.asi`, "if you need a trainer then copy … as well") remains a
visible manual step rather than an optional selectable root — recorded as a
limitation. Tests 611 unit + 50 smoke; clippy 0; gate 397.

### F129. A profile-wide sweep: arrow paths, folder introductions, and quoted-file sources

Sweeping every mod's stored plan against a fresh analysis (33 GTA V, 37 GTA
IV/EFLC) found four mods whose fresh plan had drifted, and the audit turned
each into a general path-reading rule:

- `2002 Ferrari Enzo` and `mvisiongt` write destinations as
  `GTA V > mods > update > x64 > dlcpacks` and introduce the folder as
  `create a new folder called "enzo02"` / `folder "mvisiongt"`. `>` is now a
  path separator and the folder-name introducer is recognised on either side
  of the word, so both plan `…/dlcpacks/<name>` instead of the root.
- A literal readme path was capped below auto even when it named a plain game
  folder. The cap now applies only to destinations that name or pass through a
  container archive (`update.rpf`, `gta3.img`), which stay review-only and name
  the archive they modify.
- A readme line naming an installer package (`Tunnel Light Fix … .oiv`) is an
  external-tool step, not a copy of the folder that holds the package;
  iCEnhancer's troubleshooting folder no longer drifts to the game root.
- A quoted file name is the copy's source when the folder that matched is
  really a destination segment ("Drag and drop \"handling.dat\" to GTA IV \
  TBoGT \ common \ data"); target-path affinity breaks same-name ties
  (`vehicles.ide` exists under both TBoGT and TLAD). Each handling file now
  lands in its own episode tree.

Refreshed after verifying against the readmes: mvisiongt
(`mods/update/x64/dlcpacks/mvisiongt`), Enzo
(`update/x64/dlcpacks/enzo02`), the map/radar files
(`hud.dat -> common/data`, `blips.wtd -> pc/textures`), and Realistic Handling
& Physics (six file roots across common/, TBoGT/, TLAD/, pc/textures). Reviews
and profile membership preserved; both profile sweeps now report 33/33 GTA V
and 36/37 GTA IV match.

Deferred: `bullet_penetration` installs both `Main Files` and
`Minimal Edition` because the readme presents them as editions and fresh option
detection misses the top-level siblings; its stored config is left untouched
while a general rule for sibling edition folders is designed. Tests 613 unit +
50 smoke; clippy 0; gate 397.

### F130. Saints Row and SA sweeps; readme asset folders route through ModLoader

Extending the stored-plan sweep to the remaining three profiles: Saints Row 3
(original) matches 2/2, Saints Row 2 matches 2/4, and SA matches 24/66. The SA
sweep exposed a safety regression from F129's literal-target change: a readme
that says "drag models, anim, data folders into your GTA SA directory" was
planned as copies over the vanilla `models/`, `data/` and `anim/` trees
(`1499718013_hd_cj`). The manager's SA placement contract is ModLoader, so a
readme copy of a game asset folder (`models`, `data`, `text`, `anim`, `audio`)
now resolves through the adapter's loader root:
`modloader/<package>/<folder>`. The existing multi-folder test was updated to
assert the loader tree, and the vanilla-tree copy never appears.

SA's remaining differences are the previously explained classes: ModLoader
package-prefix roots, language-choice selections, live adopted folders, and
author-folder collapses; those are audited by their own findings (F110, F116,
F121) rather than refreshed blind. Saints Row 2's two drifts are recorded for
the next audit: Gentlemen of the Row adds a shaders-fix folder at the root, and
the full-mod pack's `gamefiles` wrapper flattening changed.

The delegated analysis of `bullet_penetration` pinned the editions bug: its
`Main Files` / `Minimal Edition` folders are the exact shape
`mark_shared_payload_options` exists for, but `is_overlay_source` drops
`Minimal Edition` because its file set is a strict subset of `Main Files` — a
reduced *edition* is treated as an overlay patch. The proposed general rule
(recorded for implementation) is: a strict-subset sibling stays an
alternative, not an overlay, only when it carries an edition/version/
alternative family marker and the readme presents it as an alternative
(`Alternately`, `this version`, its own parallel section); subsets named
Patch/Bonus/Hotfix/Update/Compat/Add-on/Extra remain overlays. Counterexamples
are pinned in the analysis: improved_animations_pack's per-tree folders,
fusionfix's cumulative plugins/update trees, Rivers of Blood's "A.oiv and
B.oiv", and Sprint In Interiors' "GRAB THIS TOO" addendum. The implementation
and its tests are the next bounded unit; `bullet_penetration` stays untouched
meanwhile. Tests 613 unit + 50 smoke; clippy 0; gate 397.

### F131. A reduced edition was mistaken for an overlay patch

Bullet Penetration ships `Main Files` (four files) and `Minimal Edition` (one
file, `materials.dat`) as alternative installs; the readme says "Alternately,
this version targets glass penetration only" and warns to restore vanilla files
before switching. `mark_shared_payload_options` recognised the shared file name,
but `is_overlay_source` dropped `Minimal Edition` because its file set is a
strict subset of `Main Files` — a reduced *edition* was classified as a bonus
overlay, leaving one candidate and no option. The default plan then copied both
editions to `common/`, letting the minimal `materials.dat` overwrite the main
one (the F129-style mixed install).

A strict-subset sibling now stays a complete alternative when its folder name
carries an edition/version/variant/alternative marker; subsets named
Bonus/Patch/Upscaled still classify as overlays. The readme's quoted
`Main Files` source remains the default through the existing author-source
filter, so the package has one default root and one selectable option. A unit
test covers the reduced-edition family alongside the `.Bonus/Upscaled` overlay
counterexample. Bullet Penetration was refreshed: `review` auto, profile kept,
root `Main Files/common -> common`, `available_options: ["Minimal Edition"]`.

Re-swept after the change: GTA V 33/33 and GTA IV 37/37 stored plans match
(no regression), SA stays 24/66 and SR2 2/4. Tests 613 unit + 50 smoke;
clippy 0; gate 397.

### F132. Conditional install lines were recorded as dependencies or auto-applied

ScriptHookV's readme says "if you need a trainer then copy NativeTrainer.asi as
well"; it was parsed through the requirement path (because of "you need") and
never named the trainer as a source. Gentlemen of the Row's shaders fix says
"IF you are having this problem, AND you are using the 1.1 version of SR2, AND
NOT the German version, simply copy the included shaders_pc file …"; it is
conditional (Steam 1.2 does not need it, German must not use it), but it
auto-applied as a root at `shaders_pc -> .`.

A line that offers a conditional copy is now an optional source, not a missing
dependency: the wording must name a condition (`if you need`, `if you want`,
`if you'd like`, `if needed`, `if you are having this problem`, `if you have
this problem`, `if you are experiencing`), carry an install/copy verb, and
resolve a package source *from that line* (the surrounding paragraph's earlier
files must not win). ScriptHookV now records
`optional bin/NativeTrainer.asi`; Gentlemen's shaders fix is recorded optional
and no longer planned, so both dry runs report `roots: match the stored config`.
Support prose ("If you need help, message me") stays out of the optional path.

Deferred from the audits: (a) a full conditional-copy action carrying its
condition and destination, exposed as a selectable, default-off source rather
than an insight-only Optional (Gentlemen's report records the design and the
counterexamples: introfix's mandatory "Unpack to … Steam", the full-mod-pack's
main "Copy everything inside GameFiles", the female-nude `shaders_pc` copy);
(b) the full-mod-pack source root: its README's explicit
`GameFiles -> .` is later replaced by envelope-level lines because the target-`"."`
fallback truncates the payload root to depth 1 and `names_one_folder` lets the
envelope absorb the content root. The fix (payload common-root plus an
envelope/payload guard in the ancestor-absorption rule) is recorded for the
next unit; Saints Row 2 now matches 3/4. Tests 614 unit + 50 smoke; clippy 0;
gate 397.

### F133. A target-only readme line used the envelope as its payload source

Saints Row 2's full-mod pack explicitly says "Copy everything inside
GameFiles\ … (not the GameFiles folder itself)". The stored plan correctly
roots `SaintsRow2-FullModPack/GameFiles -> .`, but a fresh plan replaced it
with the envelope `SaintsRow2-FullModPack -> .`: later readme lines have no
named folder ("1. Install Saints Row 2 in Steam…", "create the install folder,
settings, and save folders."), so the target-`"."` fallback inferred a source
by extension and truncated every match to its top folder
(`top_level_or_parent_source`), yielding the envelope; the ancestor then
absorbed the explicit `GameFiles` operation.

The fallback now uses the **common ancestor of the matched payload files**.
When the matches are spread across several top folders it keeps the previous
shallower choice, so flat and multi-root packages behave as before. The full
mod pack's fresh plan is `SaintsRow2-FullModPack/GameFiles -> .` and matches its
stored config with no refresh; a fixture with an envelope holding docs and an
installer beside a nested `GameFiles` payload asserts the payload root is
planned and the envelope never is.

Sweeps after the change: GTA V 33/33, GTA IV 37/37, Saints Row 2 4/4 (all
matching), SA unchanged at 24/66. The deferred conditional-copy action
(condition + destination, default-off selectable) remains the next design unit.
Tests 615 unit + 50 smoke; clippy 0; gate 397.

### F134. Conditional copies are offered, not applied; a profile can opt in

F132 recorded a conditional copy as an insight-only `Optional` and discarded
its destination. The readme's condition is the author's, but the choice is the
profile's, so the instruction now keeps both: `ReadmeAction::ConditionalCopy`
carries the source and destination, and `report.conditional_sources` lists the
offered sources. The plan never applies one by default — the dry run says
`conditional source offered, not applied: <source> (include it explicitly)` —
and an explicit include of the source plans the copy as an optional root with
the readme's destination. Conditional instructions bypass the auto-confidence
threshold only when that include is present.

Real checks: ScriptHookV's `NativeTrainer.asi` is offered (no destination in
that sentence, so selecting it plans nothing); Gentlemen of the Row's
`Shaders Fix …/shaders_pc` is offered with `-> .`, and
`--include "<that source>"` plans it at the game root while the default profile
still matches the stored roots. `TaskResult::Analyze` boxes the report now that
the analysis report carries the extra list.

All sweeps unchanged: GTA V 33/33, GTA IV 37/37, Saints Row 2 4/4, SA 24/66.
Tests 615 unit + 50 smoke; clippy 0; gate 397.

### Consolidation. One path-under-folder predicate

The analysis and build layers each carried their own `path_is_under_folder`,
one comparing raw strings and one normalizing first. They are now one helper in
`reporting::names` with normalized, case-insensitive semantics. Analysis
part_02 falls to 1494 lines and build part_01 to 1444, relieving the 1500-line
pressure that has been forcing mechanical moves. No behavior change: the
profile sweeps remain V 33/33, IV 37/37, SR2 4/4, SA 24/66; tests 615 unit +
50 smoke; clippy 0; gate 397.

### SA audit. HD CJ refreshed; a script config's destination stays open

HD CJ's readme ("drag models,anim,data folders into your GTA SA directory")
now routes those folders through the ModLoader adapter; the refreshed roots are
`models`, `data` and `anim` under `modloader/100_1499718013_hd_cj/` instead of
one whole-package root. Review stays `needs-review`, the profile keeps the mod,
the gallery/user-save files stay manual payloads, and the dry run matches. SA
now matches 25/66.

Open question recorded rather than guessed: `1526598318_atmosphere_interface_pack`
ships `Interface HD/cleo/Enhance ParticleTXD.ini` beside two CLEO scripts. The
stored plan sends the scripts to `CLEO/` and the ini to the game root; the
fresh plan copies the scripts as a folder to `CLEO/` and swallows the ini into
the whole-folder ModLoader root. The ini has no detector candidate
(`is_plugin_config_candidate` only knows streaming/skygfx/mixsets/silentpatch/
crashinfo/limit/ola), and the package has no install readme, only credits, so
whether that config belongs beside the executable or beside its script is not
established by evidence. The mod is left unrefreshed; a general rule for a
script config beside a CLEO script needs a real readme that states it.

### F135. An option choice is stored, so the plan reproduces without flags

Language-selected SA mods stored roots under an option (`EN/PedSkills`,
`EN/Realistic Beach`, `EN/Improved Streaming`), but the selection existed only
on the command line: a flagless dry run reported those roots as removals, and a
refresh without the right `--include` would have dropped them. The selection is
now part of the mod state: `InstallPlan` carries `included_options`,
`mod.json` writes `included_options` (serde-defaulted for old files), and
`prepare_import` reuses the stored selection when the caller names none
(`--all-options` or an explicit `--include` still wins).

PedSkills, Praia Realista and Improved Streaming were refreshed with
`--include en`; their stored roots now reproduce with a plain dry run, and
Improved Streaming adopts the canonical `modloader/100_improved_streaming`
target. Reviews and profile membership are preserved; SA matches 28/66, and the
other profiles are unchanged (V 33/33, IV 37/37, SR2 4/4). Tests cover the
config field and the reuse-only-when-empty rule. Tests 617 unit + 50 smoke;
clippy 0; gate 397.

### SA audit. Remaining option-selected mods refreshed

The three remaining language/settings selections now reproduce from stored
config with F135's persisted choice: Ragdoll Bullet Physics and Real Skybox
refreshed with `--include en`, and SA Urbanize with
`--include "(settings)/2- Medium (default)"` (its stored CLEO + ModLoader +
medium-settings roots). All three dry runs report `roots: match the stored
config` without flags; reviews stay `auto` and profile membership is preserved.
SA matches 31/66. Remaining differences are the ModLoader container/source
shapes, live-folder cautions, the Atmosphere Interface `.ini` (since resolved
by F143), and a few singleton audits (wheel_detach's root target, myths_maker's
modloader→cleo/myths move, silents_asi_loader's runtime split).

### F136. A folder named without its space was not recognised

Wheel Detach's readme says `Extract the folder "WheelDetach" to your Modloader
folder.` but the package folder is `Wheel Detach`. The quoted name normalizes
to one token (`wheeldetach`), the folder's words are two (`wheel detach`), so
source inference failed and the detector's ASI-at-game-root candidate won — the
opposite of the author's Modloader instruction.

Source matching now also compares the compact alphanumeric form of a name, so
`WheelDetach`, `Wheel Detach` and `wheel-detach` are the same source. The line
resolves, plans `Wheel Detach -> modloader/100_wheel_detach`, and the mod was
refreshed (review `auto`, profiles kept, dry run matches). A fixture covers the
quoted-no-space folder. Sweeps: V 33/33, IV 37/37, SR2 4/4, SA 32/66. Tests 618
unit + 50 smoke; clippy 0; gate 397.

### F137. Deletion guidance was read as a copy destination

Myths Maker Animals' readme says `Extract the folder "Myths Maker" to your
Modloader folder`, then later `you can delete all original folders in "Myths
Maker/CLEO/Myths" and install only these` (and the Portuguese equivalent). The
second sentence's quoted path and install verb produced a copy to
`cleo/Myths`, which at 97% replaced the author's ModLoader root.

A sentence that mentions deleting/removing content (`delete`, `remove`,
`apagar`, `borrar`, `eliminar`) no longer auto-applies as a copy: it stays in
the analysis with a "deletion guidance" reason below the auto threshold. The
ModLoader instruction now stands, the dry run matches the stored
`Myths Maker -> modloader/100_myths_maker_animals_pack`, and no refresh was
needed. A fixture covers the sentence shape. Sweeps: V 33/33, IV 37/37,
SR2 4/4, SA 33/66. Tests 619 unit + 50 smoke; clippy 0; gate 397.

### F138. A whole-package sentence replaced the specific loader roots

Silent's ASI Loader says `place both DLL provided files into game directory,
overwriting the old files.` The sentence has no named source, so the
target-contents fallback resolved it to `.` (the two DLLs and `scripts/` span
the package root), and the whole-package instruction absorbed the per-file
roots — planning the readme and advanced example folder into the game root.

A whole-package instruction (`source == "."`) is the least specific placement;
when it overlaps roots the package layout already resolved, it is now skipped
with a warning instead of absorbing them. The loader's fresh plan is exactly
its stored roots (both DLLs and `scripts/` at the game root) and matches with
no refresh. A fixture asserts a whole-package sentence keeps per-file roots.
Sweeps: V 33/33, IV 37/37, SR2 4/4, SA 34/66. Tests 620 unit + 50 smoke;
clippy 0; gate 397.

### SA audit. Canonical ModLoader targets refreshed; four library-only origins

Player Move Head, Proper Fixes (for RoSA Evolved) and SA Soundize were
refreshed to the canonical `modloader/100_<id>` targets (SA Soundize also moves
its `modloader` tree out of the game root into the loader folder). Reviews and
profile membership are preserved and each dry run matches.

Four SA imports cannot be re-verified: Spiderfix, VehDeform1, EarShotMod and
LivelyTrailers were imported from `F:\build\...` staging folders that no longer
exist. Their library sources remain deployed and usable, but the planner has no
package path to compare. SA now matches 37 of 62 verifiable plans; the four
missing-origin imports are recorded rather than counted as drift.

### SA audit. HD Carl Johnson and ESRGAN peds refreshed

HD Carl Johnson (no readme) now routes its `CJ HD` folder through the
ModLoader adapter instead of copying its contents over the vanilla game tree;
review stays `needs-review` and the dry run matches. ESRGAN Original Peds Vary
now ships both `Original Peds Vary` and `Original Peds Vary (chars)`; the
readme names the chars folder as mission characters, so the refreshed plan
includes both under the package's loader folder (reviews/profiles preserved).
SA matches 39 of 62 verifiable plans.

### F139. A copy of a loader container nested a second ModLoader level

Prop Vehicles Project and Missing Lampposts Fix say `copy the contents of the
folder "To copy to game folder" into the game folder`; that folder's payload
is a literal `modloader/<name>/` tree. Copying the container's contents into
the package loader folder produced `modloader/100_<pkg>/modloader/<name>/`
instead of `modloader/100_<pkg>/`. Real Vehicle Sounds' source is a folder
named `to modloader` whose only child is the named mod folder, with the same
nesting.

For the SA ModLoader adapter, a source whose payload lies entirely under its
own `modloader/<name>/` tree, or a source folder named as a loader container
holding one named folder, now collapses to that named folder. An exact
`modloader` source still installs the whole loader tree (the multi-loader
readme contract). The three mods match their stored plans with no refresh; a
fixture covers the container copy. Sweeps: V 33/33, IV 37/37, SR2 4/4,
SA 42/66 (42 of 62 verifiable). Tests 621 unit + 50 smoke; clippy 0; gate 397.

### SA audit. NextGen sounds refreshed; two plans deferred with evidence

NextGen Weapon Sounds' payload is `To GTA Root Folder/modloader/EarShotMod/
EarShot`; after F139's container collapse the refreshed plan keeps exactly that
folder under the package loader root (review `auto`, profiles preserved, dry
run matches) instead of the stored whole-folder-to-game-root plan.

Two plans are left unrefreshed and recorded:

- HD Ten Green Bottles: the readme says choose HD or SD and place the
  `HD Ten Green Bottles` folder in modloader. The HD/SD versions are sibling
  folders nested inside that one payload folder; fresh option detection returns
  none (the variant grouper only sees candidate roots, not a payload's inner
  siblings), so the default plan copies the parent with both versions. Planning
  both HD and SD textures is a conflict, so the stored empty plan is kept until
  nested variant siblings become selectable options.
- Immersive Weapons Pack: the fresh plan has no operations and reports 324
  files kept as manual steps; refreshing would remove the stored
  `To the gta root folder -> .` root and leave the mod uninstalled. The stored
  root is kept pending a readme/coverage analysis of why no candidate or
  instruction resolves.

### F140. A payload folder asking for a version installs only the chosen one

HD Ten Green Bottles' readme says `Choose the version that is best for you,
and place the folder "HD Ten Green Bottles" inside modloader.` The folder holds
`Mobile/HD Version` and `Mobile/SD Version`, which the variant grouper already
recognised as options — but the quoted author folder made
`apply_readme_author_sources` strip every option inside it, so the default plan
copied the parent with both HD and SD textures.

Choice wording (`choose`, `escolha`, `elige`, `select one`) now keeps the
inner options of an author-named folder: the parent payload is a choice, so the
default plan installs nothing (matching the stored empty plan) and the options
list both versions. Selecting one (`--include "HD Ten Green Bottles/Mobile/HD
Version"`) installs just that folder into the package loader root; the build
step that previously skipped an optional payload now plans the selected option
subtrees. A fixture covers the nested choice. Sweeps: V 33/33, IV 37/37,
SR2 4/4, SA 44/66 (44 of 62 verifiable). Tests 622 unit + 50 smoke; clippy 0;
gate 397.

### SA audit. Immersive Weapons Pack: an inner option makes the whole payload optional

Immersive Weapons Pack ships `To the GTA root folder/{SanViveWeaponsSystem.asi,
mag_drop.mp3, modloader/Immersive Weapons Pack/…}`. Inside that loader tree are
two deep choice folders, `I - Base/Dual Wield Mode/.Option 2 - Enable…` and
`Option 1 - Disable…`, which the option classifier marks (one ends in `.Option`,
the other starts with `Option`). Because `is_optional_source` treats an
*ancestor of an option* as optional, both the payload root and the loader folder
are skipped by default (`optional source skipped` warnings) and the plan has no
operations at all — while 324 files are reported as manual steps. Selecting an
option would still install nothing, since the candidate holds the parent.

The fix is an option-aware decomposition: a payload that contains options
installs its non-option subtrees (and direct files) plus only the selected
option folders, instead of being skipped whole. That must be distinguished from
F140's author-named choice (HD Ten Green Bottles), where the readme presents the
inner versions as the only payload and the default is correctly nothing. The mod
is left unrefreshed; stored roots are kept.

### F141. A payload holding choices now installs its other content

Immersive Weapons Pack's loader tree contains two deep Dual-Wield choice
folders; because `is_optional_source` treats an ancestor of an option as
optional, the whole payload and its loader folder were skipped and the plan had
no operations. At the same time, an option folder's parent is not itself a
choice: the rest of the payload should install.

Build now distinguishes three cases: a source *inside* an option stays skipped
unless selected; a payload whose option folders are payload variants
(`version`, `resolution`, `quality` — e.g. HD/SD) keeps the author-named whole-
choice behaviour from F140; and any other payload containing options is
decomposed into its non-option subtrees and direct files, plus only the
selected option folders. Decomposed children under a literal `modloader/<name>`
tree route to the package loader root with their structure preserved.

Immersive Weapons Pack was refreshed: the ASI and mp3 go to the game root and
nine loader subtrees install under `modloader/100_immersive_weapons_pack-…`
with the Dual-Wield options left out (review `auto`, profiles preserved, dry
run matches). HD Ten Green Bottles keeps its F140 behaviour (no default
install). A fixture covers a payload with inner choices. Sweeps: V 33/33,
IV 37/37, SR2 4/4, SA 45/66 (45 of 62 verifiable). Tests 623 unit + 50 smoke;
clippy 0; gate 397.

### SA audit. Proper Fixes refreshed; RoSA Evolved deferred

Proper Fixes' readme says extract the `Proper Fixes` folder to ModLoader. The
stored plan only listed two subfolders (`PS2 Grass`, `Race maps`), dropping the
rest of the base install; the refreshed plan roots the whole `Proper Fixes`
folder under `modloader/100_proper_fixes` (review stays `needs-review`, profile
kept, dry run matches). Its `(optionals)` tree remains a selectable option.

RoSA Project Evolved is left unrefreshed. It ships a story-mode
`modloader/RoSA Project Evolved` tree and a multiplayer `(For SAMP)/modloader`
tree whose children are `(new)`/`(old)` platform options. The fresh plan
installs both trees into the same package loader folder (SAMP and story mode
together), while the stored plan holds only the SAMP variant; `(For SAMP)` is
not itself an option because platform words like SAMP/MTA are not install-mode
markers yet. The correct default depends on whether the profile is story mode
or multiplayer, so the plan and its new platform-mode rule are recorded for a
later unit rather than guessed.

### F142. A multiplayer platform tree is an install-mode choice

RoSA Project Evolved ships a story-mode `modloader/RoSA Project Evolved` tree
and a `(For SAMP)/modloader` tree whose children are `(new)`/`(old)` SA-MP
options. The platform words were not install-mode markers, so `(For SAMP)` was
not an option and the fresh plan installed both trees into the same loader
folder. SA-MP and Multi Theft Auto (`samp`, `mta`) are now install-mode tokens
like FiveM and multiplayer, so a parenthesized platform folder is a selectable
option: the story-mode tree installs by default and the SAMP tree is listed as
a skipped choice. The mod was refreshed to the story-mode plan (review `auto`,
profiles preserved, dry run matches). A fixture asserts the platform folder is
an option and does not install by default. Sweeps: V 33/33, IV 37/37, SR2 4/4,
SA 47/66 (47 of 62 verifiable). Tests 624 unit + 50 smoke; clippy 0; gate 397.

### F143. A CLEO script's config joined the script only as a second root

Atmosphere Interface's `Interface HD/cleo/Enhance ParticleTXD.ini` was
recognised by F36's stem rule but classified as an ASI config (the shared stem
belongs to a `.cs`), so it became a second candidate for the same folder with a
different destination strategy. The planner absorbed that candidate into the
CLEO folder operation, and the config's previous manual root placement was
gone, but the candidate list still disagreed with itself and the persisted
roots could not reproduce.

The sibling rule now asks which kind of script owns the shared stem: when a
CLEO script in the same folder has it, the config is CLEO content, takes the
CLEO component and note, and adopts the destination strategy an existing
candidate already uses for that source folder. `matching_candidate_strategy`
is generic — any later-discovered file in a folder joins that folder's plan
rather than inventing a second root. The Atmosphere mod was refreshed (review
kept, profiles preserved, dry run reports 3 CLEO files and `roots: match`);
a fixture asserts one CLEO root whose file list includes the config. Sweeps:
V 33/33, IV 37/37, SR2 4/4, SA 48/66 (48 of 62 verifiable). Tests 625 unit +
50 smoke; clippy 0; gate 397.

### F144. The Mod Loader distribution was installed as a mod sandbox

Mod Loader's own package ships `modloader.asi` and `modloader/.data` (the
loader's global plugin DLLs and config templates). The package was planned as
mod content: the tree went to `modloader/100_<id>`, where the loader never
looks for its runtime. A runtime layer is not a mod.

A package whose `modloader` tree is purely the runtime (`.data`, `.profiles`)
beside a top-level `modloader.asi` now yields one `loader root` candidate: the
whole tree with `Component::ModLoader`, targeted at the game's `modloader/`.
The planner keeps it a bootstrap operation, so ordinary runs never materialize
it; `bootstrap-plan` lists each file with its `modloader/.data/...`
destination and `bootstrap-install` can apply it journaled with backups. A
readme sentence naming the folder into `modloader` confirms that global target
instead of re-homing it into the sandbox. A pack that bundles the loader beside
its own `modloader/<mod>` content (SA Essentials' `_ESSENTIALS`) is not a
distribution and keeps its sandbox — verified against that package, whose
stored roots still match.

Real evidence: Mod Loader `modloader` (34 files) -> `modloader/` bootstrap,
`modloader.asi` -> game root; `bootstrap-plan` shows `modloader/.data/...`
destinations and `bootstrap-install --dry-run` reports the overwrites with
backups. Mod refreshed (review auto, profiles kept, dry run matches). Tests 626
unit + 51 smoke; clippy 0; gate 397.

### F145. A selected settings folder must keep the structure its script reads

SA Urbanize's stored settings root copied
`(settings)/2- Medium (default)/CLEO/Urbanize` into `CLEO/`, which flattened
the file to `CLEO/Urbanize.ini`. The package's own scripts read
`CLEO\Urbanize\Urbanize.ini` (the scripts themselves sit in
`CLEO/Urbanize/`), so the folder must be preserved. The option-aware build's
selected-source plan copies the option's `CLEO` folder, yielding the correct
`CLEO/Urbanize/Urbanize.ini`; the mod was refreshed with
`--include "(settings)/2- Medium (default)"` and its stored roots now
reproduce.

Sweep after both refreshes: 48 of the SA profile's 65 entries reproduce their
stored roots; 11 are live folders (a refresh would duplicate them), 1 differs
(Real Weapon Sounds' readme names the `modloader` wrapper), and 5 cannot be
previewed (four library-only origins and one archive 7-Zip cannot list by its
non-ASCII name). Tests 626 unit + 51 smoke; clippy 0; gate 397.

### F146. A destination folder was also read as a source, then collapsed

Real Weapon Sounds ships `modloader/REAL WEAPON SOUNDS/GENRL/...` and its
readme says `1). Put "REAL WEAPON SOUNDS" to your "modloader" folder.` The line
produced two instructions: the quoted source
(`modloader/REAL WEAPON SOUNDS -> modloader`) and a spurious
`modloader -> modloader`, because the quoted destination after "to your" was
not recognised as a destination word and the package-folder scan named the
wrapper too. The coarse instruction then won. Separately, the loader-container
collapse read the ancestor `modloader` segment as part of the source's own
name and shortened `REAL WEAPON SOUNDS/GENRL` to `GENRL`, which would drop the
bank folders at the sandbox root instead of preserving the mod's virtual tree.

`is_after_destination_preposition` now allows one article or possessive between
the preposition and the quoted name ("to your modloader"), the multi-source
builder drops an item whose folder is the sentence's named destination, and
the loader-container collapse compares the source's own name rather than any
ancestor segment. Real evidence: one instruction, plan source
`modloader/REAL WEAPON SOUNDS` into the package sandbox, and
`roots: match the stored config`. An integration test imports the sentence and
asserts the single preserved root.

Sweep: 49 of the SA profile's 65 entries reproduce their stored roots; 11 are
live folders and 5 cannot be previewed. Tests 626 unit + 52 smoke; clippy 0;
gate 397.

### F147. A live folder could be re-imported and copied over itself

Eleven SA mods are adopted live folders: their stored config's `package` and
roots point at the folder under the game. Re-importing one ran the normal
staging path — copy the live folder into `library/<id>/source`, rewrite the
config — leaving a second managed revision beside the live one. The preview
only printed a caution and suppressed the root comparison, so a stale or
missing source was invisible.

An import of a live folder now looks up the stored config whose `package` is
exactly that path (case and trailing separators ignored). If one exists, the
import is refused with the mod id and guidance to manage it in place
(`adopt`/`dev-link`) or import the original archive; a first import of a folder
with no stored config still copies. The preview names the stored mod, reports
each enabled root, and flags a root whose source no longer exists in the live
folder; it states that runs deploy in place and never suggests a refresh.
Evidence: Gravity Fix and SkyGfx previews report their stored root and present
sources; a second Gravity Fix import is refused without touching the library.
An integration test covers the first import, the refusal without re-staging,
the stored-root preview, and a missing source.

The drift comparison and live-package reporting now live in
`workspace/live_package.rs` rather than the import file, so the in-place
policy has its own module. Sweep unchanged: 49/65 entries reproduce. Tests 626
unit + 53 smoke; clippy 0; gate 397.

### F148. A missing runtime file named no way to install it

The completion gate reported `missing: d3d9.dll
(1604209571_ethmods_graphics_preset)` but not how to remedy it. Runtime files
are bootstrap roots by definition, so the fix is `bootstrap-install <mod-id>`,
which the gate now names on the evidence line. A non-installable entry (the
game executable itself) keeps the plain line, so the suggestion never invites
writing over the executable. Real evidence: the SA gate now reads `missing:
d3d9.dll (...) — install with bootstrap-install ...`; the completion-gate unit
test asserts the command appears for its missing bootstrap root.

### F149. The gate counted manual steps and reviews without naming them

The completion gate reported "11 awaiting review" and "46 manual step(s)" but
named no packages, so neither line was actionable. The inventory now lists the
review-pending ids (first five) and the requirements line lists the packages
carrying the most manual steps with their external tools, largest first. Real
evidence: the SA gate now shows the five awaiting-review ids and
`1527714240_sa_directx_2.0-final: 20 step(s) (manual placement)`, `HD CJ: 6
step(s) (game saves, manual placement)`, `SA Essentials: 4 step(s) (game
executable, manual placement)`. The completion-gate test asserts both evidence
lists.

### F150. Enabled mods that install nothing were silent

Some packages keep all their content under option folders (ENB Asi vs Wrapper,
Loadscreens 2K vs 4K, font resolutions, language trees). Imported with no
selection, their stored plan has no roots and no manual steps: the mod is
enabled in the profile but a run copies nothing, and only `mod info` showed the
options. Preflight now warns for an enabled mod with no deployable root and no
manual step; when options exist it names the first choices and the re-import
command, otherwise it says the config has nothing to deploy. Real evidence: SA
names four mods (ENB Asi/Wrapper, Loadscreens 2K/4K, Mobile Font resolutions,
MixSets languages) and SR2 one; GTA V, GTA IV and SR3 have none, so the warning
does not fire on optional add-ons that still install a base. A unit test covers
the option-only case.

Sweep re-verified after the readme destination-source and loader-container
fixes: GTA V 33/33, GTA IV 36/36 stress-profile entries, SR2 4/4, Saints Row
the Third (original) 2/2, SA 49/65 (11 live folders, 5 unpreviewable). GTA IV's
37th mod (`1587730080_ivsavegames`) is deliberately not in the profile: its
three files are save games and the manager reports them as user save data, not
install content. SR3 original was previously unrecorded in the sweep; its two
mods (a save archive and a female-body wrapper with six roots) both reproduce.

### Proposed. A roots-only refresh for live-folder mods

The safe half is implemented (F147): a live folder that already backs a mod
cannot be re-imported into the library, and the preview reports its stored
roots. The roots-only writer is still proposed. Investigation found the shape:
an adopted live mod can be modelled in place the way `dev-link` already does —
`package` and `source_root` both name the live folder, and the root that covers
the package targets that same folder, which the run planner already reports as
already-present instead of copying. A live-aware `import --refresh-roots`
could then analyse the folder and write `target`/`kind` and `generated_roots`
while preserving `review`, hand notes, hand options, unknown fields and per-root
toggles, leaving the library copy and import manifest untouched. The blocker
that must be solved first: a fresh analysis can propose a different layout, not
a correction — Gravity Fix's fresh plan moves its `CLEO` folder to the game's
`CLEO/`, while its stored identity root is what currently loads — so the
refresh must preserve the identity root covering the package and refuse when
the fresh plan would relocate it. Library integrity/preflight must also not
demand a re-import for configs whose source is a live folder. Tests would cover
the metadata-preserving merge, the relocation refusal, no library writes, and
the identity/no-copy run behaviour.

### F151. Cycle diagnostics absorbed every node behind the cycle

`solve_load_order` appended every node Kahn could not emit to `cycle`, so a mod
merely depending on a cyclic pair was reported as part of the cycle. It also
filled `applied` before cycle detection, so an edge out of a cycle could be
reported applied while the emitted order violated it. The solver now probes
the unresolved subgraph for nodes that can reach themselves: `cycle` holds true
members, `blocked` holds the dependants, and `applied` is recomputed from the
final positions, excluding any edge touching a cycle. The constraint report
gains `blocked-by-cycle`; `in-cycle` now means an endpoint is a true member.
Real evidence: a synthetic two-mod `priority_above` cycle reports exactly those
two ids and refuses the order; the SA stress profile still solves with no cycle
and exits 0. Unit tests cover a cycle with a blocked dependant and an unrelated
edge applied beside a cycle. Tests 629 unit + 53 smoke; clippy 0; gate 397.

### F152. Bethesda plugin lists could not disable a plugin

`plugins.txt` marks enabled plugins with `*`; an unprefixed line is installed
but disabled. The importer treated unprefixed as "no marker", so
`--apply-activation` could enable starred plugins but never disable an
unstarred one, and the export wrote only enabled entries. The list format is
now an explicit choice (`--bethesda`) instead of a second boolean: unprefixed
lines parse as disabled and deactivate matching profile entries, the Bethesda
export writes disabled plugins unprefixed so activation survives a round trip,
and `--mo2 --bethesda` together is refused. The external-list reader and writer
moved to `workspace/external_order.rs`, keeping the solver module under the
1500-line trigger. Real evidence: a smoke test imports `*on_mod` + `off_mod`
with `--bethesda --apply-activation` (one deactivated), exports the list, and
finds `off_mod` unprefixed and `on_mod` starred. Tests 630 unit + 54 smoke;
clippy 0; gate 396.

### F153. MO2 lists lost disabled slots and separator rows

MO2's `modlist.txt` can list a disabled mod between enabled ones and can draw
group separators (`Graphics_separator`). The importer dropped disabled entries
from the order, so a round trip moved them to the bottom in id order, and it
treated separator rows as unknown mod names; the exporter never wrote
separators.

The importer now keeps every matched listed entry in its slot — activation
stays a separate `--apply-activation` decision — recognizes `_separator` rows,
and stores them as profile separators anchored above the mod listed above them.
The exporter writes `+<name>_separator` at each separator's display slot, so an
MO2 round trip reproduces `+high / -middle / +Graphics_separator / +low`
exactly. Unit tests cover disabled slots, separator import, and separator
export; a smoke test proves the round trip. Tests 633 unit + 55 smoke; clippy 0;
gate 397.

### F154. LOOT default-group rules skipped unlisted plugins

Every LOOT plugin belongs to the `default` group unless a rule names one, so a
userlist `groups: default after [base]` must order plugins that have no rule of
their own. The translator built group membership only from explicitly listed
plugins, so the rule reached nobody in that case; `groups:` rules naming a
group defined only in a masterlist were skipped silently; and a UTF-8 BOM hid
the first section, yielding an empty document.

Membership now starts from every enabled mod and assigns unlisted ones to
`default`; group rules naming an unknown group are reported in a new
`unmatched_groups` list (in JSON and the text output); and the LOOT reader
strips a BOM like the list importer. Real evidence: a `default after base` rule
produces the `base → extra` edge for an otherwise unlisted plugin, and a
userlist group `ui` with no members is reported; a BOM-prefixed document
parses. Tests 636 unit + 55 smoke; clippy 0; gate 397.

### F155. A LOOT masterlist and userlist could not be applied together

The CLI accepted one `--import-loot` path, so a masterlist and a userlist had to
be solved separately: the second solve discarded the first file's edges. The
flag is now repeatable, and the documents are merged the way LOOT merges them —
a plugin rule unions its `after`/`before`/`req` lists, a later `group`
assignment wins, and group rules union their `after` lists — before one solve.
Constraint evidence names every file. Real evidence: a masterlist
(`high after middle`) and a userlist (`low after high`) passed together produce
`middle, high, low`; a unit test covers list union and group override. Tests 637
unit + 56 smoke; clippy 0; gate 397.

The one-shot limitation remains: the merged result is written as numeric load
order, so a later `load-order --apply` recomputes from native rules and can
reorder the imported edges. Persisting imported edges per profile is still
proposed.

### F156. Ordering rules lived only in mod configs or one-shot imports

Every ordering source was global or per-mod (`priority_above`, readme order,
package metadata, the SA catalog, LOOT imports), so a user could not express
"these two mods, in this profile, load in this order" for GTA/SR, and an
imported LOOT order was lost on the next solve.

Profiles now carry `load_order_rules` (`before`/`after` mod ids), written by
`load-order --rule <before> <after>` and removed by `--clear-rules`. The solver
consumes them as `user`-source constraints, so they survive later solves and
only affect that profile. Tokens resolve through the same matcher as catalog
and readme rules; an unmatched rule is reported as `missing-mod`. Real
evidence: `--rule high low` solves to `middle, high, low`; rewriting the
numeric order and solving again keeps the rule; `--clear-rules` returns to the
numeric order. Unit tests cover the edge and the missing report, and a smoke
test proves persistence across solves. Tests 639 unit + 57 smoke; clippy 0;
gate 397.

### F157. A preferred conflict pair did not survive the next solve

`conflict-prefer <profile> <winner> <loser>` moved the loser after the winner by
rewriting numeric load order only, so any later `load-order --apply` recomputed
from unrelated constraints and could put the pair back. The command now also
stores a profile rule (`winner` before `loser`), which the solver consumes as a
`user` constraint (F156), so the choice persists until explicitly cleared.

Real evidence: preferring `a` over `b`, reversing the numeric order, then
applying the solver still yields `a, b`; the existing unit test now also asserts
the stored rule. Tests 639 unit + 58 smoke; clippy 0; gate 397.

### F158. Catalog rules were gated to San Andreas

The compatibility catalog (`priority_above` rules from the bundled
`rules/sa-compat.json` plus the user's `compatibility_rules` file) was skipped
unless the detected adapter was SA, so a user could not give GTA IV/V or Saints
Row the same declarative ordering vocabulary. Rules now carry an optional
`adapter` scope: the bundled SA rule is scoped to `gta-sa`, while a user rule
with no scope applies to any detected game. The planner builds catalog edges
from whichever rules apply to the current adapter.

Real evidence: a user catalog with `"adapter": "gta-iv"` orders two GTA IV mods
through `load-order --config` (the constraint reports its `catalog` source),
and the SA stress profile still shows its catalog constraints applied. Unit
tests cover the scoped/generic parse and the `applies_to` predicate; a smoke
test proves the GTA IV path. Tests 640 unit + 59 smoke; clippy 0; gate 397.

### F159. An applied LOOT order was forgotten by the next solve

Importing LOOT rules with `--apply` wrote the numeric order, but nothing kept
the imported edges, so a later `load-order --apply` recomputed from
catalog/readme/profile rules and could undo them. Applying a LOOT import now
also stores each derived edge on the profile as a rule with `source: loot` and
the LOOT file list as evidence, deduplicated against rules already present (a
user rule for the same pair is not overwritten). Later solves consume them as
ordinary profile rules; the text output reports how many were stored.

Real evidence: import `low after high`, reverse the numeric order, solve again
— the order is still `middle, high, low`; a second identical import adds zero
rules. Unit tests cover dedupe and provenance, and a smoke test proves the
later solve. Tests 641 unit + 60 smoke; clippy 0; gate 397.

### F160. LOOT anchors and aliases were read literally

LOOT masterlists share ordering values with YAML anchors/aliases
(`after: &base [a, b]` then `after: *base`) and use a `common:` section for
shared metadata. The reader ignored `common:` harmlessly, but an alias in an
ordering field became the literal `*base`, losing the rule. The LOOT reader now
resolves anchors on scalar and flow-list values and expands aliases outside
quoted strings, splicing an anchored flow list into another flow list; anchors
on mapping items (the messages this reader ignores) stay untouched.

Real evidence: a fixture with an anchored `after` list and `group`, a
whole-value alias, and an alias inside a flow list parses to the intended
values. Tests 642 unit + 60 smoke; clippy 0; gate 397.

### Load-order audit — closed

A read-only audit of the solver and the external formats found the tooling
credible but weaker than LOOT/MO2 in several areas. All of them are now
addressed: cycle diagnostics (F151), Bethesda activation (F152), MO2 disabled
slots/separators (F153), LOOT default groups/BOM (F154), composable LOOT
imports (F155), profile-scoped user rules (F156), conflict-derived ordering
(F157), adapter-scoped catalog rules (F158), persisted LOOT edges (F159), YAML
anchors (F160), and a distinct `missing-requirement` report for LOOT `req`
(F163).

One deliberate scope boundary remains: LOOT `req` is advisory ordering, not a
declared dependency imported into `mod.json`. Importing it as a dependency
would duplicate LOOT-owned state without a merge/staleness policy; the report
now names the missing requirement instead.

### F161. A double-encoded package path hid a real archive; missing origins were silent

The Anima archive's config stored `AnimaÃ§Ã£o de Ferimento.rar` (its UTF-8 bytes
read as Latin-1), so the manager could not find the file even though
`Animação de Ferimento.rar` exists on disk; and no diagnostic named mods whose
origin path was gone. Preflight now warns when an enabled mod's absolute
package path is missing. If a double-encoded variant of the path exists, the
warning names the real file and suggests `mod repair-package <id>`, which
updates only the `package` field after verifying the recovered file exists,
preserving every other field and hand edit.

Real evidence: the Anima config was repaired in place, and its dry run now
reports `roots: match the stored config`; preflight lists only the four
genuinely deleted staging origins (earshotmod, livelytrailers, spreadfix,
vehdeform1). The sweep is now SA 50/65 (11 live folders, 4 unpreviewable).
Unit tests cover the mojibake recovery and the lossless config edit; a smoke
test exercises the CLI command. Tests 645 unit + 61 smoke; clippy 0; gate 397.

### F162. A legacy-encoded readme corrupted an install-root path

RoSA Evolved's install instructions are Windows-1252, but readme text was
decoded as UTF-8 lossily: `2-acordo de licença.txt` became `...licen�a.txt` in
a readme-derived install root. The library file has the real name, so doctor
reported the root's source as missing and a run would have skipped it.

Two fixes at the encoding layer, where the damage happened: text that is not
valid UTF-8 now decodes as Windows-1252 (with a matching encoding so a line
patch writes the same code page back), and both 7-Zip listings request
`-sccUTF-8` so archive entry names are emitted as UTF-8 instead of the console
code page. The RoSA plan now carries the correct file name; the mod was
refreshed and its dry run reports `roots: match the stored config`, and doctor
no longer reports the missing source. A unit test covers the cp1252 round trip.

The UTF-8 listing also exposed a readme whose file name is Unicode-styled
(`𝗥𝗘𝗔𝗗𝗠𝗘 𝗣𝗟𝗘𝗔𝗦𝗘.txt`), which the lossy listing had hidden. With that
readme read, the NextGen Weapon Sounds plan no longer collapses the author's
`modloader/EarShotMod/EarShot` tree one level; the plan keeps the `EarShot`
folder the author shipped and was refreshed to match. Listings also strip a
leading BOM that `-sccUTF-8` can emit.

Sweep after both refreshes: SA 50/65 (11 live folders, 4 missing origins), GTA
V 33/33, GTA IV 36/36, Saints Row 2 4/4, Saints Row the Third 2/2. Tests 646
unit + 61 smoke; clippy 0; gate 397.

### F163. A missing LOOT requirement looked like an ordinary ordering miss

LOOT's `req` entries became ordering edges (the required plugin loads first),
but a target with no enabled mod was reported with the same `missing-mod`
status as an `after`/`before` miss. A masterlist naming an uninstalled
requirement therefore looked like an optional ordering hint. A missing `req`
target now reports `missing-requirement`; ordinary ordering targets keep
`missing-mod`. The existing CLI fixture (a `req: ['absent_mod']` alongside an
`after` rule) asserts the new status.

This closes the load-order audit. LOOT requirements remain advisory ordering,
not imported dependencies: duplicating them into `mod.json` would create a
second owner for the same state without a merge/staleness policy, so the report
now names the requirement instead.

### F164. Config keys differing only in case looked like separate settings

FusionFix's real `GTAIV.EFLC.FusionFix.ini` uses `DefaultCameraAngleInTLAD` in
one provider and `...TLaD` in another. INI sections and keys are
case-insensitive, but preset identity was exact, so the diff showed two
one-sided settings instead of one override, and a mix selector for one spelling
missed the other.

Preset comparison and mixing now use a case-insensitive section/key identity
while preserving each file's spelling: diffs merge the variants into one
override, and a mix patches the base file's own key spelling (an overlay-only
key keeps its spelling). Selectors (`Section/Key`, a bare key, `Section/*`)
match case-insensitively. Real evidence: the FusionFix diff now reports
`[MISC] DefaultCameraAngleInTLaD: base=1 overlay=0`, and
`preset mix-profile --only "misc/DefaultCameraAngleInTLAD" --dry-run` produces
one operation. A unit test covers both. Tests 647 unit + 61 smoke; clippy 0;
gate 397.

### F165. Phase-readiness snapshot (verified, not gameplay-validated)

Every GTA/SR stress profile reproduces its stored plans after the last
refreshes: SA 50/65 (11 owner-managed live folders, 4 genuinely missing
origins), GTA V 33/33, GTA IV 36/36, Saints Row 2 4/4, Saints Row the Third
2/2. The per-game completion gates measure:

- SA: 3 ok, 4 attention, 1 blocked (13 preflight blockers, all review states),
  3 manual; 46 manual steps; 43 runtime files with 1 missing (`d3d9.dll`,
  ethmods preset) and the `bootstrap-install` command named; 1 conflict; 9
  retained journals.
- GTA V: 3 ok, 4 attention, 1 blocked (9 review states), 3 manual; 187 manual
  steps; 1 missing runtime file (`dinput8.dll`, ScriptHookV) with
  `bootstrap-install` named; 2 conflicts.
- GTA IV: 4 ok, 3 attention, 1 blocked (21 review states), 3 manual; 292 manual
  steps; 6 runtime files present (2 differ); 165 conflicts with line-level
  review.
- Saints Row 2: 6 ok, 2 attention, 0 blocked; 6 manual steps; 3 conflicts.
- Saints Row the Third: 7 ok, 1 attention, 0 blocked; 3 manual steps.

Composition was exercised on real data: composing `*fonts.txd` from Atmosphere
produced a one-file package, replaying the saved plan reproduced it apart from
the manifest path in its README, and re-importing the composed folder plans one
clean sandbox root.

Owner-gated items, deliberately not worked around: review approvals for
img-pack-shaped packages (11 SA, 9 V, 21 IV) block runs by policy; runtime
layers (`d3d9.dll`, `dinput8.dll`) install only through explicit
`bootstrap-install`; 11 SA live folders are managed in place and a refresh would
duplicate them; the 4 missing SA origins have no equivalent package on disk
(vehdeform's candidate zip is password-protected; the LivelyTrailers bundle is
not the extracted mod); the real SA profile `save-july-2026`, two run journals
and `F:\build\stress` remain untouched; real gameplay validation is the
owner's alone.

The phases are complete as far as package-shape, plan, data-integrity and
diagnostic engineering can take them without those decisions. Further work
should not invent corpus changes inside the phases.

### F166. Randomized invariants for the solver, config mixing and decoding

The testing requirements ask for property-based and adversarial coverage; the
solver, preset mixer and decoder are pure, so they can be stressed with a small
deterministic generator instead of a new dependency. Three tests over fixed seed
ranges:

- Load-order solver: 50 random acyclic graphs (2–9 nodes, random edge subsets)
  always emit an order satisfying every edge, report no cycle, mark every edge
  applied, and solve identically twice.
- Preset mixing: 40 random key sets across two sections with random overlays;
  mixing never adds or removes a line, never changes an untouched line, applies
  every selected value, and a second identical mix is a no-op.
- Text decoding: 100 random non-NUL byte sequences round-trip through the
  detected encoding (UTF-8 or Windows-1252), pinning both directions of the new
  cp1252 table.

These guard the layers the real corpus stressed: solved orders, preset
remixing, and archive text. Tests 650 unit + 61 smoke; clippy 0; gate 397.

### F167. A large preset mix was quadratic

Mixing a 20,000-line preset with 10,000 updated keys took 67 seconds: every
`set-key` patch rescanned the whole file (O(patches × lines)). ENB, ReShade and
other INI presets are exactly this shape, so the cost was user-visible on large
configs.

`apply_line_patches` now detects an all-`set-key` batch (what every preset mix
produces), indexes key lines by section/key once, and applies each patch to the
indexed lines; missing keys are inserted with the same placement rules. The same
large mix now takes about 0.05 s of CPU (about 1 s wall including process start
and file I/O) and produces **byte-identical** output to the old path. A
regression test mixes 20,000 lines with 10,000 patches under a generous
20-second bound (the old path took 67 s in the same debug build). A 5,000-node
load-order graph also solves completely within a 15-second bound (about 1.4 s
measured).

Tests 652 unit + 61 smoke; clippy 0; gate 397.

### F168. Patch application under degenerate input

Failure-injection coverage for the patch layer now exercises the inputs real
mods and hand edits produce: duplicate key lines in one section (every
occurrence replaced, unrelated lines kept, the patch counted once), a file with
no final newline (the newline is not invented), a malformed `[SECTION` header
(treated as ordinary text, not a scope boundary), a patch naming a section that
does not exist (the section is appended without touching existing content), and
a mixed batch where a line replacement runs before a key patch (ordering
preserved). Each case asserts the exact resulting text, so a future fast path
or refactor cannot silently drop lines.

Tests 653 unit + 61 smoke; clippy 0; gate 397.

### F169. Patching a Windows config silently rewrote its line endings

`apply_line_patches` splits with `str::lines`, which strips a trailing `\r`,
then joins with `\n`. Patching any CRLF config therefore rewrote every line
ending in the file — a silent format change to user-owned state, even when only
one key changed.

The patcher now records whether the input uses CRLF and joins (and terminates)
with that convention; a file without a final newline still gets none. Verified
on the real FusionFix `GTAIV.EFLC.FusionFix.ini`: a one-key mix keeps all 35
CRLF endings and preserves the line's spacing (`AimingZoomFix = 9`). The fast
`set-key` path and the mixed path both honour the convention; unit tests cover
CRLF with and without a final newline.

Tests 654 unit + 61 smoke; clippy 0; gate 397.

### F170. A legacy code-page preset could not be read or mixed

`preset diff`, `inspect`, `mix`, `mix-plan` and `export-patches` read the base
file with `read_capped`, which decodes as UTF-8 and refuses anything else.
ENB/ReShade presets are commonly written in Windows-1252 (the same code page
issue F162 fixed for readmes), so a preset carrying an accented shader name
(a cp1252 fixture reproduces it) failed with `is not valid UTF-8`; and even a
lossy read would have written the mixed result back as UTF-8, silently
changing the file's code page.

`read_preset_document` now decodes with the shared `decode_text_with_encoding`
fallback (UTF-8, UTF-16 BOMs, Windows-1252), strips a UTF-8 BOM and enforces the
`MAX_CONTROL_FILE_BYTES` cap, returning the text together with its encoding.
`preset mix` and `mix-plan` write the output with `encode_text` in the base
document's encoding through the new `write_bytes_atomic`; `diff`,
`export-patches` and the profile-level mix/diff paths read providers the same
way. JSON outputs (patch documents, saved plans, reports) stay UTF-8 text.

Verified on a cp1252 fixture (`Name=Animacção`, bytes `0xE7 0xE3`): diff
succeeds, the mix applies the selected key and the output keeps the original
bytes and CRLF endings. A unit test round-trips decode → `encode_text` to the
exact source bytes; a smoke test drives the binary end to end.

Tests 656 unit + 62 smoke; clippy 0; gate 397.

### F171. Five real configs were missing from the composition list

`configs` (the list a compose/mix picks from) read each provider's copy with
`read_capped`, which decodes as UTF-8 only. Any config saved in a legacy code
page was silently skipped by `let Ok(text) = … else { continue }`. A sweep of
the SA library found 90 non-UTF-8 text files, several of them live configs:
`enbeffectprepass.fx.ini` (ethmods graphics preset), Atmosphere Interface's
`Enhance ParticleTXD.ini`, `Ladders - Subir escadas`' ini and
`FirstPerson.cfg`. The profile listed 123 configs and omitted all five.

The capped decode now lives in one general helper,
`read_text_any_encoding_capped(path, limit)`, which detects the encoding,
strips a UTF-8 BOM and refuses an oversize file before it reaches memory.
`read_preset_document` delegates to it (keeping the encoding for write-back,
F170), and `list_profile_configs` uses it, so a legacy-encoded config lists
with its setting count. Verified on the real SA profile: 123 → 128 configs,
the five new entries reporting 42, 1, 2, 42 and 100 settings. A unit test
covers decode + cap; the workbench smoke test now includes a cp1252 config.

Tests 657 unit + 62 smoke; clippy 0; gate 397.

### F172. A mix could replace a character its base code page cannot hold

Writing a mixed preset back in the base file's code page (F170) used the
lossy encoder: any character missing from Windows-1252 became a literal `?`.
Mixing a UTF-8 overlay value containing, say, `Ω` into a cp1252 base would
therefore write a corrupted value while reporting success — the same
silent-replacement problem the encoding work set out to avoid. Profile
patches had the identical risk at deploy time: a patch value is UTF-8 from the
profile JSON, but the destination config may be cp1252.

`encode_text_strict` now errors with the unrepresentable characters (up to
five, as `U+XXXX`) instead of substituting; `preset mix`, `preset mix-plan`
and the run's profile-patch writer use it. The lossy `encode_text` remains for
round-trip tests and internal use. A refused mix writes no output file; a
refused patch fails the run with the target named, and any earlier patched
targets are journaled for `cleanup-run`. UTF-8 and UTF-16 writes are unchanged.

Tests 658 unit + 63 smoke; clippy 0; gate 397.

### F173. An undecided conflict looked like a binary quiet copy

When a profile's `winners` patterns name different mods for one target, no mod
copies the file (`pick_effective_winner` returns none) and preflight blocks the
run. `conflicts --diff` counted those targets under "without line review
(binary or unreadable copies)", so the one report that walks conflicts line by
line blamed a binary and never named the target or the disagreeing claims; the
plain conflict list also printed `winner ` with a blank. Preflight's own
warning sample printed the same empty winner.

`ConflictDifferenceReport` now has an `undecided` list (target, providers,
claims), the text header counts it separately, and each undecided target is
printed with its claims. Preflight's example line says `(winner undecided)`.
The IV stress profile is unchanged (165 conflicts: 21 differing, 34 identical,
110 binary; 0 undecided); a new smoke fixture with two disagreeing patterns
proves the JSON list, the text listing, the preflight override and the
undecided label. The conflict-diff tests now live in `tests/smoke_conflicts.rs`
so neither file crosses the 1500-line trigger (which the first draft did).

Tests 658 unit + 64 smoke; clippy 0; gate 397.

### F174. The game executable was reported as an ordinary file overwrite

Every SA stress run reported one file conflict, `gta_sa.exe`, and `conflicts
--by-mod` offered a winner/loser pair for it; preflight said the file "would be
overwritten by later mods". But a run never copies the game executable (F13's
copy-time guard journals `blocked_bootstrap`), so no ordering move can flip it
and no run overwrites anything. Save files shipped by two packages had the same
false framing.

`ProfileConflict` now carries a `protected` kind (`runtime-layer` for the
executable and loader proxies, `save` for adapter save names). The
`conflicts` text marks each one (`[protected: runtime-layer; a run never copies
it]`) and counts them separately; `--by-mod` and its winner/loser pairs skip
them, so ordering advice no longer points at files that cannot be copied;
`conflicts --diff` has a `protected` bucket instead of counting them as
unreviewed binaries; preflight splits "N file(s) overwritten" from "N shared
target(s) a run never copies"; and the mod-details Conflicts tab labels the row
`protected` and offers no keep-mine patch for it. `explain` carries the same
kind (`protected=runtime-layer (a run never copies it)` in text, a `protected`
field in JSON), so the diagnostic preflight points at explains why load order
cannot resolve it. The completion gate's conflict item counts copyable targets
only and names protected ones in its detail, so SA's conflict item is `ok`
(0 copyable, 1 protected) and the gate measures 4 ok / 3 attention / 1 blocked
(the F165 snapshot predates this). Verified on the real SA profile: the only
conflict is the executable, marked protected, with empty by-mod/pairs, the new
preflight sentence and `explain gta_sa.exe` naming the protection. IV/V/SR have
no protected conflict targets.

Tests 658 unit + 65 smoke; clippy 0; gate 397.

### F175. A large conflict diff had no per-target cap

`conflicts --diff` on the GTA IV profile printed 3158 lines (1.1 MB) for 21
targets, with the largest target alone holding 174 setting overrides; `--limit`
caps the number of targets but nothing caps a single target's line evidence, so
the report the UI points users at is hard to review in a terminal.

`--lines N` now caps the keyed differences printed per provider comparison, with
a `... N more difference(s); raise --lines or use --json` note; the JSON report
stays complete, and the flag without `--diff` or below 1 is a usage error. On
the real IV profile `--lines 20` compresses 3158 lines / 1.1 MB to 932 lines /
310 KB with 24 truncation notices. The smoke fixture now has two differing keys
and asserts the cap, the note, the JSON completeness and both refusals.

Tests 659 unit + 65 smoke; clippy 0; gate 397.

### F176. A readme overwrite counted as a mod conflict

The GTA V stress profile's two file conflicts were `ExtendedCameraSettings.ini`
(a real config override) and `readme.txt` — two mods install a readme to the
game root. The readme counted as a conflict in the gate, in `--by-mod`
winnings/losses and in `--diff`, even though overwriting one documentation file
with another has no functional effect and load order cannot matter.

`ProfileConflict` now carries `documentation` (readme, licence, system metadata
or a documentation-format document such as `.md`/`.nfo`/`.pdf`). Generic `.txt`
is deliberately not enough: GTA IV/V `commandline.txt` and engine data tables
are functional, so only documentation-looking names qualify. Documentation
targets are labelled `[documentation-only; no functional effect]` and counted
separately in `conflicts`, skipped by `--by-mod`/pairs, counted as a
`documentation` bucket in `--diff`, omitted from preflight's overwrite warning,
counted apart by the completion gate, and labelled by `explain` and the
mod-details Conflicts tab. Verified on the real GTA V profile: 1 functional
conflict plus 1 documentation-only (the `readme.txt` pair is gone from
ordering), while SA/IV/SR2 counts are unchanged.

Tests 659 unit + 65 smoke; clippy 0; gate 397.

### F177. Inline comments read as setting changes

FusionFix configs spell settings as `Key = value // note`. `parse_preset` keeps
the whole remainder as the value, so `diff-profile` compared the comments too:
on the real `plugins/GTAIV.EFLC.FusionFix.ini` (four providers) 6 of 81
differences were the same value with a different note (`VehicleBudget` 0 vs 0,
and the sensitivity ranges), and `preset mix-profile --from fusion_fix-234`
reported 9 operations where 6 would only have rewritten a comment.

`comparable_preset_value` drops a trailing inline `//` comment (space or tab
before the slashes, the FusionFix convention) for difference and mix-selection
equality; a value that really differs is still patched with the overlay's full
line, and comment-only keys are left alone. Verified on the real FusionFix
config: differences 81 → 75 and dry-run operations 9 → 3, the three remaining
being real value changes (`FpsLimit -2 → 0`, `DefaultCameraAngleInTLaD 1 → 0`,
`ExtraDynamicShadows 2 → 1`). A unit test covers comment-only equality, the
tab-separated form and a real difference. An inline `;` is still data: only the
`//` convention is treated as a comment.

Tests 660 unit + 65 smoke; clippy 0; gate 397.

### F178. A commented section header put every later setting in the wrong section

ENB configs spell section headers with a trailing comment: `[LIGHT1] // sirens`.
All three section parsers (`parse_preset`, the patch applier's `section_name`,
and the conflict line differ's `section_header_name`) required the trimmed line
to end in `]`, so such a header was not a header: every following setting kept
the previous section. On the real iCEnhancer High/Medium quality presets this
was destructive: a `preset mix --only *` claimed 20 operations and rewrote 21
lines, setting all six `[LIGHT1..6] LightIntensity` values to the last one's
7.5 and the `[REFLECTION1..3]` values to another section's numbers. The
conflict line differ had the same wrong identities.

One `section_header_name` now lives in `parsing` and takes the name between `[`
and `]`, ignoring anything after the bracket; the preset parser, the patch
applier and the line differ all use it. Verified on the real iCEnhancer pair:
the same mix now applies 5 operations and changes exactly 5 lines (the five
quality settings), byte size and all 281 CRLF endings preserved, with
`LIGHT1`/`LIGHT2`/`REFLECTION1`..`3` scoped correctly. Unit tests cover the
shared parser, parse-level scoping, a one-section mix, and comment-only
settings.

Tests 662 unit + 65 smoke; clippy 0; gate 397.

### F179. A hand-written patch's key case could append a duplicate setting

Preset diff/mix has treated INI sections and keys case-insensitively since
F164, but the patch applier compared both exactly. A `profile-patch --op
set-key --key armor --section health` against a file spelling `[health] armor`
therefore matched nothing and inserted a second key (or a new section) instead
of editing the existing line — the same class of duplicate-setting bug F164
fixed for mixing, left in the write path a user drives directly.

`section_matches`, the set-key/remove-key key comparisons and the indexed
all-`set-key` lookup now compare ASCII case-insensitively while the replacement
keeps the file's own key spelling (as before), and a missing key is inserted
into an existing section regardless of case. Unit tests cover the indexed and
sequential paths, remove-key and insertion; the smoke test now writes a
lower-case `--key ARMOR --section HEALTH` patch and checks the run edited
`[health] armor` rather than duplicating it. No real profile carries such a
patch today, so this is proven by the fixtures, not the corpus.

Tests 663 unit + 65 smoke; clippy 0; gate 397.

### F180. Conflict line diffs counted comment-only changes as overrides

F177 made preset diff/mix ignore a trailing inline `//` comment, but the
conflict line differ compared whole lines. On the real GTA IV profile the
FusionFix ini showed `RecoilFix = 1 // note` vs `RecoilFix = 1`,
`AimingZoomFix`, `CutsceneFpsLimit` and `ExtraInfo` as overrides when only the
comment (or spacing around `=`) differed.

`config_lines_unique_to` now builds a setting identity from the section, the
key and the value with a trailing inline `//` comment removed and spacing
around the separator trimmed; lines without a separator keep their whole text,
so `handling.dat`, `.ide` records and timecyc rows compare unchanged. The
comment-stripping helper moved to `parsing` and is shared with preset mixing
(F177). Verified on the real GTA IV conflict diff: total overrides drop 463 →
453 and the four comment-only FusionFix overrides disappear, leaving the real
value changes (`ExtraDynamicShadows 2 vs 1`, `FpsLimit -2 vs 0`). A unit test
covers comment and separator-spacing equality plus real differences.

Tests 664 unit + 65 smoke; clippy 0; gate 397.

### F181. The two Proper Fixes variants could not be related by a rule

The SA stress profile enables both `proper_fixes` and
`proper_fixes_for_rosa_evolved`. Their readmes make the relationship explicit —
the RoSA build is "a version for use with RoSA Evolved only" and says to delete
the old folder first — and the packages confirm it: both install a `Proper
Fixes` ModLoader folder with the same 146 relative paths and no unique file, so
whichever copy has lower priority is fully shadowed. The catalog could not
express "both of these exact mods" because a `when` token is matched as a
substring and `proper_fixes` also matches `proper_fixes_for_rosa_evolved`.

Rule tokens now accept `=name` as one exact id (bare tokens keep the family
substring semantics), and the catalog gains
`proper-fixes-standard-and-rosa-variant` (warning: same file tree, lower copy
shadowed, enable only one). Verified on the real SA profile: `compat` lists the
new warning and preflight's warning count rises 32 → 33 with the gate summary
unchanged. Unit tests prove the exact token fires only with both ids and never
with the RoSA variant alone.

Tests 665 unit + 65 smoke; clippy 0; gate 397.

### F182. Conflict pairing missed keys that differ only in case

F164 made preset diff/mix treat INI keys and sections case-insensitively, but
the conflict line differ still keyed settings by their exact spelling. On the
real GTA IV FusionFix pairs this split a real override: the winner's
`DefaultCameraAngleInTLaD = 1` and a loser's `DefaultCameraAngleInTLAD = 0`
printed as "winner adds" plus "loser only" instead of one override, and
`PedDeathAnimFixFromTBoGT` vs `...TBOGT` with the same value 1 counted as two
changes.

Setting identity and pairing now compare sections and keys ASCII
case-insensitively; the display label keeps the winner's spelling
(`MISC/DefaultCameraAngleInTLaD`). Verified on the real GTA IV report: the
camera-angle pair is one override with both line numbers, the equal-value
ped-death pair disappears, and no cross-side case-variant key pairs are left
unpaired. A unit test covers both real spellings.

Tests 666 unit + 65 smoke; clippy 0; gate 397.

### F183. Preflight said every shared file would be overwritten

Preflight's file-conflict warning counted every shared target as "file(s) are
overwritten by later mods". On the real GTA IV profile it said 165 overwritten,
but `conflicts --diff` proves 34 of those are byte-identical (the providers ship
the same file, so load order changes nothing); SA's shared executable and GTA
V's readme were already classified away by F174/F176. The claim was false for a
fifth of the reported files and preflight has no identity check to base it on.

The warning now says the files are shared by more than one mod and the
later-loaded copy lands, and it points at `conflicts --diff` for line
differences and byte-identical copies; the module doc and `conflicts` help use
the same wording. Verified on the real IV preflight: `165 file(s) are shared by
more than one mod` with the diff pointer. The preflight unit test and the
protected-target smoke assertion check the new sentence.

Tests 666 unit + 65 smoke; clippy 0; gate 397.

### F184. Generic readme advice accused unrelated mods of being incompatible

The real Proper Fixes readme says "If any mod causes conflict with this one,
ask the mod author to adapt it. It usually causes conflicts with other mods
that replace the game's original .ipl and .ide files" and "If you find any
bugs, make sure it's caused by this mod and not conflict with another one". The
readme parser stored both as conflict entries, and preflight's name match then
accused `esrgan_original_peds_vary` (shares the word "original") and
`sa_mixsets_password_mixmods.com.br` (shares "mixmods" with the sentence's site
mention) as incompatible — four false warnings on the SA profile.

A readme line that opens conditionally about an unspecific actor ("if … any
mod / another one / other mods") is advice, not a named incompatibility:
`has_conflict_marker` excludes it, so it is no longer stored as a conflict
entry. The marker helpers moved to `parsing/readme_markers.rs` so the parser and
preflight share them, and preflight also skips generic entries already stored in
configs imported before the fix. Verified on the real package: analyzing the
Proper Fixes source now lists only its genuine do-not-install conflict; SA
preflight has 0 readme-conflict warnings (was 4) while IV's four genuine
iCEnhancer/FUSIONFIX/DXVK warnings remain. A smoke test imports a package with
the real advice lines and asserts none is stored.

Tests 666 unit + 66 smoke; clippy 0; gate 397.

### F185. Repeated token-table keys were paired into invented overrides

Conflict pairing keys a changed line by its first token. `timecyc.dat` is a
token table whose first token repeats up to ten times (216 lines, 42 distinct
tokens on the real GTA IV file), so the pairer matched the first winner line of
a token with the first loser line of that token and presented two unrelated
weather rows as one override — e.g. `override 50: winner L3 … loser L37` — while
the remaining rows spilled out as adds/omits.

`unique_lines` now records whether a line's pairing key repeats in its whole
source document (`LineAt.ambiguous_key`), and `pair_lines_by_key` only pairs a
key that is unique on both sides. Verified on the real IV report: every
remaining `timecyc`-family override is on a key that occurs exactly once in its
winner file (zero repeated-key overrides remain; the arbitrary `50`/`96` pairs
are now one-sided), while INI keys and unique record tokens (`APC`, `152`, `217`)
still pair. Unit test covers repeated keys staying one-sided.

Tests 667 unit + 66 smoke; clippy 0; gate 397.

### F186. A failed import left an invisible library folder

The GTA V batch-25 encrypted nested archive failed its first import and left
`library/realistichnye-hd-jeffekty-nextgen_1678611309_111318` — an empty folder
with no `import.json` and no `mod.json`. `mod list`, `doctor`, `gc` and `mod
remove` never mentioned it; only a manual directory listing showed it.

Doctor's library check now also reports library folders no imported mod
references that carry no import manifest (a kept library always has one, so
`mod remove --keep-library` is not mistaken for debris). It names the folder and
suggests re-importing or removing it; it does not delete owner state. Verified on
the real GTA V root: doctor lists the aborted folder and no other; SA, IV and
SR2 report none. A unit test covers the referenced/manifest case and the aborted
one.

Tests 668 unit + 66 smoke; clippy 0; gate 397.

### F187. A UTF-8 BOM corrupted the first line of an inspected config

`decode_text_keeping_lines` (conflict diffs) and `decode_text` (readme text,
doctor build ids) kept a UTF-8 BOM as a leading U+FEFF. A BOM'd config's first
`[Section]` header then failed to parse, putting the first block in the previous
(nonexistent) section, and a BOM'd first key did not pair with the same key in a
provider whose copy lacked the mark. The corpus has five such configs (four
SA_DirectX `modloader/.data/config.ini` option copies and GTA V
`AddonSpawner/settings_general.ini`).

The inspection helpers now strip a leading UTF-8 BOM; the raw decoder still
keeps it, so the patch writer re-encodes a BOM'd file with its mark intact. A
smoke fixture pairs a BOM'd `[GENERAL] Quality` line with an unmarked one and
asserts one `GENERAL/Quality` override with no BOM in the report; a unit test
covers decode stripping and byte-exact re-encoding.

Tests 669 unit + 67 smoke; clippy 0; gate 397.

### F188. Doctor told the user to prepare-run a runtime loader a run never copies

On the real GTA V root doctor's "No dinput8.dll or version.dll ASI loader found"
finding said `dinput8.dll` "is in imported mod `scripthookv_1.0.3095.0`; enable
it in the profile and run prepare-run". dinput8 is a proxy loader classified as
a bootstrap root: a run skips bootstrap roots by design, so the advice would
have done nothing. (The same hint is correct for `ScriptHookV.dll`, ordinary
content a run does copy.)

`provider_hint` now kinds the provided file: a runtime-layer name gets
"install it once with `bootstrap-install <the actual mod id>` (runs never copy
runtime files)"; ordinary content keeps "enable it in the profile and run
prepare-run". Verified on the real GTA V doctor: the loader warning now names
`bootstrap-install scripthookv_1.0.3095.0`, while the ScriptHookV.dll warning
still says to prepare-run. Unit test covers both sides.

Tests 670 unit + 67 smoke; clippy 0; gate 397.

### F189. `--by-mod` called every shared landing a win or a loss

`conflicts --by-mod` described its counts as "wins" and "losses" and its pairs as
"B beats A on N files", which reads as a functional override. On the real
Saints Row 2 profile the pair covers 3 files but 2 are byte-identical (the
providers ship the same archive), and the real IV profile's 165 targets include
34 identical copies. Computing identity in by-mod would hash every target
(about 6x the command's current cost), so the counts stay landing counts and the
wording now says so: "wins = this mod's copy lands", pairs "land over … for N
shared file(s)", with a pointer to `conflicts --diff` for byte-identical copies.
The UI pair row and hover text use the same language; the smoke assertion checks
the new line.

Tests 670 unit + 67 smoke; clippy 0; gate 397.

### F190. The support bundle reported a bare conflict total

`support-bundle`'s `state.json` reported `conflicts` as one number — 1 on the
real SA root, which is the protected `gta_sa.exe` choice a run never copies —
and the markdown summary line said only "File conflicts: 1". A reader of the
diagnostic bundle could not tell a functional override from a protected or
documentation-only target, unlike `conflicts` itself.

`StateReport` now also carries `protected_conflicts` and
`documentation_conflicts`, and the markdown line reads
"File conflicts: N (P protected, D documentation-only)". Verified on a real SA
support bundle: `conflicts: 1, protected_conflicts: 1, documentation_conflicts:
0`. The markdown unit test asserts the new line.

Tests 670 unit + 67 smoke; clippy 0; gate 397.

### F191. The gate's conflict item ignored undecided external-tool targets

The gate's "File and semantic conflicts explained" item counted copied-file
conflicts only. The real GTA V profile has 1 functional file conflict (plus one
documentation-only) but 120 shared external-tool targets that mods write inside
`update.rpf`, all undecided, and the gate called the item `attention` without
naming any of them; `collect_mod_conflict_summary` already computed that
picture but the gate did not use it.

The item now adds `collect_mod_conflict_summary`'s step counts: the detail names
"{N} shared external-tool target(s), {M} undecided", and undecided steps hold
the item at `attention` even when no copied file conflicts (the state the
summary's own doc calls out). Verified on the real profiles: GTA V now reads
"1 conflicting target(s), 0 protected, 1 documentation-only; 120 shared
external-tool target(s), 120 undecided"; IV and SA keep their previous text. The
`targets` smoke test asserts the gate detail and status with undecided `.oiv`
targets.

Tests 670 unit + 67 smoke; clippy 0; gate 397.

### F192. The manager could not import a wrap it had exported

`wrap export` writes each root's kind with `TargetKind`'s spelling. For
`direct-managed` roots (26 of the real GTA IV profile's roots use it) the wrap
reader rejected the manifest — `install_roots[0].kind is unsupported:
direct-managed` — and `scripts` was missing from the allowlist too. Re-importing
the real Saints Row 3 Female Nude wrap failed outright.

The reader now has one kind parser (`target_kind_from_manifest`) that both
validates and maps every spelling the exporter can write, including
`direct-managed` and `scripts`; the separate allowlist is gone. Verified
end-to-end on the real SR3 package: the exported wrap imports back with its six
`direct-managed` roots, two option groups and one manual step. A smoke test
exports a wrap with `direct-managed` and `scripts` roots and re-imports it,
asserting both kinds survive.

Tests 670 unit + 68 smoke; clippy 0; gate 397.

### F193. The wrapper manifest became mod content and blocked a re-export

Re-importing the real Saints Row 3 Female Nude wrap listed `wrap.json` as a
manual placement step ("no install rule recognises this file"), and the manifest
was extracted into the library source. Exporting that imported mod again then
failed — `mod source already contains wrap.json; cannot write the manifest` — so
import → export did not round-trip.

The manifest is now read before classification and its entry removed from the
package content; a wrap import strips the manifest from the staged source, and
`wrap export` skips a legacy source copy instead of refusing. Verified on the
real SR3 round-trip: the library source holds only `SR3_Female_Nude_V.2`, the
import reports no manual steps, its two option groups survive, and a second
export succeeds. The wrap smoke test now asserts no manifest manual step, no
`wrap.json` in the source, and a successful re-export.

Tests 670 unit + 68 smoke; clippy 0; gate 397.

### F194. Doctor told an enabled mod to enable itself

The GTA V doctor said `ScriptHookV.dll` "is in imported mod
`scripthookv_1.0.3095.0`; enable it in the profile and run prepare-run", but the
active `stress-test` profile already enables that mod; only a run had not
materialized the file. The hint knew the provider but not the profile state.

`provider_hint` now reads the active profile's enabled ids: an enabled provider
is described as "already enabled in the profile, so run prepare-run to
materialize it", a disabled one keeps "enable it in the profile and run
prepare-run", and runtime-layer files still name `bootstrap-install <mod-id>`.
Verified on the real GTA V root: the ScriptHookV.dll warning now says it is
already enabled, while the dinput8 loader warning still names
`bootstrap-install scripthookv_1.0.3095.0`. A unit test covers enabled,
disabled and runtime providers.

Tests 670 unit + 68 smoke; clippy 0; gate 397.

### F195. The patch preview undercounted changes that repeat across sections

`profile-patches --preview` applied the profile's patches in memory and reported
added/removed lines with `lines_unique_to`, which dedupes identical text. On a
sectioned config the same key/value line in two sections therefore collapsed:
the real iCEnhancer High→Medium patch set is five `set-key` operations, but the
preview said "would add or change (3 line(s)) / would remove (4 line(s))"
because both `FilterQuality=2` lines and both old `FilterQuality=0` lines
counted once.

The preview now uses the same section-aware identity as the conflict diff for
config targets (`ini`/`cfg`/`conf`/`dat`/`ide`/`ipl`/`set`), and whole-line
identity elsewhere. Verified end to end on the real config: exporting the five
preset patches, importing them into a scratch profile and previewing now reports
5 adds / 5 removes; `prepare-run` changes exactly those five lines with all 281
CRLF endings intact, and `cleanup-run` restores the file byte-identically. A
smoke test patches the same key in two sections and asserts two changes each
way.

Tests 670 unit + 69 smoke; clippy 0; gate 397.

### F196. ENB shader parameters with spaces in their names were invisible

`parse_preset` rejected any key containing whitespace. ENB shader parameter
files spell real settings as `Bloom - Size=0.25`, `CC: Gamma=0.85` and
`MF mode=true`; the corpus has 7052 such lines across 175 config files. On the
real ethmods `enblighting.fx.ini` only 116 of 146 settings were visible (the
duplicate `Clouds - Coverage` at lines 14/52 absent), and a diff between the
ethmods and SA_DirectX bloom files showed nothing for the parameter block.

Keys may now contain spaces; the `=` split is the only requirement. Verified on
the real SA profile: `enblighting.fx.ini` lists 146 settings (was 116), and the
real ethmods vs SA_DirectX `enbbloom.fx.ini` diff reports 9 spaced-key
differences including `Bloom - Size 1.0 → 0.25`. A unit test mixes
`ENBBLOOM.FX/Bloom - Size` and asserts the other spaced parameters stay.
`configs` counts for these files rise accordingly.

Tests 671 unit + 69 smoke; clippy 0; gate 397.

### F197. Inline `;` and `#` annotations counted as setting changes

The comparable-value rule ignored only `//` comments (FusionFix). SA configs
commonly annotate values with `;` (SkyGfx, RagDoll, MixSets — 2606 such lines in
the corpus's `mixsets.ini` alone) or `#` (CLEO plugins such as
`Enhance ParticleTXD.ini`), so two files that differed only in an author's note
showed as changed settings and a mix could rewrite the note.

`comparable_setting_value` now ends the value at a comment marker that follows
whitespace: `//`, `;`, or `#` followed by a space; a bare `#` also counts. A
colour such as `Color = #FF00FF` is not a comment because no space follows the
hash. Verified on real files: stripping 30 `#` annotation tails from the
Atmosphere `Enhance ParticleTXD.ini` and 7 `;` tails from the real
`RagDoll_physics.ini` yields `preset diff` "no differences" for each pair. A
unit test covers both styles, the colour guard and a comment-only config pair.

Tests 672 unit + 69 smoke; clippy 0; gate 397.

### F198. Folder metadata was offered as a mixable config

`configs` filters by `.ini`/`.cfg`/`.conf` and a non-zero setting count, so the
eight `desktop.ini` files shipped inside SA packages (ModLoader folders,
weapons/myths packs, RoSA model folders) were listed as configs with one or two
"settings" — Windows shell metadata, not mod configuration.

`list_profile_configs` now skips system metadata names (desktop.ini,
thumbs.db, `.DS_Store`, `.gitkeep`, `.keep`). Verified on the real SA profile:
128 configs → 120, zero desktop.ini; IV and V lists unchanged. The workbench
smoke fixture now includes a desktop.ini and asserts it is not listed.

Tests 672 unit + 69 smoke; clippy 0; gate 397.

### F199. A repeated overlay key could flip a mix whose effective value matched

`parse_preset` returns every occurrence of a repeated key, but
`selected_mix_patches` iterated all of them and compared each against the
base's effective (last) value. The real ethmods `enblighting.fx.ini` repeats
`Clouds - Coverage` (0.0 at line 14, 0.4 at line 52): mixing that preset into a
base whose effective value is already 0.4 compared the shadowed 0.0 against the
base and emitted a patch setting every base occurrence to 0.0 — changing the
effective setting although both files agreed on 0.4. `diff_presets` already kept
the last occurrence; only the mixer did not.

The mixer now dedupes the overlay by section/key, keeping the last occurrence,
before comparing and emitting patches. Verified with the real files: the
ethmods overlay into a base at 0.4 applies 0 patches (was 1×0.0), while into
SA_DirectX's 0.35 it applies one patch with the effective 0.4. A unit test
covers identical effective settings, a repeated base, and a real change.

Tests 673 unit + 69 smoke; clippy 0; gate 397.

### F200. Tab-separated configs were invisible to the preset tools

`visualSettings.dat` (GTA IV) and `stream.ini` (GTA IV/SA) separate key and
value with a tab, not `=`: `heightReflect.width<TAB>100.00`,
`virtual<TAB>307200`. `parse_preset` only split on `=`, so `preset inspect` read
zero settings from the real IV `visualSettings.dat` and `preset diff` between two
real ENB copies said "no differences" while `conflicts --diff` showed 123 line
overrides on the same target.

`split_setting` now falls back to a tab separator when no `=` is present; the
key must be one token. Verified on the real files: each IV `visualSettings.dat`
lists 199 settings, the simple-ENB vs iCEnhancer copies diff 23 settings
(`car.brakelight.emissive.off 0.05 → 0.0`, …), and a full mix applies 23. The
profile `configs` inventory grows by the real tab-separated configs (IV
`pc/stream.ini`, SA `stream.ini`) but still excludes `.dat` game tables —
`object.dat` would otherwise list 994 rows as "settings". A unit test covers a
tab-separated diff and mix.

Tests 674 unit + 69 smoke; clippy 0; gate 397.

### F201. `10` and `10.00` counted as different settings

GTA IV `visualSettings.dat` providers spell the same tunable with different
precision: `cam.aimweapon.blur.damage.y` is `10` in one copy and `10.00` in
another, `blur.zoom.y` `0.1` vs `0.10`. The comparable value kept the spelling,
so `preset diff-profile` listed those as overrides (2 of its 4 differences on
the real profile) and a mix could rewrite a value that had not changed.

`comparable_setting_value` now canonicalises a plain decimal (one dot, digits
only): leading and trailing zeros are removed (`10.00` → `10`, `0.10` → `0.1`,
`.5` → `0.5`, `-0.0` → `0`); lists and other text keep their spelling. Verified
on the real files: the visualsettings diff-profile drops 4 → 2 differences (the
two genuinely different blur values remain), the simple-ENB vs iCEnhancer
`visualSettings.dat` preset diff drops 23 → 19 lines, and that target's
conflict overrides drop 123 → 121. A unit test covers the spellings, `-0.0`,
`.5`, a numeric list staying text, and a config pair differing only in precision.
Limitation: a decimal value is compared numerically, so `1.10` equals `1.1`
(appropriate for game tunables, conceivably a version string in another file).

Tests 675 unit + 69 smoke; clippy 0; gate 397.

### SA audit. SA Essentials refreshed; Atmosphere config destination answered

SA Essentials' fresh plan uses the same destinations as the stored plan with a
simpler shape: the whole `modloader` tree installs into
`modloader/100_sa_essentials_pack` (the stored split `.data` and `_ESSENTIALS`
roots land in the same place), and `CLEO` installs whole instead of into
`CLEO/cleo_plugins`. The mod was refreshed (review `auto`, profiles preserved,
dry run matches).

The Atmosphere Interface `.ini` question is answered by the package itself: the
script's strings read `cleo\Enhance ParticleTXD.ini`, so the config belongs in
`CLEO/` beside its script. F143 implements the rule; the mod was refreshed and
its stored roots now reproduce with the config inside the CLEO root.

The option-aware build moved SA Urbanize's selected settings root to a shape
that flattened `Urbanize.ini`: the stored root copied
`(settings)/2- Medium (default)/CLEO/Urbanize` into `CLEO/`, while the
script's strings read `CLEO\Urbanize\Urbanize.ini`. The selected option's
`CLEO` folder must therefore copy whole so the `Urbanize` folder survives; the
mod was refreshed with its settings selection and stored roots now reproduce
(F145).

### F202. Token-table column spacing counted as a line override

The conflict line differ compared a token row by its exact text after trimming,
so two copies of `handling.dat` that realign their columns reported every
re-spaced row as an override. On the real GTA IV profile the overrides that
were spacing only: `common/data/handling.dat` 392 → 384, and for the
re-indented XML `common/data/WeaponInfo.xml` 189 → 166 (attribute lines are
re-spaced, not changed). A section header written `[LIGHT1] // sirens` in one
copy and `[LIGHT1] ; note` in another also counted as changed.

A config line's identity (`setting_identity`) now collapses runs of whitespace
when it has no `=`/`:` separator, and a section header compares by its
bracketed name alone. A non-config text target keeps whole-line identity — with
whitespace collapsed, but no config comment or decimal semantics — so a Lua
`x = a // b` is not read as a setting with a `//` comment. Comment and decimal
handling (F177, F201) are unchanged in config files, and a changed field still
reports: `PEYOTE 1500.0 3.0 90` against `PEYOTE 1500.0 3.0 85`. Verified
before/after on the real IV profile: total override lines 3692 → 3647 with the
same 21 targets (`common/data/visualsettings.dat` 249 → 239 from its
comma-separated rows). Unit tests cover re-spaced rows (both comparisons), a
changed field, a header whose trailing prose differs, and script text whose
`//` must stay data.

Limitation: internal spacing is also ignored for a non-token prose line; that
only affects same-destination copies, where the words are the record.

Tests 677 unit + 69 smoke; clippy 0; gate 397.

### F203. Platform dependency ids were hardcoded in the generic evaluator

The project review (`sa mod manager.txt`, §5.4) recorded a concrete
abstraction leak: the declared-dependency evaluator hardcoded `minecraft`,
`forge`, `neoforge`, `fabricloader` and `java` as platform-supplied ids. That
made ecosystem facts generic, and it was wrong across ecosystems: a Forge
metadata document requiring `fabricloader` was reported as `platform`
(satisfied by nobody) instead of the real missing dependency it names.

The mapping now lives with the metadata formats the scanners produce:
`parsing::ecosystem_platform_dependencies(format)` returns the loader/runtime
ids each format's launcher supplies — Fabric: `minecraft`, `java`,
`fabricloader`; Forge: `minecraft`, `java`, `forge`; NeoForge: `minecraft`,
`java`, `neoforge`; Bethesda, resource packs and unknown formats: none. The
evaluator asks the requirement's own metadata document, so a status is scoped
to the ecosystem that declared it.

Real profiles declare no package metadata dependencies (`deps --declared` on
GTA V prints "no package-declared dependencies"), so no stored status moved.
Unit tests cover the table and a Forge document requiring `fabricloader`
(missing) alongside `forge`/`minecraft` (platform).

Tests 679 unit + 69 smoke; clippy 0; gate 397.

### F204. Version predicates were ignored when a provider was enabled

Review §5.4 names the version-aware dependency solver as its largest gap:
declared requirements already carried a `version`, but `evaluate_declared`
marked any enabled provider `satisfied`. A Fabric `depends {"fabric-api":
">=2.0"}` against a provider that declares `1.0.0` (or a Forge range
`[1.20,1.21)` against 1.19.4) was reported as satisfied.

`parsing::version_satisfies` now compares dotted numeric versions — `1.10` is
newer than `1.9`, and `1.2` equals `1.2.0` — and understands the predicate
shapes package metadata actually uses: comparison terms (`>=`, `<=`, `>`, `<`,
`=`), tilde and caret ranges, `1.2.x`/`*` wildcards, space-separated
conjunctions, `||` alternatives, and Maven ranges (`[1.20,1.21)`, open ends,
`[1.20]`). A shape it cannot read (a branch name, a pre-release suffix) returns
unknown, so the evaluator never claims a mismatch it cannot prove.

The provider's version comes from metadata of the same ecosystem (the declared
ecosystem id first, the library id as fallback); a comparable rejection becomes
the `version-mismatch` status with the provider's version on the row. Preflight
blocks a mandatory mismatch naming both versions, and the completion gate counts
it with missing/conflicting requirements. Non-comparable predicates keep the
previous status.

The declared-dependency preflight findings moved to
`workspace/declared_preflight.rs` so `preflight.rs` returns under its
1500-line cap (1508 → 1444), and the new status keeps the dispatch arms short.
Unit tests cover numeric ordering, conjunctions/alternatives, tilde/caret/
wildcards, Maven inclusivity at both ends, unknown shapes, the ecosystem-scoped
provider version, and the blocker text. Real profiles declare no package
dependencies (`deps --declared` on GTA V and SA prints none), so no stored
status changed.

Tests 686 unit + 69 smoke; clippy 0; gate 397.

### F205. A bootstrap install interrupted mid-copy left no record

Review priority #1 names partial-installation failure modes. A bootstrap
install (runtime proxies such as `d3d9.dll`) wrote its manifest only after every
file was copied: a crash mid-install left overwritten game files with backups on
disk and no manifest, so `bootstrap-uninstall`, doctor and the ownership check
could neither see nor restore the partial state. The in-process failure path
also ignored undo failures (`let _ = fs::copy`).

The manifest is now written **before** the first mutation (`in_progress: true`)
with every changed destination's expected hash and backup path, and rewritten
complete afterwards. `bootstrap-uninstall` on an in-progress manifest restores a
file that still holds the installed bytes, leaves a file the crash never reached
alone (it still equals its backup, or is absent when it would have been
created), and refuses anything else. Uninstall marks the record in progress
before its first restore too, so a crash or a changed-file refusal mid-uninstall
is finished by rerunning the same command: already-restored files are skipped
and the remainder is restored. A failed install whose in-process undo cannot
finish keeps the manifest and names `bootstrap-uninstall <id>` as the remedy;
doctor reports `bootstrap-install-incomplete` with the same remedy instead of
telling the user to reinstall over it.

Unit tests simulate a crash with one applied overwrite plus one unapplied new
file (recovered exactly), a tampered destination (refuses and keeps the
manifest), and a half-finished uninstall finished by a rerun. Real SA/IV/V
installs have no manager bootstrap installs yet — the owner-gated
`d3d9.dll`/`dinput8.dll` installs are pending — so no real state changed.

### F206. Doctor's summary ignored findings collected after the adapter report

Found while verifying F205: `collect_doctor_report` appends environment,
runtime-layer and bootstrap findings directly to `report.findings` so they can
avoid repeating the adapter's own findings, but never recomputed `summary`. The
real SA install printed `[warning] Runtime layer files are missing` under a
summary of `0 warning(s)`, so `doctor --strict` would also not fail on it.

The summary is recomputed after those collectors. Real SA now reports 1 warning
(the missing `d3d9.dll`); GTA V keeps its 2 adapter warnings. The runtime-layer
doctor test asserts the summary counts its finding.

Tests 689 unit + 69 smoke; clippy 0; gate 397.

### F207. Restoring a save or a backed-up original was not an atomic write

Auditing user-data writes after F205: `saves restore` copied snapshot files
over the live saves with `fs::copy` directly, so a crash or power loss mid-copy
could leave a truncated live save (snapshot verification and the pre-restore
safety snapshot made the situation recoverable, but the live file itself could
be damaged). The bootstrap backup, staged install and restore were the same:
a crash while writing a backup could leave a partial file that later recovery
matches to neither the original nor the installed bytes, and restoring an
original was non-atomic.

`reporting::atomic::copy_file_atomic` stages the copy into a sibling, fsyncs it,
then replaces atomically (Windows `MoveFileExW` with replace-existing and
write-through). `restore_save_snapshot`, bootstrap's backup, its staged install
and its backup restore all use it; the bootstrap-specific `.sa-tmp` helper is
gone. A failed copy leaves the destination untouched and no staging file.

Tests: the helper's failure/success contract, the existing save-restore tests
(which now exercise it), and the bootstrap suite. Renaming the staging counter
also removed a pre-existing abbreviation finding, so the gate's blocking count
falls 397 → 395 without new findings from this change.

Tests 690 unit + 69 smoke; clippy 0; gate 395.

### F208. A trash batch interrupted mid-move left no record; restore could not resume

`move_paths_to_trash` renamed paths into the batch and wrote its manifest last.
A crash mid-batch left the live paths gone with no manifest, so `trash list`
skipped the directory and `trash empty`/gc could delete the only copies.
Restore also could not resume a partial batch: it checked every destination
before looking at whether that entry was still in the trash, so already-restored
entries made it refuse with "already exists".

The manifest is now written `in_progress: true` before the first rename and
rebuilt complete after the last; `trash list`/JSON expose the flag, `trash
empty` and gc's prune skip in-progress batches, and doctor reports
`trash-batch-incomplete` naming `trash restore <batch>`. Restore only refuses a
genuine collision (destination exists *and* the entry is still in the trash), so
a rerun finishes the remaining entries; an entry the crash never moved is left
where it is. Copy batches (originals intact) stay complete-only.

Tests: an interrupted batch is listed, not emptied, and restores only the moved
entry; a completed batch is not marked in progress; doctor reports the finding.
Real SA trash listing is unchanged (all batches complete).

Tests 692 unit + 69 smoke; clippy 0; gate 395.

### F209. The completion gate credited another profile's deploy

`DeployEvent` records the profile for every prepare, but
`latest_deploy_evidence(history)` took the newest prepared event from *any*
profile, and the gate's "Profiles deploy and restore reliably" item used it
unfiltered; its "last run" also came from the game-wide doctor report. Running
`report gate <profile>` could therefore claim deploy/restore evidence produced
by a different profile, or show another profile's run outcome.

Evidence is now filtered by the gate's own profile, and the last-run result is
read from that evidence's journal outcome (`read_run_outcome_for_journal`)
instead of the game-wide doctor report — the gate no longer runs a full doctor
pass. Unit tests: a history with prepares for `a` and `b` and a rollback of `b`
gives `a` an un-rolled-back evidence and `b` a rolled-back one; the gate fixture
adds a second profile and asserts its deploy item stays `unknown` while the
first stays `ok`. Real SA/IV/V histories are all `stress-test`, so their gate
output is unchanged (SA still names `run-stress-test-…`, `last run: none
recorded`).

Limitation: the retained-journal count in the detail remains game-wide, and
doctor's own last-run finding is intentionally install-wide.

Tests 693 unit + 69 smoke; clippy 0; gate 395.

### F210. Deploy evidence was scoped to a profile but not to its revision

F209 tied the gate's deploy evidence to the profile; it still did not say
*which revision* of that profile was deployed. The journal records
`profile_manifest_hash=`, but prepared/restored journals are cleaned after a
successful restore, and the deploy history — the surviving record — kept no
hash. After editing a profile (order, enabled set, imported source tree) the
gate kept calling it validated by a deploy of an older revision.

Prepared deploy events now record `profile_manifest_hash` in
`deploy-history.jsonl`. The gate compares it with the current profile: equal →
`ok (current profile revision)`; different → `attention` naming both short
revisions and telling the user to re-run prepare-run; records from before
revision tracking stay `ok (profile revision not recorded)` so legacy evidence
is not falsely flagged. Real SA/IV/V history predates the field and remains ok.

Tests: evidence passes the recorded hash through; the gate fixture asserts a
revision-matched deploy is ok, a load-order edit turns it attention, and
another profile stays unknown. Tests 693 unit + 69 smoke; clippy 0; gate 395.

### F211. `deps --satisfy` could enable a provider whose version cannot satisfy

F204 checked version predicates only when the provider was already enabled. A
disabled provider with a failing version stayed `available`, so `deps
--satisfy` enabled it and the next preflight turned the profile from a warning
into a blocked run — a dead end only manual disabling could undo.

Version checks now apply to an imported provider whether it is enabled or not.
An enabled mismatch remains a blocker; a disabled one is a warning naming both
versions and saying enabling it would not help (no useless `deps --satisfy`
suggestion). `--satisfy` leaves such providers off and reports them in a new
`refused` list ("N version-mismatched"); the completion gate treats an idle
mismatch as attention (not blocked) while an enabled mismatch still blocks.

Tests: a disabled mismatched provider is `version-mismatch`, satisfy enables
nothing and lists it as refused, preflight warns without the useless remedy,
and the gate fixture (enabled dependent, imported `1.0.0` vs `>=2.0`) is
attention and names `helpermod`. Real profiles declare no package
dependencies, so nothing changed there.

Tests 695 unit + 69 smoke; clippy 0; gate 395.

### F212. Save-restore provenance was written but never shown

Restores append to `provenance/restores.jsonl`, but nothing read that file:
`saves history`, the Saves tab and `report state` showed only `saves.jsonl`.
A restore, and the pre-restore safety snapshot that makes an interrupted
restore recoverable, were therefore invisible — and the completion event was
the only record, so a crash between taking the safety snapshot and finishing
the copies left no entry naming it.

`restore_save_snapshot` now appends a `restore-started` event (snapshot,
profile, file count, safety snapshot id) before the first copy, then the
`restored` event with its count; legacy entries without a kind read as
`restored`. `restore_history` surfaces both, and `saves history` plus
`report state` list them alongside snapshots. The copies themselves already go
through the atomic copy helper (F207).

Tests: the SR3 restore fixture yields a started and a restored event sharing
the snapshot and naming the safety snapshot; a legacy kindless record gains
`restored`. Real SA has no restores log, so its history output is unchanged.

Tests 696 unit + 69 smoke; clippy 0; gate 395.

### F213. Which of two providers `deps --satisfy` enabled depended on directory order

`library_configs` read `state/mods` with `fs::read_dir` and kept filesystem
order; `match_mods` preserves that order, and `evaluate_declared` takes the
first enabled candidate, else `candidates.first()`. When two imported mods
declare the same dependency id (two builds of a library mod, say), which one
was named — and which one `deps --satisfy` enabled — could differ between runs
or machines. The review lists deterministic selection as a required property
of the eventual solver.

The library is now read in id order: the provider is the first enabled match in
id order, else the first imported match, and version lookup iterates the same
order. A unit test creates two disabled mods (`zeta`, then `alpha`) that declare
the same id; the report names `alpha` and `--satisfy` enables only `alpha`.
Real profiles declare no dependencies, so nothing changed there.

Tests 697 unit + 69 smoke; clippy 0; gate 395.

### F214. `explain --diff` had no cap for one target's evidence

`conflicts --diff --lines N` caps a target's text evidence (F175), but
`explain --diff` on the same large target printed everything. On the real GTA
IV profile `explain pc/data/timecyc.dat --diff` printed 1102 lines, because
repeated-key rows are intentionally never paired (F185), so most rows are
one-sided.

`--lines N` now caps each provider comparison in explain's text report with the
same "... N more difference(s); raise --lines or use --json" note; JSON stays
complete, and the flag without `--diff` or below 1 is a usage error, matching
`conflicts`. Real evidence: the timecyc explanation drops 1102 → 88 lines with 7
truncation notices at `--lines 5`. The smoke fixture asserts the complete and
capped output plus both refusals.

Tests 697 unit + 69 smoke; clippy 0; gate 395.

### F215. An asset credit line was recorded as a dependency requirement

The real Ferrari Enzo readme's line 5 is a credit: `Model from: Forza 4, Forza
Horizon 2, Need for Speed Rivals`. The requirement detector matches the word
`need`, so the game title "Need for Speed" made the line a `Requires`
instruction with an unknown target — visible in `mod info` and in the profile's
readme-constraint count for a package that is awaiting review.

`planning/readme_credit.rs` now recognises asset credit lines before the
requirement branch: a line led by `model(s)`, `texture(s)`, `sound(s)`, `audio`,
`music`, `asset(s)`, `mesh(es)` followed by `from`/`by` (optionally after
`is/are/was/were`), or prefixed by `converted from`/`ported from`/`originally
from`. Such a line is no longer an installation requirement; a genuine "You
need OpenIV to install these files" still is. The module is a newly declared
file because every analysis part is at the 1500-line cap.

Verified on the real package: a fresh analysis of the Enzo zip no longer lists
the dependency or any `unknown target`, and the live library mod was re-imported
from `E:/Mods/Gta 5/Cars/05c1cc-2002 Ferrari Enzo.zip` (`--profile
stress-test`); its stored analysis lost the false insight while review stayed
`needs-review` and profile membership was preserved.

Tests 699 unit + 69 smoke; clippy 0; gate 395.

### F216. Usage advice and support prose became dependency requirements

Fresh analyses of two real GTA V packages showed the requirement marker
turning prose into `Requires` with an unknown target: ExtendedCameraSettings
line 26 ("…you will need to press the key assigned to the ReloadSettings
option") and AddonSpawner line 42 ("settings_menu.ini should contain all info
you need."), and stored insights carried support prose ("If you need help …
message me"), soft "may need" advice and first-person author notes.

`planning/readme_prose.rs` (renamed from the credit-line module) also
recognises: soft `may`/`might need|require`, support phrasing (`need
help/assistance/support`), first-person `I need`/`we need`, `need to
<interaction verb>` (press, click, select, toggle, type, enter, assign, play,
edit, change, set, open, close — but not install/download), and a sentence
ending in a bare "you need."/"you'll need." None becomes a dependency; "You
need OpenIV to install these files" and "you need to have asi loader installed"
still do.

Verified by fresh `analyze` on the real packages: ExtendedCameraSettings and
AddonSpawner now produce zero unknown-target requirement insights while
ScriptHookV keeps its ASI Loader requirement. Both live mods were re-imported;
stored notes lost the false dependency, review stayed `auto`, and profile
membership was preserved.

Tests 701 unit + 69 smoke; clippy 0; gate 395.

### F217. A readme path naming only the game root resolved to nothing, and a prose overlay word won over the root

The real Pagani Huayra readme installs with two lines: `1:Copy update folder
to` / `X:\Grand Theft Auto V\`. Two gaps turned that into an unreadable
target. First, `absolute_path_target` treated a path that resolves to the game
root itself as unknown (empty relative path). Second, overlay-folder candidates
were considered purely by position, so the word `update` in "Copy update
folder" anchored the destination before the game-name alias did — the recorded
target was the prose `update folder to X:/Grand Theft Auto V/update`.

A game-name alias is now the anchor of an absolute path: any overlay word
before it belongs to the sentence ("the update folder") and is not a
destination segment. A path that names only the root resolves to `.`, and the
caller maps an empty relative path to `.` as well. The named-folder rule then
yields the correct `./update` for the Pagani instruction.

Verified on the real package: fresh analysis and the refreshed library mod both
read `[Add-On]/update -> ./update` instead of prose; review stayed
`needs-review`, profile membership was preserved, and the dry run still reports
"roots: match the stored config" (both variant folders remain unselected).
Adapter unit tests cover the root path, the prose mention (`None`), and the
overlay-word-before-alias case; the whole suite passes.

Tests 701 unit + 69 smoke; clippy 0; gate 395.

### F218. A requirement naming a file was reported as an unknown target

Fresh analyses of real packages showed requirement insights with no usable
target: CityLights ("you will need to either download a custom
`gameconfig.xml` file") reported `unknown target`, and Sparky's Traffic
Overhaul reported the dependency as `scripthook installed`.

Requirement target extraction now strips trailing state words (`installed`,
`present`, `enabled`, `available`) and falls back to a file token with a known
game/config extension (`xml`, `meta`, `ini`, `dat`, `ide`, `ipl`, `dll`, `asi`,
`rpf`, `img`, `cfg`, `txt`) when the marker clause names no tool. Tool scanning
stops at a dotted token so an extension is never lost to punctuation trimming.
The extraction moved from the analysis part (at the 1500-line cap) into
`planning/readme_prose.rs`.

Verified by fresh analysis: CityLights lines 24 and 46 now name
`gameconfig.xml`, Sparky names `scripthook` and `OpenIV`. Both live mods were
re-imported; stored insights show the targets, and review state was preserved
(CityLights `needs-review`, Sparky `auto`). Limitation: CityLights line 111
says "custom gameconfig file" without an extension and stays `unknown target`.

Tests 702 unit + 69 smoke; clippy 0; gate 395.

### F219. An external download instruction was read as an unclear package copy

The real Ford GT readme says `FIRST, use this mod and install it in gta5 /
mods / update / update.rpf / common / data`, with the download link on the next
line. The parser does not attach a plain next line (only one that follows a
connector), so the link was invisible: the line became a source-less copy and,
because it names `update.rpf`, the archive review warned that "this content"
would be placed inside the archive — even though the content is another mod
downloaded from the URL. Its gate manual-step count included that work.

A URL-only line now continues the instruction above it, and when an instruction
line names no package source but carries a download link (on the line or that
continuation), it becomes a `Requires` instruction whose target is the URL — a
dependency insight, never a copy or an archive step. Genuine package copies
with a resolved source are unaffected.

Real evidence: Ford GT line 9 now reads `requires … https://fr.gta5-mods.com/…
/gameconfig-for-patch-1-0-757-2-update-at-each-r-update`; the refreshed library
mod stores that dependency (review stayed `needs-review`) and its gate
manual-step count dropped 5 → 4 (the external link is no longer treated as
archive work). Unit and integration tests cover URL extraction, a bare-link
continuation, and the copy→requirement switch. A dry-run sweep of the other
eight URL-bearing GTA V mods found all roots matching their stored configs; the
INTER preset pack's "Get and install the RTGI Shader from
https://www.patreon.com/mcflypg" is now correctly a requirement.

Tests 705 unit + 69 smoke; clippy 0; gate 395.

### F220. "GTA 5" did not name the game root, and a folder dropped at the root was flattened

The real V Remastered readme says `Drag and drop "mods" folder inside your
GTA 5 directory`. The readme root vocabulary came only from the detected
display name ("Grand Theft Auto V"), so `GTA 5` matched nothing and the copy's
target stayed unknown (no root proposed). Treating the inferred root target
like an absolute one then showed the second half: the named folder was not kept
(dropping its contents straight into the root), which is wrong for "drop the
mods folder into GTA 5" (`<game>/mods`, not `<game>/update`).

Readme analysis now takes its root vocabulary from the adapter
(`GameAdapterId::root_aliases`, which gained `gta 5` and `gta 4`) plus the
detected display name, mapping the words to the right layer. A named folder
inferred to land at the root keeps its name (`mods -> ./mods`), while "copy the
contents of the folder X" still flattens (explicit contents wording).

Real evidence: V Remastered's instruction is now `V Remastered 2.0b/mods ->
./mods` (was unknown), and the live mod was refreshed with `--refresh-roots`:
its stored config gained `V Remastered 2.0b/mods -> mods`, the dry run now
matches, and review (`needs-review`) plus profile membership were preserved.
Its OpenIV dlclist step remains a manual step. Unit tests cover the `GTA 5
directory` root, the kept folder name, and the contents-of flattening.

Tests 706 unit + 69 smoke; clippy 0; gate 395.

### F221. A spaced dash in a readme path kept prose in the destination

The real Mercedes-Benz 300SL Add-on readme writes an OpenIV step as
`…\Grand Theft Auto V\update\update.rpf\common\data — and extract the
"dlclist.xml" …`. `trim_path_tail` knew prose connectors (" and ", " to ") but
not a spaced dash, so the resolved destination kept the dash and prose, and the
archive-step check could not name `update.rpf`: the step stayed an unexplained
unreviewable copy.

A spaced dash (` - `, ` – `, ` — `) now ends a readme path like other prose
connectors. Verified on the real package: the Add-on and Replace OpenIV lines
now resolve to named archive steps —
`update/update.rpf` and `update/x64/dlcpacks/mpluxe/dlc.rpf` — with the
"apply it with the game's archive tool" reason instead of an unknown copy. Unit
tests cover an en dash, an em dash and a trailing carriage return.

Tests 707 unit + 69 smoke; clippy 0; gate 395.

### F222. A review note said only "unknown source -> unknown target"

The dry-run insight and readme instruction hint for a non-auto instruction
carried no explanation, even though the instruction's confidence reasons held
one. The real Mercedes readme's archive lines read `needs review before use:
unknown source -> unknown target` with no clue why, and "And drop the files"
read the same way.

Both now append the most specific confidence reason: score reasons are pushed
from generic to explanatory, so the last one names the actual problem (a
single review reason is used as-is). Auto-proposed instructions stay concise.
The Mercedes notes now read `needs review before use: unknown source -> unknown
target (the readme places this content inside the archive `update/update.rpf`;
apply it with the game's archive tool, not as loose files)` and `warning only:
unknown source -> unknown target (target not found)`. The live mod was
re-analysed; review stayed `needs-review`. A unit test covers the selection
and the auto case.

Tests 708 unit + 69 smoke; clippy 0; gate 395.

### F223. "You need a CLEAN copy of GTA San Andreas" had no target

The real Enterable Hidden Interiors readme requires the user's own unmodified
game ("You need a CLEAN copy of GTA San Andreas for installation this mod"),
but target extraction had nothing to match and recorded a dependency with an
unknown target. Refreshed analyses of other games' stale notes showed the same
class where the requirement is the user's own install.

Requirement targets now recognise clean/original/vanilla/unmodified copy or
install wording and report `clean game install` — what is required, without
pretending the manager can provide it. Real evidence: the refreshed SA mod
stores `dependency requirement: clean game install`; review (`needs-review`)
and profile membership were preserved. A fresh analysis of the other stale
unknown-target cases (IV/Mobile Font/enbseries) showed the advice and soft
`may` wording are already filtered; Mobile Font's language note still yields a
`DOWNLOAD` target, recorded as a limitation.

Tests 709 unit + 69 smoke; clippy 0; gate 395.

### F224. A variant redirect and an "uninstall it" aside became instructions

Two false instructions remained in the real Mobile Font readme. "THIS VERSION
DOES NOT FIT LANGUAGES THAT NEED ?, DOWNLOAD THE OTHER ON MIXMODS" was a
redirect to another download yet produced a requirement whose target was the
verb `DOWNLOAD`. And "If you have outline_highpriority_text.cs installed, you
may want to uninstall it" produced a copy step — the advice filter was only
consulted in the requirement branch, and `uninstall` contains the install verb.

Redirect wording ("download/get/try/use the other") and soft "may/might want"
now count as advice, verbs after a requirement marker are skipped so the
object (not the verb) is the target, and the advice filter also gates copy
instructions. Real evidence: a fresh analysis of the package now has no
requirement and only the genuine extraction copy (`720p -> modloader`); the
refreshed mod keeps `review: auto` and profile membership.

Tests 709 unit + 69 smoke; clippy 0; gate 395.

### F225. Completion gates re-measured after the readme-triage cycle

`report gate stress-test` on all five installs after F215–F224:

- GTA SA: 65 enabled, 11 awaiting review, 46 manual steps, 1 protected
  conflict (`gta_sa.exe`), summaries 4 ok / 3 attention / 1 blocked.
- GTA IV / EFLC: 36 enabled, 21 awaiting review, 292 manual steps, 165 conflict
  targets, 4/3/1.
- GTA V: 33 enabled, 9 awaiting review, **184 manual steps (was 187)**, 1 config
  conflict plus 1 documentation-only target, 120 undecided external-tool
  targets, 3/4/1.
- Saints Row 2: 4 enabled, 6 manual steps, 3 conflicts, 6/2/0.
- Saints Row 3 (original): 2 enabled, 3 manual steps, 0 conflicts, 7/1/0.

The V manual-step drop follows the readme-triage refreshes (external downloads,
archive steps, root phrases and advice no longer become manual or copy
instructions); each refreshed mod kept its review state and profile membership.
The blocked entries remain review approvals, which the manager does not grant on
the owner's behalf.

### F226. A changelog was parsed as installation guidance

The real Saints Row 2 Gentlemen of the Row package ships a Changelog next to
its readme, and `is_readme_name` accepts changelogs, so descriptive lines
became instructions: "FIX: victims that needed saving…" produced a requirement
(`needed`), "All reference documentation … moved" produced a copy, and the
co-op notes ("your coop partner will look like he also installed this mod")
produced copy steps. The title line "… - Install Instructions" with the site
link even became an external-download requirement.

A changelog describes what changed, not how to install. `is_change_log_name`
excludes changelog/change-log/patch-notes/release-notes/version-history
documents from instruction parsing (they remain package files), the state word
`installed` is no longer an install verb, "install instructions"/"installation
guide" titles count as generic guidance, co-op/installed observations are
advice, and "need to know" reading advice is not a dependency.

Real evidence: fresh analysis of the package now yields two instructions — its
real `optional_mod_stuff/tools -> .` root and one installer-UI prose warning —
instead of a dozen. The live mod was refreshed: `review: approved` and profile
membership preserved, gate manual steps 44 unchanged. Limitation: the
interactive-installer prose (STEP 2) still appears as a target-not-found
warning.

Tests 711 unit + 69 smoke; clippy 0; gate 395.

### F227. Installer menus and desktop edits were parsed as package copies

Remaining real-package noise came from external-tool workflows: CityLights
("Select the CityLights OIV file > Open > Install", "Extract dlclist.xml to
your desktop", "File contains two main different install options", "Just
reverse manual install method") produced five source/target-less copy warnings,
and the SR2 Gentlemen interactive installer's "Select your mods … typing in the
number" line produced another.

Those wordings now count as generic installation guidance: OIV file pickers,
package installers, "extract to your desktop" game-file edits, install-option
descriptions, reversed uninstalls and interactive installer menus are not
copies of package content. Real evidence: fresh CityLights analysis has zero
copy instructions (was five) and the SR2 package keeps only its real
`optional_mod_stuff/tools -> .` root. Both live mods were refreshed — roots
still match their stored configs, CityLights `review: needs-review` and SR2
`review: approved` preserved.

Tests 712 unit + 69 smoke; clippy 0; gate 395.

### F228. An artifact named without an extension had no requirement target

CityLights' last unknown-target requirement says "download the updated custom
**gameconfig file** by it's respected author" — no extension, so the dotted
file fallback could not name it and the insight stayed `unknown target`.
Requirement targets now also take the noun before the word `file` (skipping
adjectives such as `custom`/`updated`/`the`): the stored insight reads
`dependency requirement: gameconfig file`.

While refreshing the affected mods, a merge-behavior detail surfaced: a mod
refreshed with a plain re-import keeps analysis notes recorded before the
`generated_notes` snapshot existed (the merge protects possible hand edits), so
the stale insights survived even though fresh analysis no longer produced
them. Re-importing with `--refresh-roots` adopts the fresh set outright when
the roots already match. Mobile Font, CityLights and the SR2 Gentlemen package
were cleaned this way; their reviews (`auto`, `needs-review`, `approved`) and
profile membership were preserved, and no roots changed.

Tests 712 unit + 69 smoke; clippy 0; gate 395.

### F229. Legacy analysis notes survived re-import; loader spellings had no target

Two follow-ups from the refresh pass. A mod imported before `generated_notes`
existed keeps the old union behavior, so analysis notes from an older parser
lingered after a plain re-import even though fresh analysis no longer produced
them (the merge could not tell them from hand edits). Analysis notes are
recognisable by their `readme …` report prefix: a legacy note with that prefix
is now dropped on re-import, while hand-written notes survive and the fresh
`generated_notes` snapshot is written for future merges.

Also, the real INTER camera preset's requirement "(you need to have Scripthook
and AsiLoader installed)" had no target because the check only knew `asi
loader` with a space. `asiloader` and `scripthook`/`script hook` are now named;
the stored insight reads `dependency requirement: ASI Loader`.

Real evidence: a plain re-import of RER 1.2 (legacy file, roots already
matching) replaced its stale `readme …` notes with the fresh set and wrote the
snapshot; the INTER preset refreshed to the named loader requirement with
`review: auto` preserved.

Tests 714 unit + 69 smoke; clippy 0; gate 395.

### F230. A profile sweep caught a flattening regression and a wrong loader root

A full `import --dry-run` sweep of the SA stress profile after the
readme-triage cycle found two stored plans differing (the other 50 verifiable
entries matched):

1. NextGen Weapon Sounds: "Copy everything from the folder `To GTA Root
   Folder` into your GTA San Andreas directory" was treated as "keep the named
   folder" by the root rule, proposing `<game>/To GTA Root Folder` and dropping
   the stored ModLoader sandbox route. The named-folder rule now also flattens
   `contents of`, `everything from` and `all files from`; the plan matches the
   stored config again.
2. Silent's ASI Loader: the package's `scripts/global.ini` was stored with
   target `.` (the game root), while fresh analysis targets `scripts`, which is
   where the loader reads its global settings. The corrected root was adopted
   with `--refresh-roots`; the bootstrap DLL roots are unchanged and review
   stayed `auto`.

Re-sweep: SA matches 50/50 verifiable plans (11 live folders, 4 missing
origins). The flattening wording has a regression test.

Tests 715 unit + 69 smoke; clippy 0; gate 395.

### F231. The GTA IV sweep caught three plan deviations

Extending the sweep to every profile found three GTA IV entries whose fresh
plans no longer matched their stored roots; all three were readme-parse
deviations, not stale plans:

- **Rivers of Blood** proposed copying `Rivers of blood v 4.3 HD.oiv` to the
  game root. Installer detection only looked at quoted names; unquoted `.oiv`
  tokens are now installer packages too, so the line is a review-only installer
  step and the stored manual payloads stand.
- **Trilogy HD Protagonists** proposed nesting the mod's `GTAIV` folder as
  `<game>/GTAIV` ("Drag & Drop the folders from mod's `GTAIV` folder, into your
  own game"). A source folder carrying the game's own name is dropped at the
  root as its contents, and "folders from" now flattens like "files from".
- **SupremacyArms** proposed roots for `Files/Models` and `Files/Sounds`, whose
  readme installs them into `weapons.img`/`details.img`/`resident.rpf`. A
  "drag & drop … into the archive" line following an "Open <archive> located
  in …" step is now archive review-only, and a "To fix it, install <other
  mod>" recommendation counts as advice rather than a copy.

Re-sweeps after the fixes: SA 50/50 verifiable, GTA IV 36/36, GTA V 33/33,
SR2 4/4, SR3 2/2. Regression tests cover the game-named folder, the unquoted
installer and the archive insertion.

Tests 717 unit + 69 smoke; clippy 0; gate 395.

### F232. The gate's pending-review list named ids without what approval would deploy

The inventory rung listed up to five `awaiting review: <id>` names and said
nothing about the package shape, what roots approval would enable, or how many
manual steps come with it — the information the owner needs before approving a
review blocker. The gate already reads every enabled config, so the evidence is
now `awaiting review: <id> (<shape>, <N> root(s), <M> step(s))` and, when more
than five are pending, a `… N more awaiting review` line.

Real GTA V evidence: the nine pending packages now read, for example,
`05c1cc-2002_ferrari_enzo (img-pack, 1 root(s), 0 step(s))`, `1c8bdc-… (img-pack,
0 root(s), 15 step(s))`, `844709-… (img-pack, 0 root(s), 9 step(s))`, followed by
`… 4 more awaiting review`.

Tests 717 unit + 69 smoke; clippy 0; gate 395.

### F233. User-facing text was double-encoded across the source

Auditing the real SA `mod info` output for HD CJ showed a layout note reading
`player.img â€” modloader/...`. The bytes were not a terminal artifact: the
source literal held the UTF-8 encoding of `â€”`, an em dash that had been
decoded as Windows-1252 and re-encoded as UTF-8. A repo-wide scan found 226
such sequences in 48 files: em dashes, ellipses, bullets, the middle-dot
separator and the UI's status glyphs (`→`, `▶`, `▼`, `▲`, `✓`, `✗`, `⚠`, `📝`,
`…`). They reached analysis notes, gate evidence, help text and the TUI, so
real output could read `blocker(s) â€” …` and status rows could read
`working: Xâ€¦`.

This is a generic text-integrity defect, not a per-mod rule: the repair
reverses the double encoding character by character (cp1252 bytes → UTF-8) and
leaves the one intentional mojibake example in `workspace/package_repair.rs`
alone. Stored notes written before the fix keep their old bytes until the
package is re-analysed; fresh analysis and new runs carry the corrected text.

Tests 717 unit + 69 smoke; clippy 0; gate 395.

### F234. Loose-placement games reported merged resources they cannot merge

The `conflicts` view on the real GTA IV profile marked
`common/data/vehicles.ide` as `[mergeable]`. The label came from San Andreas'
ModLoader std.data merger allowlist applied to every adapter. GTA IV copies
one winner per target, so its IDE, handling and data files are override-only;
calling a shared one "mergeable" overstates what the deployed game will do and
misdirects the conflict tools.

Merge semantics now live on the adapter
(`GameAdapterId::merges_game_resource_file`): only San Andreas merges, and only
inside its `modloader/<folder>/` sandbox; every loose-placement adapter reports
the target as an override. The ModLoader conflict view keeps the allowlist
directly, because that view is about ModLoader itself. Real IV `conflicts` now
has zero mergeable targets, and `explain common/data/vehicles.ide` reports
`mergeable=false`.

Tests 718 unit + 69 smoke; clippy 0; gate 395.

### F235. Gate evidence lists stopped at five without saying so

The real SA gate reported 13 preflight blockers but printed five bullets and
nothing else; the IV gate likewise printed five of 165 conflicting targets.
The rung's detail carried the count, but the list looked like the whole set, so
the hidden eight SA review blockers were invisible exactly where approval
decisions are made.

Every capped gate list now ends with `… N more …` and the command that shows
the rest (`preflight`, `deps`, `conflicts`, `bootstrap-plan`); one helper does
the truncation so no list can quietly stop short again. Real output now reads
`… 8 more blocker(s); run preflight for the full list` on SA and `… 160 more
conflicting target(s); run conflicts for the full list` on IV.

Tests 719 unit + 69 smoke; clippy 0; gate 395.

### F236. The deploy rung cited journals the garbage collector had pruned

The real SA and IV gates said `deploy and restore recorded for
run-stress-test-….journal` and printed that path as the evidence, but the file
was gone (SA: 9 retained journals, none the named one; IV: 0 retained). The
deploy history itself is durable and still proves the prepared/rolled-back
pair, so the evidence is valid; presenting a dead path as though the owner
could open it is not.

The deploy rung now checks the recorded journal and, when it is gone, says
`the recorded journal has since been pruned` in the detail and marks the
evidence path `(since pruned; the deploy history still records it)`. A
relative recorded path is resolved under the game root. Status is unchanged —
history still counts — and a test covers both the pruned and retained cases.

Tests 719 unit + 69 smoke; clippy 0; gate 395.

### F237. The gate counted undecided external-tool conflicts but did not name them

GTA V's conflict rung read `120 shared external-tool target(s), 120 undecided`
and pointed at `conflicts --diff`, which covers copied files and says nothing
about archive steps. The owner could not see which targets were undecided, who
could write them, which writer the load order favours, or how to record a
decision — the largest conflict class in that profile was a number.

The rung now runs the step-suggestion pass directly and lists the first five
undecided targets as `target (providers: …) — suggested: …`, then
`… N more … run step-suggest`; the detail names `step-choice` and
`step-suggest <profile> --apply`. Real V output:

- `update/update.rpf::common/data/ai/vehiclemodelsets.meta` (Sparky's Traffic
  Overhaul vs DriveV; suggested Sparky)
- `weaponanimations.meta` (RSE 5.3 vs Realistic Weapon Play; suggested RWP)
- `weapons.meta` (three providers; suggested Custom Muzzle Core Effects)
- `handling.meta`, `vehicles.meta`, then `… 115 more undecided …`

Tests 720 unit + 69 smoke; clippy 0; gate 395.

### F238. A package that installs nothing because another mod wins every file was only a win/loss row

GTA IV's `conflicts --by-mod` showed `cm3nxsvk_…: wins 0, loses 148` and
`gtaiv.eflc.fusionfix: wins 0, loses 117`, but nothing said those two packages
install nothing. A zero-win row alone cannot say it: `fusion_fix-234-…` also
wins 0 on shared targets yet owns unshared files, so it does contribute. The
verdict needs the whole content index, not the conflict list.

One content scan now produces a profile conflict report with both halves:
the shared conflicts and **shadowed mods** — enabled mods that provide at
least one copyable target and win none, with no undecided claim among them.
Protected runtime/save targets and documentation do not count. Preflight now
warns, for example:

`cm3nxsvk_gtaiv-eflc-fusionfix-512 currently installs no copyable file: all
148 of its target(s) are also provided by a higher-priority mod
(gtaiv.eflc.fusionfix-v5.1.2 wins 148). Enable only one or reorder them.`

The gate's conflict rung counts them (`2 package(s) install no copyable
file`) and names each (`… installs nothing: 148 target(s), … wins 148`);
`conflicts --by-mod` prints the same section and `--json` carries `shadowed`.
The detector leaves `fusion_fix-234-…` alone because it has unshared files,
and an undecided winner claim is left to the conflict report rather than
called shadowing.

Tests 722 unit + 69 smoke; clippy 0; gate 395.

### F239. The requirements rung stopped at five packages without saying so

The SA gate reported `46 manual step(s) carried by enabled packages` and
listed five carriers. Thirteen packages carry steps, so eight were invisible —
the same silent truncation F235 fixed for preflight, dependencies, conflicts
and runtime files. The requirements rung now uses the same cap helper: after
the top five it prints

`… 8 more package(s) with manual steps; mod info <id> shows each package's steps`

Tool lists were already deduplicated, so a package with twenty identical
`manual placement` steps still reads as one label.

Tests 722 unit + 69 smoke; clippy 0; gate 395.

### F240. Option-only packages could only be configured by re-importing

Four enabled SA packages install nothing because all their content is under
option folders (`enbseries_gtasa_v0430`, `loadscreens_4k_definitive`,
`mobile_font_fixed_pt-br`, `sa_mixsets_password_mixmods.com.br`). Import
records `available_options` but no roots for unselected options, so
`profile-root` had nothing to toggle and preflight could only recommend a
re-import with `--include`.

`option <mod-id> <option> on|off` now re-analyses the imported library source
with the updated include set, rebuilds the plan and writes the config through
the merge that preserves enabled, review, load order and hand notes. The
original archive is not required — only the library source — and the package
id and recorded package path stay the imported ones. Verified on the real
enbseries package: selecting `AsiVersion` records `AsiVersion -> .` with
`review auto` and the package still enabled; clearing it removes the root
again. A synthetic smoke fixture covers the same round trip. Options remain
package-level (shared by profiles); `profile-root` is still the per-profile
switch and `--include` still works at import.

Tests 722 unit + 70 smoke; clippy 0; gate 395.

### F241. An unselected option's folder masqueraded as deployable manual content

Selecting an option and clearing it again (F240) refreshed enbseries from the
library source. The fresh plan recorded the unselected `WrapperVersion` folder
as a manual-placement step, and preflight's "installs nothing" test only asked
whether *any* manual payload existed. The package still contributed no root,
but it stopped being called out as option-only. HD Ten Green Bottles had the
same shape: its only "content" was a step inside an unselected option.

A manual payload inside an option folder the package has not selected no
longer counts as deployable content — the step applies only if that option is
chosen. The no-content warning now fires for HD Ten Green Bottles, the
preflight fixture covers a step inside an unselected option, and the warning
names the new fix first: ``Select one with `option <mod-id> <option> on`
(choices: …)``, then the re-import alternative.

enbseries itself keeps a second step (`enbhelper`) that is not structurally
inside an option folder, so it is reported as needing manual steps rather than
as option-only; its option choice remains listed in `mod info`. Real SA now
measures 48 manual steps across 14 packages (was 46/13) and the capped
requirements list reads `… 9 more package(s)`.

Tests 722 unit + 70 smoke; clippy 0; gate 395.

### F242. `mod info` still described options as an import-time-only choice

`mod info` printed `option groups (include one with --include)` even after
`option on` made selection a post-import operation, and it did not say which
options were selected — the roots showed the effect, but the choice itself was
invisible.

The section now reads ``option groups (choose one with `option <id> <option>
on`, or `--include` at import)`` and ends with `selected: <options>` or
`selected: none`. Real mobile font: selecting `- 720p` shows
`selected: - 720p` and its modloader root; clearing returns `selected: none`.
The option smoke test asserts both states.

Tests 722 unit + 70 smoke; clippy 0; gate 395.

### F243. `compose --from` called an unprovided target "from" that mod

Composing the real IV profile by texture family with
`--from responsive_plus_gta_iv` listed targets that mod does not provide as
`update/pc/textures/coronas.wtd (from responsive_plus_gta_iv)`. The wording
read as though the mod were expected to carry them; those targets are simply
outside the named mod's content and the profile supplies them from another
provider.

The reason now reads `(not provided by <mod>)`, and a provider missing from
the index says so explicitly instead of `(from <provider>)`. The compose smoke
test picks a beta-only texture `--from alpha` and asserts the reason. The real
dry-run now reads
`pc/textures/fxprojtex.wtd (not provided by responsive_plus_gta_iv)`.

The same probe also exercised composition end to end on real IV data: six
texture files written under their targets, a provenance manifest, and a
README; the probe output was removed afterwards.

Tests 722 unit + 70 smoke; clippy 0; gate 395.

### F244. The gate hid copy/step collisions it already knew about

The V and IV `conflicts` commands list files a copy and an external-tool step
both claim (`enbseries.ini` copied by the ReShade presets, written by QUANTV;
`materialFx.dat` copied by Bullet Penetration, written by Rivers of Blood), but
the completion gate's conflict rung counted only copied-file conflicts,
undecided external targets and shadowed packages. The 3 V and 4 IV collisions
were invisible in the report the owner reads before a run.

The rung now calls the cross-kind collector, adds
`N copy/step collision(s) (the step overwrites the copy)` to the detail, and
lists each target with its copier and step writer (capped by the shared
`… N more` helper). A unit test covers the line format. Real V reads
`enbseries.ini (copied: inter_reshade_presets_pack_2023; step:
quantv_singleplayer_21-12-30)`, and IV names its four Riverside/Enb targets.

Tests 723 unit + 70 smoke; clippy 0; gate 395.

### F245. An option variant of a ModLoader tree landed at the game root

Selecting `EN` and `EN/(settings)/All disabled` for the real MixSets package
planned the settings `MixSets.ini` at the game root while `MixSets.asi` and
the base ini went to `modloader/100_<id>/`. The readme keeps the ini beside
the plugin, and the planner's own note said "Config file should stay beside
its matching ASI/plugin", but the root planner had no way to express it.

The plan now retargets a selected option variant onto the ModLoader tree it
variants: when an option source's non-documentation relative file names are a
strict subset of a larger ModLoader operation's file names, the option
operation takes that operation's target and kind and records
`overlay of …` in its notes. `order_overlay_operations` already makes the
smaller operation copy last, so the variant wins. Documentation files do not
count when comparing the sets.

Verified on the real package: both operations now print
`modloader/100_…`, the variant after the base tree; the config was restored to
no selection afterwards. Unit tests cover the subset, equal-size and
non-ModLoader cases.

Tests 724 unit + 70 smoke; clippy 0; gate 395.

### F246. The gate never asked whether a profile was safe to launch online

The manager refuses a managed launch for a profile *declared* single-player on
a game with online services and no verified offline switch, but a profile that
declares nothing was treated as allowed. The V stress profile (mods enabled,
BattlEye installed) and the IV/SR profiles all sat at `unspecified` with no
gate visibility at all — the safety rule existed but the report never
exercised it.

The gate now carries an **Online and single-player policy declared** rung:

- no online services (SA): ok;
- declared online: ok;
- single-player with a verified offline launch (V, `-scofflineonly`): ok;
- single-player without one (IV/EFLC, SR): attention, managed launches are
  refused;
- undeclared on an online-capable game: attention, with
  `profile-online <profile> single-player|online` as the remedy.

Real results: SA reads ok ("no online services"); IV and V read attention with
the declaration command. The rung never changes what a launch does: the refusal
still applies to declared single-player profiles without a verified offline
launch, and an undeclared policy is now surfaced instead of silently allowed.

Tests 725 unit + 70 smoke; clippy 0; gate 395.

### F247. Importing another manager's list applied it before you could inspect it

`load-order --import-list` wrote the profile order and activation markers
immediately; only the solver's own order had a preview. A round trip of the
real IV profile through MO2's format worked (36 mods, 0 unmatched, and
export → import → export was byte-identical), and the LOOT round trip was
empty-but-clean (0 rules, because the bundled ordering catalog is SA-scoped),
but adopting a foreign list was still a write-first operation.

`--import-list` now accepts `--dry-run`: it parses and matches the list,
reports `N listed mod(s) would apply, M name(s) unmatched (dry run; nothing
written)` plus the activation counts, and writes neither the profile nor its
separators. Verified on a real IV profile copy: the surrounding MO2 exports
were byte-identical before and after, and the copy was deleted afterwards. A
unit test covers matching, activation and ordering under a dry run.

Tests 726 unit + 70 smoke; clippy 0; gate 395.

### F248. The profile view hid the online policy the gate asks you to declare

With the gate now raising undeclared policies (F246), `profile-show` listed the
mods, variant, launcher and ignore/skip patterns — but not the online policy,
so the owner could not confirm the field the gate was talking about. It now
prints `online : unspecified|single-player|online` for every profile. Real IV
reads `online : unspecified`; a smoke test covers the unspecified → online
transition after `profile-online`.

Tests 726 unit + 71 smoke; clippy 0; gate 395.

### F249. A package that carried its payload inside another archive imported empty

`gta_iv_sprint_in_interiors` imported with `shape: wrapper-folder`, 84 files in
the library, and **no install roots** — preflight called it "enabled but has no
install roots or manual steps". The outer zip contains a nested
`Sprint In Interiors -by Scott1.zip`; extraction flattens it (the library
source held the real `pc/`, `TBoGT/pc` and `TLAD/pc` trees), but import planned
from the archive listing, where the payload was still an opaque `.zip`. The
carrier itself was recorded as a manual step.

Import now re-analyses the deployed library source when the original listing
contained a nested archive, keeps the imported package path and id, and
rebuilds the plan from that analysis. The real package re-imported with three
roots (`pc`, `TBoGT/pc`, `TLAD/pc`), review `auto` and profile membership
preserved; only the readme's standalone "FORGOT THIS ONE" interior IDE remains
a manual step. A synthetic nested-zip smoke test covers the cycle, and IV's
manual-step count moves 292 → 293.

Tests 726 unit + 72 smoke; clippy 0; gate 395.

### F250. The option-only warning showed three choices and no hint of the rest

A sweep of every profile's "installs nothing" warnings found only genuine
option choices left: 4 SA packages, IV's enbseries, 5 V car/config packages
(including the Add-on vs Replace branches) and one SR2 variant pack. Nothing
was rootless after F249. But CityLights alone has 14 option groups (Manual
install vs OIV installer, HPS vs LED lights, three LOD tiers), and preflight
listed the first three and stopped — the warning looked like the complete list
and hid the installer/manual branch after them.

The sample now ends with `… N more` when choices are omitted; the real
CityLights warning reads
`… "CityLights by VisualParadox/Manual install/HPS Lights/Medium LOD", …
11 more`. The preflight fixture carries four options and asserts the count.

Tests 726 unit + 72 smoke; clippy 0; gate 395.

### F251. Unselected option variants' manual steps were stored and counted

Five V car/config packages and SR2's Gentlemen of the Row are option-only, but
their configs carried the manual steps of every variant: Gentlemen stored 44
steps (most under an unselected `optional_mod_stuff` tree), Mercedes stored
both the Add-on and Replace branches' steps, and the V gate counted 184 manual
steps for work nobody had chosen. Selecting Replace still listed the Add-on's
`dlc.rpf` step.

The manual-step list is now filtered when written and when summarised: a step
inside an option folder the stored plan did not select is dropped (a step
covered by a selected option, or by a selected parent, stays). The writer and
the import summary share `final_manual_payloads`, so they cannot disagree.
Re-importing the option-only packages with no selection produced:

- Gentlemen of the Row: 44 → 2 steps (review `approved` preserved)
- GTA V profile: 184 → 106 manual steps
- GTA IV: 293 → 291
- SR2: 6 → 5
- SA: 48 → 53, because the fresh re-imports recorded non-option steps the old
  configs predated (HD Ten Green Bottles 2 → 8)

Known limitation: the plan's parent selection still includes nested variant
groups (F252 removes their manual steps; the plan itself is unchanged). MixSets
could not be re-imported (password-protected archive, no password supplied);
it stores no steps, so nothing is stale.

Tests 726 unit + 72 smoke; clippy 0; gate 395.

### F252. A parent option's steps included both nested alternatives

Selecting `Optional Add-Ons` on a NaturalVision-shaped package stored the
manual steps for both trash-density variants, although their folders are
alternatives under `12. Trash Modifier`. The plan's parent-selection rule still
includes nested groups — language containers need it to bring their payload
folders — so the correction lives in the manual-step filter: a step inside a
sibling choice group below the selected parent is dropped unless that group is
itself selected. Groups directly under the parent (a language's payload folder)
still come with it.

The smoke tests pin the whole picture: 2 base steps before any choice, 4 after
selecting `Optional Add-Ons` (Darker Nights only), and the language-selection
tests keep their payload folder while nested settings stay unchosen.

Tests 726 unit + 72 smoke; clippy 0; gate 395.

### F253. Steam workshop discovery looked in the wrong library

`steam workshop 271590 --install G:/SteamLibrary/.../Grand Theft Auto V`
reported `no readable workshop manifest ... at
F:/SteamLibrary\steamapps\workshop\appworkshop_271590.acf`. The manifest
exists — in `G:/SteamLibrary/steamapps/workshop/`, the install's own library.
The command used the first registered instance's library instead of deriving
it from the selected install (this machine has Steam libraries on F: and G:,
and GTA V and SR3 are not registered instances).

Workshop discovery now builds a candidate list — explicit `--library`, the
install's library derived from its `steamapps` ancestor, then registered
libraries — and uses the first candidate that actually holds the app's
manifest. Real GTA V now reads
`workshop app 271590: 0 item(s), 0 byte(s) in G:/SteamLibrary` (that manifest
is empty). A smoke fixture places a one-item ACF in a second library and
asserts the item id and size are read.

Tests 726 unit + 73 smoke; clippy 0; gate 395.

### F254. Steam libraries were invisible unless an install was already registered

`steam status` listed only registered instances, and discovery had never
registered GTA V or Saints Row: The Third: they live in `G:/SteamLibrary`, and
the default scan looks only at last-used and registered roots. It reported 4
installs while six supported games are installed across the machine's five
Steam libraries.

`steam libraries` now reads the Steam client's `libraryfolders.vdf` (from the
usual Program Files locations and registered installs' libraries), scans each
library's `steamapps/common`, and names every supported install as registered
or not. Real output: 5 libraries (C:, D:, E:, F:, G:) and 6 supported installs
(GTA IV, SA, SR2, SR3R on F:; GTA V and SR3 on G:).

A `games --roots G:/SteamLibrary/steamapps/common --register` pass added GTA V
and SR3 to the instance registry, so `steam status` now reports 6 installs with
app ids 271590 and 55230 and their correct libraries. Instance registration is
per-machine state, not a repo artifact; the read-only library inventory is the
general fix.

Tests 727 unit + 73 smoke; clippy 0; gate 395.

### F255. A PC quality choice was eight manual steps because its folder names did not share a family

HD Ten Green Bottles offers four payloads: Mobile HD/SD and PC HD/Low res.
Only the mobile pair was detected as options: `PC/HD Version` keyed as a
resolution family (leftover word "version") while
`PC/Low res version(For weak PC's)` keyed as a quality tier, so the two PC
alternatives were never siblings. All eight PC files became manual-placement
steps and the owner could not choose the PC build at all.

`variant_family_key` now treats a resolution spelling whose leftover words are
only generic (`version`, `res`, `quality`, `texture`, `pack`, `mode`) as the
same family as an explicit quality tier. The real package re-imported with
four options — Mobile HD/SD and PC HD/Low res — and **zero** manual steps; its
preflight now offers `option 1673904510_hd_ten_green_bottles <option> on` with
the four choices. SA manual steps fall 53 → 45 (eight are now choices, not
obligations).

Tests 728 unit + 73 smoke; clippy 0; gate 395.

### F256. Stored configs still carried the option steps the filters had dropped

The F251/F252 filters apply when a config is written, so packages imported
before them kept their old option-gated steps. A scan for manual payloads
inside an unselected option found 18 packages (SA graphics packs, IV ENB
packs, V QuantV/ReShade archives) with 201 stale steps.

Re-importing those 18 packages from their originals — review states, roots and
profile membership unchanged — cleaned the corpus:

- SA: 45 → **13** manual steps
- IV: 291 → **190**
- V: 106 → **33**
- SR2/SR3 unchanged (5/3)

A repeat scan reports zero stale option-gated steps. Spot checks confirm the
pending reviews survived (`proper_fixes` and `iCEnhancer` still
`needs-review`) and each package kept its roots.

Tests 728 unit + 73 smoke; clippy 0; gate 395.

### F257. Unique ENB engine files were manual steps instead of game-root copies

Simple ENB 1.2 is a flat ENB payload: `enbseries.ini`, `enbbloom.fx`,
`enbclouds.bmp`, … beside a `common`/`pc` tree. The planner routed the trees
and the `d3d9.dll` bootstrap, but filed every ENB engine file as manual
placement because no rule recognizes the engine's own file names — twelve
steps for an ordinary copy onto the game root.

Engine-named files (`enbseries.ini`, `enblocal.ini`, `enb*.fx/fxh/bmp/png/tga`,
`ReShade.ini`) that appear exactly once in a package are now roots targeting
`.` with the DirectManaged kind: the engine, not the game, owns that
convention, so every adapter follows it. Duplicated copies stay manual because
they are patch/variant sets whose choice belongs to the option system —
iCEnhancer and Excellent ENB keep their variant files manual.

Real Simple ENB re-imported with twelve file roots to `.` and zero manual
steps; IV manual steps fall 190 → 178. The V ReShade/QuantV packs were
re-imported too (QuantV 2 steps, preset pack 0).

Tests 729 unit + 74 smoke; clippy 0; gate 395.

### F258. A ReShade shader distribution was two manual folders

ReShade GI Beta ships root-level `Shaders/` and `Textures/` folders. ReShade
loads them under `reshade-shaders/`, but no rule recognized the distribution,
so both folders were manual-placement steps and selecting the mod would deploy
no shader at all.

The planner now emits operations for root-level `Shaders`/`Textures` folders
when the package contains shader files (`.fx`/`.fxh`): each targets
`reshade-shaders/<folder>` as DirectManaged content. This is ReShade's own
layout, so it applies to every game. Real ReShade GI re-imported with
`Shaders -> reshade-shaders/Shaders` and `Textures -> reshade-shaders/Textures`,
zero manual steps; V manual steps fall 33 → 31. The smoke test covers the
implicit-folder case (a zip without directory entries).

Tests 729 unit + 74 smoke; clippy 0; gate 395.

### F259. A conditional readme component was an obligation, not an option

ScriptHookV's readme says "if you need a trainer then copy NativeTrainer.asi
as well." The analysis recorded a conditional instruction, but the file was
stored as a manual-placement step: the owner was told to place it by hand and
`option` could not select it. Including the file explicitly did not produce an
operation either, because the conditional include named a file while the
candidate root was the enclosing `bin` folder.

Conditional sources that exist in the package are now registered as options
(the trainer appears in `available_options`), and option decomposition keeps
their children optional and separate from files with their own candidates:
`bin/dinput8.dll` stays a bootstrap root, `bin/ScriptHookV.dll` stays
direct-managed, and selecting `bin/NativeTrainer.asi` adds an ASI root at the
game root (clearing it removes it again).

Real ScriptHookV re-imported with `options: ["bin/NativeTrainer.asi"]`, the two
DLL roots and zero manual steps; V manual steps fall 31 → 30. A declared test
module covers the option registration and default-versus-selected plans.

Tests 730 unit + 75 smoke; clippy 0; gate 395.

### F260. Screenshots and debug symbols were manual install steps

HD CJ ships three `vlcsnap-*.png` screenshots, SA Essentials ships
`gta_sa.pdb`, and the manual-payload synthesis named all four as things to
place by hand. They are artifacts of the package, not game content: there is no
destination for a screenshot and a PDB is a debug symbol.

The documentation predicate now treats preview images (`png`, `jpg`, `jpeg`,
`gif`, `webp`) and `.pdb` as non-installable artifacts. Re-importing the two
packages removed those steps: HD CJ 6 → 3 (two saves plus its unmentioned
`text/american.gxt`), SA Essentials 3 → 2 (game executable and `bass.dll`), and
SA manual steps fall 13 → 9.

Known limitation: HD CJ's `text/american.gxt` stays manual because the readme
names only `models, anim, data`; readme refinement drops the coarse root that
would have carried `text/`, and the rescue path only handles runtime files. A
refinement that keeps unmentioned top-level game directories is proposed.

Tests 731 unit + 75 smoke; clippy 0; gate 395.

### F261. A readme folder root dropped files its specific roots did not cover

NextGen Weapon Sounds says "copy everything from the folder To GTA Root Folder
into your GTA San Andreas directory." The loader subtree inside that folder had
a more specific destination (`modloader/100_<id>`), so the sentence was skipped
as "package layout is more specific" — and the folder's loose `alsoft.ini`
became a manual step even though the readme says exactly where it goes.

When a folder-root instruction is skipped because specific roots cover part of
it, the planner now installs the remaining non-documentation files under that
folder at the sentence's target as per-file roots. Real NextGen re-imported
with `To GTA Root Folder/alsoft.ini -> .` beside its modloader root and zero
manual steps; SA manual steps fall 9 → 8. A smoke test covers the split.

Tests 731 unit + 76 smoke; clippy 0; gate 395.

### F262. A package's C++ helper sources were a manual install step

enbseries ships an `enbhelper/` folder of C++ sources, a Visual Studio project
and a `.def` exports file; the manual-payload synthesis named `enbhelper` as
something to place by hand. SA DirectX similarly ships a
`+ Fix Problems Win 10` folder of readme/batch/tool files.

Source, build-project and helper-script extensions (`c`, `cpp`, `h`, `sln`,
`vcxproj`, `def`, `bat`, `cmd`, `ps1`, `sh`, …) now count as package artifacts
alongside previews and `.pdb`. enbseries re-imported with zero manual steps; SA
manual steps fall 8 → 7. SA DirectX's tool folder still names `enb.exe` (an
executable is not an artifact), which stays honest.

Tests 731 unit + 76 smoke; clippy 0; gate 395.

### F263. A readme that named three folders left `text/` as a manual step

HD CJ's readme says "Drag and drop models, anim, data folders"; the package
also carries `text/american.gxt`. The readme refined the coarse package root
into the three named folders and dropped it, so `text/` was left out and its
`.gxt` became a manual step (the F260 limitation).

When a refined coarse root is a ModLoader sandbox, the planner now mirrors the
package's unmentioned top-level game directories (`data`, `models`, `text`,
`anim`, `audio`, `movies`, `scripts`, `txd`) under the same sandbox target —
`text -> modloader/100_…/text`. Loose-placement adapters are excluded because
their unmentioned trees may be archive content for an external tool; the
SupremacyArms navigation fixture keeps its model as a manual OpenIV step
instead.

HD CJ re-imported with four roots (models/data/anim/text) and only its two save
steps; SA manual steps fall 7 → 6. A smoke test covers the remainder rule.

Tests 731 unit + 77 smoke; clippy 0; gate 395.

### F264. A profile bundle dropped its separators

Exporting the real IV profile produced a 36-mod bundle, and importing it back
as a copy reproduced ids, order and activation exactly (36 configs kept, 0
duplicates). But separators live in their own per-profile file, and the bundle
neither exported nor restored them, so a moved profile lost its visual
load-order anchors.

Bundles now carry a `separators` array when the profile has any, and import
writes them to the imported profile name. The round-trip test writes a
separator, exports, deletes the source profile and imports as a new name,
asserting the separator survives.

Tests 731 unit + 77 smoke; clippy 0; gate 395.

### F265. Rescuing a readme folder root exposed a real OpenAL config conflict

F261's residual rescue made NextGen's `alsoft.ini` an install root. The content
index then showed `earShotMod` ships the same file, so the SA stress profile
gained its first functional conflict: `alsoft.ini -> nextgen_weapon_sounds…`
with earShot as the loser. The gate conflict rung moved SA from 5 ok / 3
attention to 4 ok / 4 attention; the protected `gta_sa.exe` overlap remains
counted apart.

No code change: this is the conflict analysis doing its job on a real overlap
that the previous plan hid by leaving the file manual.

### F266. The save rung called a profile protected without knowing where its saves are

SR3's `saves policy` prints `save root: (not found)`, yet the completion gate
reported `[ok] Save protection verified — save policy: snapshot, retention 10`.
Reading the policy is not verifying protection: with no resolved save folder,
the snapshot cannot be taken for that profile.

The rung now checks the adapter's resolved save root: backups off → attention;
supported game with no save root → attention
(`no save root resolved, so snapshots cannot be taken (set --save-root)`);
otherwise ok, with the save root and backup directory as evidence. Real gates:
SR3 becomes attention (no save root), while SA/IV/V/SR2 remain ok with their
resolved roots. The SR3 row is a genuine environment gap for the owner to set
or discover, not a manager defect.

Tests 732 unit + 77 smoke; clippy 0; gate 395.

### F267. The content index had no large-library regression

The corpus exercises 140 entries across five installs, but nothing pinned the
content index's behavior at scale. A 120-mod fixture with six unique targets
each plus one shared target (840 files) now asserts that every unique target is
indexed exactly once, the shared target lists all 120 providers, and the last
mod in load order is the winner. The test adds about a second to the suite.

Tests 733 unit + 77 smoke; clippy 0; gate 395.

### F268. Doctor went silent when the save folder was missing

The SR3 install has no resolvable save folder (F266 made the gate say so), but
`doctor` printed nothing about saves at all: `collect_save_findings` returned
silently when the adapter could not find the folder, so the support bundle
carried no clue that snapshots could not be taken.

Doctor now emits a warning (`saves.unresolved`) with the remedy (`save_root` /
`--save-root`) when a supported game has no resolved save folder. The gate and
doctor agree on the same gap; SA/IV/V/SR2 keep their existing save-folder info
lines. Real SR3 doctor reads:

`[warning] Save folder could not be found — … snapshots cannot be taken. Set
save_root or pass --save-root.`

Tests 733 unit + 77 smoke; clippy 0; gate 395.

### F269. Doctor did not name the other managed ModLoader profile

The real SA install runs the manager profile `stress-test`, but
`modloader/modloader.ini` activates `SAMM_save-july-2026` — a profile the
manager owns for a different setup. The doctor header printed both names, yet
no finding fired: the check only reported a mismatch when the manager's own
`[Profiles.SAMM_stress-test.Priority]` section already existed, and that
profile had never been materialized.

The condition now also fires when the active profile is any manager-owned
(`SAMM_*`) profile that differs from the manager's active one, whether or not
the intended section exists. The finding says which profile is active, which
one the manager expects, and — when the intended section is absent — that it
has not been materialized yet; the fix remains `-modprof SAMM_<profile>` or
`prepare-run --activate`. A unit test covers the absent-section case, and the
real SA doctor now reads:

[warning] Another managed ModLoader profile is active — modloader.ini activates
`SAMM_save-july-2026`, while the manager profile is `SAMM_stress-test`. The
managed profile has not been materialized yet.

Tests 734 unit + 77 smoke; clippy 0; gate 395.

### F270. "Extract files from folder X" kept the folder name and split ENB

ENB 0.430's `INSTALL.txt` reads "Extract files from folder WrapperVersion or
InjectorVersion to your game folder." The target resolver treated "folder
WrapperVersion" as a named folder to keep, so the plan installed the whole
`WrapperVersion` tree as `game root/WrapperVersion` — the ENB files land one
directory too deep and the engine never loads. The same sentence also produced
one extra DirectManaged root per `enb*.fx` file, all pointing at the game root,
duplicating content the folder operation already placed.

`target_with_named_folder` now treats "files from", "file from", "files in",
"files inside" and "files within" as flattening the named folder: the folder is
the container the sentence reads from, not part of the destination. A new
`plan_dedupe::collapse_covered_file_operations` drops a per-file operation when
a folder operation already places that file at the identical destination
(bootstrap operations are excluded because they never copy). ENB's real plan is
now the single root `WrapperVersion -> .`.

Selecting `WrapperVersion` on the real SA stress profile (review auto kept,
enabled kept) gives one install root and surfaces the ENB corpus the profile
was missing: four conflict targets against the ethmods preset (`enbseries.ini`,
`enblocal.ini`, `enbseries/enbhelper.dll` lose to ethmods under load order) with
section/key/line evidence, and a second provider of the protected `d3d9.dll`
runtime file. Both d3d9 providers are bootstrap-listed; which wrapper to install
is an owner decision.

Tests 737 unit + 78 smoke; clippy 0; gate 395.

### F271. A selected option still counted as "installs nothing", and two variants merged silently

Finishing the SA option corpus exposed two option-system defects.

First, `preflight` and `doctor` skipped every install root with `optional: true`
when counting deployable content, but a run materializes every enabled root
regardless. After selecting `1080p +` for Mobile Font Fixed, its three roots
existed and would deploy, yet preflight kept saying the mod "installs nothing".
The flag records that a root came from an option/language/settings folder, not
whether it is active; both diagnostics now count and check every enabled root.

Second, selecting two mutually exclusive variants whose trees write the same
relative file to the same destination (Loadscreens 2K/4K both ship
`models/txd/loadscs.txd`) produced two roots, and deploy order silently decided
the winner. `option <mod> <choice> on` now refuses that selection: the error
names both options, the shared file(s), and the destination, and tells the owner
to turn one off or re-import with `--all-options` if both are intentional.
Deliberate overlays are exempt — MixSets' settings ini over its payload ini
shares `MixSets.ini` by design and stays selectable. The plan also carries the
same collision as a warning for `dry-install`/`--include` previews.

With the remaining SA option-only packages resolved (Loadscreens 4K, MixSets
`EN` + `Fixes (DEFAULT)`, HD Ten Green Bottles `PC/HD Version`, Mobile Font
`1080p +`, and ENB `WrapperVersion` from F270), no enabled SA package installs
nothing and preflight drops from 21 to 17 warnings. Tests 741 unit + 79 smoke;
clippy 0; gate 395.

### F272. Semantic blockers did not say what to do

Both real profiles are ready to run except for owner review and two SA
compatibility rules, and those two blockers only stated the problem:
"Immersive Weapons requires RoSA's weapon.dat to be ignored" and "Storyline
Improvement and Proper Fixes both replace the mission script". Neither named
the mods involved or the command that clears it, so the owner had to reverse the
catalog to act.

Compatibility findings now carry every enabled id matched by the rule's `when`
and `target` tokens (e.g. `enabled: proper_fixes_for_rosa_evolved,
storyline_improvement-2952-v1-1766614258`), and preflight formats each blocker
with its remedy: `profile-ignore <profile> weapon.dat` (or `doctor --fix`) for a
declared file-ignore rule, and `profile-disable <profile> <id>` for a
conflict rule where the owner chooses a side. The finding also carries its rule
kind so the message is rendered from semantics rather than guessed from text.

Real SA `prepare-run stress-test` now reads:

storyline-proper-fixes: … (…; enabled: proper_fixes_for_rosa_evolved,
storyline_improvement-2952-v1-1766614258) — fix: disable one of them with
`profile-disable stress-test <id>`

Tests 742 unit + 79 smoke; clippy 0; gate 395.

### F273. `game` judged GTA IV by the SA checklist

Readying IV for real play surfaced a diagnostic lie: `game --game
<GTAIV root>` printed "Steam executable missing / Classic executable missing /
Mod Loader ASI missing / CLEO ASI missing / cleo runtime not installed" on a
healthy Complete Edition install. Those checks are the SA runtime's; the command
applied them to every adapter, so IV looked broken while its own `GTAIV.exe`,
`plugins/` ASI loader and FusionFix were present.

`game` now asks the detected adapter what its runtime is. SA keeps the exact
Mod Loader/CLEO checklist and executable-version probe. Another adapter prints
its launch executable (resolved by the adapter's variant rules), the entries
its bootstrap strategy names, and file counts for the content folders its adopt
strategy owns (`plugins/`, `scripts/` for IV; `mods/`, `scripts/`, `lml/`,
`plugins/` for V). Real IV now reads:

`Game executable  F:/…/GTAIV/GTAIV.exe` followed by `plugins/  3 file(s)` and
`scripts/  0 file(s)`.

Tests 742 unit + 80 smoke; clippy 0; gate 395.

### F274. A mod's replacement game executable looked like any other runtime file

Two SA packages ship a full `gta_sa.exe` (SA_DirectX's "+ Optimiser" copy and
RealVehiclesSounds' "to SA folder" copy). `bootstrap-plan` labelled both
"runtime-layer file (loads from the game root)" — the same wording as a proxy
DLL — even though applying one replaces the game binary. `bootstrap-install`
already refuses executables, but neither the plan nor the command said so, so
the most dangerous owner action in the profile was the least distinguished.

Runtime files that are game executables now carry their own reason ("game
executable — never installed automatically; applying it by hand replaces the
game binary") and the CLI marks the line `[not installed by bootstrap-install]`.
Proxy DLLs keep the runtime-layer wording. The bootstrap-plan test fixture now
includes an executable and asserts both the reason and `installable = false`.

Real SA output for both providers now reads:

`… gta_sa.exe [present, differs] <- … (+ Optimiser\gta_sa.exe) (game
executable — never installed automatically; applying it by hand replaces the
game binary) [not installed by bootstrap-install]`

Tests 742 unit + 80 smoke; clippy 0; gate 395.

### F275. The review workload had no single view

Both real profiles are ready to run except for owner review — 11 SA packages and
21 IV packages — but the owner had to hop between `preflight` (ids only),
`report gate` (id, shape, counts) and `mod info <id>` (roots) to decide each
one. For a first real deployment that is the difference between reviewing and
rubber-stamping.

`review-queue [profile] [--json]` lists every enabled package still in
`needs-review`, sorted by id, with the roots the approval would deploy
(source -> target, kind) and the exact `review <id> approved` command. Roots
that name a runtime-layer file are marked "a run never copies it", so approving
RealVehiclesSounds is not mistaken for installing its `gta_sa.exe`. Read-only:
the command never changes review state.

Real SA reports 11 packages (first: `1499718013_hd_cj`, img-pack, 4 roots under
`modloader/100_1499718013_hd_cj/`); real IV reports 21 (first:
`1464389030_simple_enb1.2by_danvsw`, 15 roots, its `d3d9.dll` marked
bootstrap/runtime). Tests 743 unit + 80 smoke; clippy 0; gate 395.

### F276. A folder root duplicated by its children, and plans that undercounted a folder

Reading the IV review queue as the owner would exposed two plan defects in
`console.clothing` (Console Clothing). The stored roots were `update`,
`update/common` and `update/pc`; the first already places every file the other
two place at the same destination, so the run was journaling each file three
times. A dry run of the same package also reported the root as "1 file,
314 KB" while the operation copies the whole `update` tree (10 files,
16.9 MB): the candidate was created for the mission script component and its
file count described only that component.

`collapse_covered_operations` now compares final placements, not just file
roots: if a strictly enclosing operation places every file a narrower one would
place at exactly the same destination, the narrower operation is dropped. A
readme that names both `update` and `update/common` now produces one root; ENB's
folder-plus-engine-files case still collapses to one operation. Placements are
built once from the package entries, so the check is not quadratic in file
counts.

Planned operations are now sized from the package entries for their source,
never from the candidate that spawned them. Real `console.clothing` now plans
`update -> update` with 10 files / 16.9 MB. Stored roots refresh on the next
re-import (`--refresh-roots`), so the review queue still shows the old
duplicate child roots until then.

Tests 743 unit + 80 smoke; clippy 0; gate 395.

**F277.** `review-queue` now names the winner when a package is fully
shadowed. The entry carries `shadowed_by`, taken from the profile conflict
report's shadowed list, and the header prints `[fully shadowed by <winner>:
approving installs nothing]`. Real IV/EFLC marks
`cm3nxsvk_gtaiv-eflc-fusionfix-512` and `gtaiv.eflc.fusionfix`, both losing
every copyable target to `gtaiv.eflc.fusionfix-v5.1.2`; the owner can then
decline or disable them instead of approving a no-op. Tests 744 unit + 80
smoke; clippy 0; gate 395.
