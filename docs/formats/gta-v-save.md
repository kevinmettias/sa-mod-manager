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
- **HTOS Rockstar save notes (DeepWiki)** — PSIN/CHKS/LRSC container and
  JOOAT checksum details:
  <https://deepwiki.com/hzhreal/HTOS/4.1-rockstar-games-(gta-v-rdr2)>.
- **SyDevTeam/gta5view** — open-source GTA V save viewer/editor:
  <https://github.com/SyDevTeam/gta5view>.
- **quatr3ll/gtav-recomp-save-converter** — PSIN decrypt/re-encrypt and
  checksum repair implementation:
  <https://github.com/quatr3ll/gtav-recomp-save-converter>.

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

- Every observed save (legacy and Enhanced) starts with 0x108 plaintext
  bytes: a big-endian u32 `0x00000001` at 0x00, a 256-byte UTF-16LE title at
  0x04 (for example `Autosave) Franklin and Lamar (1.6%) - 03/12/26
  23:37:34`), and a big-endian u32 title checksum at 0x104. The title carries
  the completion percentage in parentheses. *Confidence: verified.*
  *Source: owner's legacy and Enhanced SGTA5 saves, 2026-12-15.*
- From 0x108 to the end of the file the save is AES-256-ECB encrypted (the
  body length is a multiple of 16). Decrypting with the PC save key yields a
  plaintext starting with `PSIN`; block-level `CHKS` records and a
  byte-incrementing checksum cover integrity. *Confidence: verified by
  decrypting an owner save read-only; algorithm cross-checked against
  community tooling.* *Source: HTOS Rockstar save crypto notes; local
  verification 2026-12-15.*
- The plaintext body is a sequence of length-prefixed chunks: `PSIN` (body
  and block pointer table), `PMAP`, `PSCH`, optional `PSIG`, then a 20-byte
  `CHKS`. The `CHKS` hash is JOOAT over the bytes up to and including the
  `CHKS` header with its length and hash fields zeroed; the PC `PSIN` uses
  8-byte pointers (`PMAP` entry table, 4-byte hash/pointer/size fields), and
  the decrypted body is padded to a 16-byte boundary. *Confidence: documented
  from an open-source PC/PS4 save converter; not yet verified field-by-field
  on the owner's saves.* *Source: quatr3ll/gtav-recomp-save-converter
  `core/pso.js`.*
- The 32-byte PC save key is embedded in the `.data` section of the user's
  own `GTA5.exe` / `GTA5_Enhanced.exe`; per OD4 no key bytes are committed
  here. The `gta-v.save` codec locates it at run time by matching a SHA-256
  fingerprint of the key while scanning that section, verifies the title
  checksum (JOOAT over the byte-swapped version word and title, big-endian
  u32 at `0x104`), and decrypts the body to `PSIN`. *Confidence: verified
  by decrypting both legacy and Enhanced real saves read-only.* *Source:
  OD4 in `docs/plans/save-progress-map.md`; HTOS crypto notes; local
  verification 2026-12-15.*

## Collectibles and progress state

- The plaintext title's parenthesized percentage (`1.6%`, `20.5%` in observed
  saves) is the completion value exposed by the package's progress data.
  *Confidence: verified.* *Source: owner's legacy and Enhanced saves.*
- The save field locations for the 50 letter scraps, 50 spaceship parts, 50
  stunt jumps, 30 submarine parts, 50 under-the-bridge fly-unders, knife
  flights, murder mystery, hitch-hiker/lester/assassination/property and
  other completion items are not yet mapped from any cited public source.
  *Confidence: unknown.* *Source: open research item; the next places to
  inspect are `gta5view`'s PSIN block parsing and the `gtav-recomp-save-converter`
  block/checksum code listed above.*

## Map image and world bounds (M24 research)

- **Map texture archives (Legacy).** The pause/radar map tiles are
  `minimap_0_0.ytd`, `minimap_0_1.ytd`, `minimap_1_0.ytd`, `minimap_1_1.ytd`,
  `minimap_2_0.ytd`, `minimap_2_1.ytd`; sea layers are `minimap_sea_0_0.ytd`
  through `minimap_sea_2_1.ytd`; the zoomed-out layer is `minimap_lod.ytd` /
  `minimap_lod_128.ytd`; `minimap.ymt` carries quadrant/offset metadata and
  `mapzoomdata.meta` the five radar zoom levels. The road/geometry layer is
  `minimap_(row)_(col).ydd`. Imagery is extracted at run time and never
  committed (OD3). *Confidence: documented from community map-tile tooling.*
  *Source: appshalamov/gta-map-assets; fivemad Map Tile Builder docs; FiveM
  minimap technical references.*
- **World layout.** Community tools describe a 2x3 grid of square tiles at
  4500 world units per tile, with the map origin at the top-left of tile 0_0
  at approximately X = -4140, Y = 8400 (X to 4860, Y down to -5100).
  *Confidence: inferred -- community tool convention, not yet verified against
  the owner's install.* *Source: appshalamov/gta-map-assets; extra-map-tiles
  offset convention.*
- **Texture sizes.** Reports conflict: one tooling source says vanilla
  `minimap` tiles are 512 px and `minimap_sea` tiles 1024 px; other community
  guides claim a 6144x9216 composite (3072x3072 per tile) in DXT5/BC3. The
  actual size and format must be measured from the owner's install before
  package data records it. *Confidence: inferred / conflicting.*
- **Marker positions and save body state.** Per-category marker positions from
  game data files remain an open research item. The decoded save body's
  per-item completion fields (letter scraps, spaceship parts, stunt jumps,
  submarine parts, bridges, knife flights, murder mystery, hitch-hiker/Lester/
  assassination/property items, etc.) remain unmapped from any cited source;
  only the plaintext title percentage is currently used by `progress.toml`.
  *Confidence: unknown.*
