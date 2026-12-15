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
- Pigeons, friend activities, strangers/freaks, most-wanted and other
  completion items are not yet mapped; the pickups block alone does not
  present a simple per-pigeon status. *Confidence: unknown.* *Source: open
  research item.*

## Map image and world bounds

- The pause/radar map image is part of the game's own texture data and is not
  shipped or committed in this repository (OD3). The exact archive/texture
  name and extraction path are not yet measured. *Confidence: unknown.*
  *Source: not yet measured; open research item.*
- The world-to-image bounds/calibration for the pause map are not yet
  measured. *Confidence: unknown.* *Source: not yet measured; open research
  item.*
