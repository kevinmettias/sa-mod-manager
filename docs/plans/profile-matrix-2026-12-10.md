# Profile matrix (2026-12-10)

Profiles were built from the mods already imported from the owner's download
folders (`E:\Mods\GTA 4`, `E:\Mods\GTa Sa`, `E:\Mods\sr2`). San Andreas already
had its profile ladder; GTA IV and Saints Row 2 now have equivalents.

All new profiles are in `native` deployment mode so they deploy through the
existing manager run path. The three `stress-fixture`/`save-july-2026`
profiles remain in `environment` mode with verified isolated copies.

## GTA IV

Base fixes use FusionFix 5.1.2 (`gtaiv.eflc.fusionfix-v5.1.2`). The older
FusionFix 2.5.5 is used for the ENB and iCEnhancer ladders because the newer
release conflicts with iCEnhancer's graphics settings. Duplicate FusionFix
imports (`cm3nxsvk_...`, `gtaiv.eflc.fusionfix`,
`installation.through.fusion.overloader.part1`) stay out of the curated
profiles and remain available in `stress-fixture`.

| Profile | Mods | Purpose |
|---|---|---|
| `vanilla-fixes` | 4 | FusionFix 5.1.2, ZolikaPatch, NoCursorEscape, Extra Options. |
| `vanilla-feel` | 11 | Fixes plus LibertyTweaks, Responsive Plus, sprint interiors, realistic handling, bullet penetration, blood, improved animations. |
| `vanilla-plus` | 17 | Feel plus HD protagonists, high-resolution misc pack, radio restorer, map/radar, EFLC vehicle compatibility, Allagga. |
| `graphics-hd` | 16 | Fixes plus HD characters/textures, radio, map/radar, console HUD/loading/anims/clothing/peds/vegetation/fences, SupremacyArms. |
| `graphics-enb` | 7 | FusionFix 2.5.5, ZolikaPatch, Excellent ENB v5, HD characters/textures, radio, map/radar. |
| `graphics-icenhancer` | 7 | FusionFix 2.5.5, ZolikaPatch, iCEnhancer 3.0 Natural, HD characters/textures, radio, map/radar. |
| `graphics-dxvk` | 7 | FusionFix 5.1.2, ZolikaPatch, DXVK 2.3 Turbo, HD characters/textures, radio, map/radar. |
| `gameplay` | 15 | Fixes plus LibertyTweaks, Responsive Plus, sprint, handling, bullet penetration, blood, Rivers of Blood, animations, SupremacyArms, Allagga, map/radar. |
| `full` | 28 | Curated everything: fixes, gameplay, HD content, console visuals, radio, map/radar, DXVK. ENB presets and duplicate FusionFix providers are excluded. |
| `stress-fixture` | 36 | Existing all-imports profile, including duplicate FusionFix variants, ENB presets, and installer payloads. |

Manual OpenIV and manual-placement steps remain recorded per mod. Profiles
carry them, but a file-copy run cannot perform them.

The derived `steam-original-various-fixes` package was removed on 2026-12-10.
`steam-original` now uses the real Various Fixes v2.4 package
(`valentyn-l/GTAIV.EFLC.Various.Fixes`) with its own IV, TBoGT and TLaD roots,
alongside the real FusionFix and Console Visuals GitHub downloads. FusionFix and
Console Visuals now carry hosted page links; the Other mods with reliable
Nexus/GitHub identities have sources, and the rest keep local provenance rather
than a guessed URL.

A separate `extras` profile holds two newer Complete Edition mods that are
imported and controllable but deliberately **not** in `steam-original`:

- **Liberty Saga 1.1.1** (`moddb.com/mods/liberty-saga`) — combines GTA IV,
  The Lost and Damned and The Ballad of Gay Tony into one chronological
  campaign with GTA V-style switching between Niko, Johnny and Luis. It is a
  campaign/save manager, not a mission replay menu. Requires CE 1.2.0.59 and
  FusionFix 5.1.x.
- **IV Vault Menu 0.4.0 Beta** (Nexus 1806) — a ScriptHookDotNet trainer for CE
  1.2.0.59. The page lists player cheats, weapons, vehicle spawning, teleports,
  world controls and a free camera; it does **not** list mission starting.
  Requires ScriptHook with `aCompleteEditionHook.asi`, ScriptHookDotNet CE
  1.7.1.8+, NativeUI IV, .NET 4.8 and the VC++ x86 runtime, none of which the
  extras profile provides yet.

