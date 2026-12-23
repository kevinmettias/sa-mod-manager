# GTA IV and EFLC PC save format

Research notes for the GTA IV / EFLC adapter package (plan M13). No code and
no save files are added here. Every fact carries its confidence and source;
anything not established is recorded as an open question instead of a guess.

Sources:

- **GTAMods Saves (GTA 4)** — <https://gtamods.com/wiki/Saves_(GTA_4)> (community
  format documentation).
- **Rockstar Support** — save migration note for the Rockstar Games Launcher:
  <https://support.rockstargames.com/articles/3r21cDjpOvhaZ8BYsn2w8r/end-of-support-for-automatic-save-migration-for-grand-theft-auto-iv-from>.
- **Microsoft Q&A / Steam community** — GFWL and Complete Edition path reports:
  <https://learn.microsoft.com/en-us/answers/questions/2444855/games-for-windows-live-how-to-back-up-gta-iv-saveg>
  and <https://steamcommunity.com/app/12210/discussions/0/662719183492062943>.

## Files, location and naming

- Save files are named `SGTA4XX`: `SGTA400` through `SGTA411` are the twelve
  slot saves, and `SGTA412`–`SGTA414` are the episode auto-saves for GTA IV,
  The Lost and Damned and The Ballad of Gay Tony. *Confidence: documented.*
  *Source: GTAMods Saves (GTA 4); Steam community thread.*
