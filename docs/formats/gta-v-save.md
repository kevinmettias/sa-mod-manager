# GTA V PC save format

Research notes for the GTA V adapter package (plan M13). No code, keys or
save files are added here. Every fact carries its confidence and source;
unverified details are recorded as open questions rather than guessed.

Sources:

- **Steam community — savegame folder**: save locations and file names
  reported by users:
  <https://steamcommunity.com/app/271590/discussions/0/611703709832294335>.
- **GTA V-Mods / community save listings**: observed `SGTA5xxxx` slot names
  and file sizes:
  <https://www.gta5-mods.com/> and
  <https://www.nexusmods.com/gta5/mods/1336>.

## Files, location and naming

- Legacy PC saves live under
  `Documents\Rockstar Games\GTA V\Profiles\<8-hex-ID>\`. *Confidence:
  documented.* *Source: Steam community savegame-folder thread.*
- Save files are named `SGTA50000`, `SGTA50001`, … `SGTA50015` (the highest
  observed slot is often reported as an auto-save), with a sibling
  `SGTA5xxxx.bak`. *Confidence: documented.* *Source: Steam community
  thread; community save listings.*
- The same profile folder also contains `cfg.dat`, `pc_settings.bin` and
  `cloudsavedata.dat`; `cfg.dat` and `pc_settings.bin` are profile settings,
  not the save itself. *Confidence: documented.* *Source: Steam community
  thread.*
- GTA V Enhanced (2025 PC release) stores saves under
  `Documents\Rockstar Games\GTAV Enhanced\Profiles\<ID>\`; some reports also
  show `%LOCALAPPDATA%\Rockstar Games\GTA V\Profiles\<ID>\`. Legacy saves are
  reported not to load directly in Enhanced without conversion. *Confidence:
  inferred.* *Source: Steam community thread and Russian community reports
  (otvet.mail.ru, forum.gamer.com.tw).*
- Observed pure-legacy slot sizes are roughly 532–569 KB, varying by slot
  and version. *Confidence: inferred.* *Source: community save listings.*

## Framing, checksum and encryption

- The save files are not plain text and are tied to the profile ID/account.
  *Confidence: documented.* *Source: Steam community thread.*
- The header magic, framing/block structure, checksum algorithm and covered
  range are not documented by the sources found for this research note.
  *Confidence: unknown.* *Source: no public specification located
  2026-12-14.*
- GTA V saves are understood to be encrypted/protected; per OD4 any key is
  derived at run time from the user's own game files and is never committed.
  The encryption scheme and key derivation remain unknown pending research.
  *Confidence: inferred.* *Source: OD4 in
  `docs/plans/save-progress-map.md`; Steam community reports.*

## Collectibles and progress state

- The save field locations for the 50 letter scraps, 50 spaceship parts, 50
  stunt jumps, 30 submarine parts, 50 under-the-bridge fly-unders, knife
  flights, murder mystery, hitch-hiker/lester/assassination/property and
  other completion items are not yet mapped from any cited public source.
  *Confidence: unknown.* *Source: open research item.*
- The game's own completion percentage field and the storage of missions and
  heists are likewise not yet documented here. *Confidence: unknown.*
  *Source: open research item.*

## Map image and world bounds

- The pause/radar map imagery is part of the game's own files and must be
  extracted at run time; no image is committed (OD3). The texture/archive
  names and extraction path are not yet measured. *Confidence: unknown.*
  *Source: not yet measured; open research item.*
- The pause-map world-to-image bounds or calibration pairs are not yet
  measured. *Confidence: unknown.* *Source: not yet measured; open research
  item.*