`plan-run extras` copies the `LibertySaga/` data folder, its two `plugins/`
ASI files and the `scripts/` tree under their real paths.

## Saints Row 2

The synthetic `SaintsRow2-FullModPack` repack was retired on 2026-12-10. Its
contents were split into the real upstream mods so each is visible and
controllable in the load order: Juiced Patch v9.3.2 (GitHub), DXVK 2.4
(GitHub), Gentlemen of the Row v1.9.2 (Nexus 43) and No-IntroFix (Nexus 30).
Juiced's patched `SR2_pc.exe` is carried by the Juiced Patch mod with its input
and output hashes recorded, because the game executable cannot come from a host
page.

| Profile | Mods | Purpose |
|---|---|---|
| `juiced` | 2 | Juiced Patch plus DXVK 2.4. |
| `vanilla-fixes` | 3 | Juiced plus DXVK plus No-IntroFix. |
| `gotr` | 2 | Gentlemen of the Row plus No-IntroFix; GOTR supplies the patch archives. |
| `full` | 4 | The original live set: Juiced, DXVK, GOTR, No-IntroFix, each separate. Environment built and verified; active profile. |
| `stress-fixture` | 5 | All real mods, including the female standalone. Its environment predates this split and must be rebuilt before launch. |

`gotr` and `full` differ only by Juiced and DXVK: `full` is the running setup,
`gotr` is the content mod by itself. There is no profile that references the
retired repack.

## San Andreas

Existing ladder retained, with real-archive swaps on 2026-12-10:

- Adopted live folders for Gravity Fix, Ladders, Real Traffic Fix, Throw Rotate
  Fix, Weapon Recoil Auto, Spread Fix, SkyGfx, Ped Run Fix, Prop Vehicles and
  Missing Lampposts were replaced by imports of their real archives. MixSets
  now uses the real archive package with the EN options enabled, and
  `local_rosa_project_evolved` in `stress-fixture` was replaced by the real
  `rosa_evolved_june` import.
- `EarShotMod`, `LivelyTrailers` and `VehDeform` remain adopted folders because
  their source archives are missing or password-protected; each still deploys
  from its manager library copy, and preflight names the missing original
  package.
- Nexus-linked mods (HD CJ 2483, Immersive Weapons 2888, NextGen Weapon Sounds
  2937, Storyline Improvement 2952, Mod Loader 2474, Remastered CJ 504884,
  Prop Vehicles 233008, Missing Lampposts 256142) now carry their Nexus page
  in `update_source`.

| Profile | Mods | Purpose |
|---|---|---|
| `vanilla-fixes` | 6 | Essentials, Open Limit Adjuster, Improved Streaming, Ped Run Fix, Missing Lampposts. |
| `vanilla-feel` | 12 | Adds MixSets, Real Traffic Fix, Throw Rotate, Gravity Fix, WeaponRecoil, SpreadFix. |
| `vanilla-plus` | 15 | Adds Prop Vehicles, Ladders. |
| `graphics-art` | 14 | Feel plus SkyGfx and water fix. |
| `graphics-hd` | 19 | Adds Real Skybox, Proper Vehicles Retex, Willowfield/Jefferson/Idlewood retextures, HD green bottles. |
| `graphics-overhaul` | 22 | Adds RoSA Evolved, HD CJ, RoSA fixes, Atmosphere Interface, 4K loadscreens, mobile font, Ethmods preset. |
| `save-july-2026` | 41 | Current live set: graphics overhaul plus gameplay, weapons, audio, myths, first-person, vehicles, trailers. |
| `stress-fixture` | 65 | Every imported San Andreas mod. |

## Using a profile

```
cd <game root>
sa-mod-manager profile-use <profile>
sa-mod-manager preflight <profile>      # blockers: none for the new profiles
sa-mod-manager environment mode <profile> environment
sa-mod-manager environment build <profile>
sa-mod-manager environment launch <profile>
```

Building an environment for every profile is expensive (the GTA IV and San
Andreas sets are 12-26 GB each). The profiles are ready for on-demand
isolation; the existing `stress-fixture`/`save-july-2026` environments remain
the verified snapshots.