- GFWL-era saves live under
  `%LOCALAPPDATA%\Rockstar Games\GTA IV\savegames\user_XXXXXXXXXXXXXXXX\`
  (or a `Documents\Rockstar Games\GTA IV\savegames` folder from older
  installs). *Confidence: documented.* *Source: Microsoft Q&A; Rockstar
  Support.*
- Complete Edition / Rockstar Games Launcher saves live under
  `%USERPROFILE%\Documents\Rockstar Games\GTA IV\Profiles\<rgsc-id>\`.
  *Confidence: documented.* *Source: Rockstar Support.*
- Legacy saves can be moved manually into the Launcher profile folder; the
  automatic migration support ended in 2025. *Confidence: documented.*
  *Source: Rockstar Support.*

## Framing, layout and checksum

- Saves are little-endian and are typically just under 2 MB (the exact size
  varies with the script/global blocks). *Confidence: documented.* *Source:
  GTAMods Saves (GTA 4).*
- The file begins with fixed metadata: `0x00` dword savegame version (matching
  `common/data/version.txt` `[SAVEGAME_VERSION_NUMBER]`), `0x04` dword
  savegame size, `0x08` dword global variables size, `0x0C` char[4] `"SAVE"`,
  and `0x10` wchar_t[128] last mission name (`TLAD -` / `TBoGT -` prefixes on
  EFLC). *Confidence: documented.* *Source: GTAMods Saves (GTA 4).*
- The body is a sequence of data blocks introduced by `BLOCK` (5 bytes) and a
  dword block size, numbered 0–31 (for example block 0 SimpleVars, block 1
  PlayerInfo, block 3 Scripts, block 7 Pickups, block 20–30 pools/tags/etc.).
  *Confidence: documented.* *Source: GTAMods Saves (GTA 4).*
- The `BLOCK` size dword is the distance from the `BLOCK` marker to the next
  marker (so the payload length is the size minus 9), and the 32 blocks run
  consecutively through block 31 at the trailer. *Confidence: verified.*
  *Source: SGTA400–414 saves in the owner's profile, 2026-12-15.*
- The trailer after block 31 is `BLOCK`, size 9, then a little-endian u32
  checksum and `"END\0"`. The checksum is the 32-bit byte sum of the file
  from offset 0 up to the checksum field itself. *Confidence: verified on
  every SGTA4 save in the owner's profile.* *Source: checksum recomputation
  2026-12-15.*
- No encryption or compression is documented for GTA IV saves; profile
  binding is by the GFWL/RGSC account folder, not by file encryption.
  *Confidence: documented.* *Source: GTAMods Saves (GTA 4); Steam community
  thread.*

## Collectibles and progress state

- The block table includes Pickups (block 7, documented as 650 × 0x54),
  Tags (block 27), Shopping (block 28), GangWars (block 29), EntryExits
  (block 30) and 3dMarkers (block 31) as the likely homes of completion
  state. *Confidence: inferred.* *Source: GTAMods Saves (GTA 4).*
- Unique stunt jumps in block 15 are verified against real saves: at the
  block-size anchor + 0x04 is the enabled byte, + 0x05 the completed count,
  + 0x09 the jump total (50), + 0x0d the 64-slot capacity, and + 0x11 the
  64 × 0x64 records whose `completed` byte is at record + 0x58 and `found` at
  + 0x59. *Confidence: verified.* *Source: SGTA400–414 saves 2026-12-15.*
- Block 13 (Stats) uses a per-version stats header: old saves
  (`SGTA400`-`402`, payload length 0x1724) start the stat array at anchor
  + 0x54; newer saves (`SGTA403`/`412`/`414`, payload length 0x173C) start
  at anchor + 0x6C. A stat's byte offset is `base + stat_id * 4`.
  *Confidence: verified against GTAMods and the owner's saves.*
- Verified stat IDs: 253 missions passed, 269/270 stunt jumps
  found/completed, 281 bridges flown under, 356/357/358 activities with
  Brucie/Dwayne/Packie, 360 most wanted completed, 361 pigeons
  exterminated, and 494 last mission name. *Confidence: verified on
  SGTA400 (94 missions, 50 stunts, 30 most wanted, 200 pigeons) and
  SGTA403/414 (TBoGT: 26 missions, 3 stunts, 0 pigeons).*
- Pigeons and most wanted have aggregate counters only, not per-item
  flags; the package checklist derives their counts from stats 361 and
  360. Friend activities and other completion items remain open.
  *Confidence: verified for the counters; per-item state unknown.*
  *Source: GTAMods List of statistics (GTA4); owner saves 2026-12-15.*

## Save selection at startup and in-game recency

- GTA IV Complete Edition loads the save file with the newest modification
  time at startup, among the base-game SGTA4xx saves. *Confidence: community
  reports (Steam forums) and observed on the owner's profile 2026-12-18: a
  launcher cloud-save sync gave `SGTA404` and `SGTA412` the same modification
  time (`09:39:02`) and the game loaded the older manual `SGTA404` state.*
- Block 0 simple vars carry in-game date and play time relative to the block
  size field (`anchor`): month `anchor + 0x2c`, day `+0x30`, hour `+0x34`,
  minute `+0x38`, `day_of_week` `+0x3c`, `game_timer` `+0x44` (little-endian
  u32). Verified on the owner's SGTA400–414 saves: `SGTA412` 2026-12-18
  morning has month 1, day 8, 12:37, `game_timer` 15,330,281 against `SGTA404`
  month 1, day 8, 06:05, `game_timer` 14,549,870. *Confidence: verified.*
- The manager never uses these in-game fields across different playthroughs
  as a player-facing "newest save" rule; they break a tie between save files
  that already share the newest modification time, or order a legacy
  manifest that recorded none.

## Map image and world bounds (M24 research)

- **Archive and textures.** `pc/models/cdimages/radar.img` (Complete Edition:
  `update/pc/models/cdimages/radar.img`) is an IMG v3 archive holding 63
  `radarNN.wtd` HUD tiles and 63 `fradarNN.wtd` pause-map tiles; the four
  quarter-map `map.dds` images are in `pc/textures/frontend_360.wtd`; blips are
  in `pc/textures/blips.wtd`. The image is extracted at run time and never
  committed (OD3). *Confidence: documented from community tooling.* *Source:
  galaxygas/Eyefinder PR #13 (`gta4_radar_seams.rs`, SparkIV WTD decoder);
  GTAmodding/GTAIV-Issues-List #218.*
- **Texture formats.** WTD dictionaries are pgDictionary of grcTexturePC in
  RSC5 type 8, deflate-compressed, with DXT1/DXT3/DXT5/A8R8G8B8/L8 and mip
  chains; `frontend_360.wtd` quarters are 512x512 in vanilla and `fradarNN`
  tiles are reported as 512x512 by map mods (one mod claims 256x256 vanilla
  `radarNN` tiles). *Confidence: inferred -- sources disagree on vanilla tile
  size.* *Source: Eyefinder PR #13; GTAinside/Nexus map mod listings.*
- **Zoom/tile role.** Zooms 1-3 use the four `map.dds` quarters; zooms 4-5 use
  `fradarNN.wtd`; the in-game HUD uses `radarNN.wtd`. Pause-map seam offsets
  are about 2.5 px for `frontend_360` and 0.5 px for `fradar`/`radar`.
  *Confidence: documented.* *Source: GTAIV-Issues-List #218.*
- **World bounds and marker positions.** No cited world-to-image transform or
  per-category marker position source is established yet; these remain open
  research items and are not guessed in package data. *Confidence: unknown.*
  The map sources are [galaxygas/Eyefinder PR #13](https://github.com/galaxygas/Eyefinder/pull/13)
  and [GTAmodding/GTAIV-Issues-List #218](https://github.com/GTAmodding/GTAIV-Issues-List/issues/218);
  the save/stat tables are [GTAMods Saves (GTA 4)](https://gtamods.com/wiki/Saves_(GTA_4))
  and [GTAMods List of statistics (GTA4)](https://gtamods.com/wiki/List_of_statistics_(GTA4)).
