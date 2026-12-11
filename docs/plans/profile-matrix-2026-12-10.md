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

## Saints Row 2

| Profile | Mods | Purpose |
|---|---|---|
| `juiced` | 1 | Prebuilt standard patch (`patch.vpp_pc`, `preload.tbl`, `preload_anim.tbl`) only. |
| `vanilla-fixes` | 2 | Prebuilt patch plus No-IntroFix. |
| `gotr` | 3 | Prebuilt patch, Gentlemen of the Row, No-IntroFix. |
| `fullmodpack` | 3 | Prebuilt patch, SaintsRow2-FullModPack, No-IntroFix. |
| `stress-fixture` | 4 | Existing all-imports profile, including the female standalone. |

Gentlemen of the Row and FullModPack both replace `patch.vpp_pc`,
`preload.tbl`, and `preload_anim.tbl`; they are separate profiles rather than
one combined profile. The female standalone is left in `stress-fixture` until
one of its 21 option combinations is selected.

All four new profiles are declared single-player.

## San Andreas

Existing ladder retained:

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
