# Saints Row: The Third (original PC) save format

Facts used by the `saints-row-3-saves` package (`packages/saints-row-3-saves/`)
and its layout. The original game and the Remastered both depend on it. Observed facts were measured read-only on the owner's saves on
2026-12-15. No save files or game data are committed (OD3).

Sources:

- saintsrowmods forum thread "SR:TT save game schema" — community field-order
  notes for the `.sr3s_pc` format.
- Corrodias "SR3 Save Editor C" source archive — offsets used for money,
  activities, missions, homies and other sections.
- Owner saves `sr3save_00..02.sr3s_pc` (108,776 bytes each) in the Steam
  `978300` remote folder. *Observed.*

## Framing

- The file is exactly 108,776 bytes (`0x1A8E8`). The leading `u32` is a
  reflected CRC-32 (polynomial `0xEDB88320`, init `0`, no final xor, stored
  little-endian) over bytes `0x04..0x1A8E8` followed by `0x118` zero bytes:
  the in-memory save buffer is `0x1AA00` bytes and the hash covers the whole
  buffer while the file write only emits `0x1A8E8` bytes. The load path does
  not appear to check this snapshot hash, but the package verifies and
  recomputes it for byte-identical output. *Confidence: verified on all three
  owner saves; disassembly evidence from the IdolRecomp save spec.*
- Offsets below are absolute from the start of the file. All integers are
  little-endian unless noted. *Observed.*

## Header

| Offset | Type | Meaning | Confidence |
|---|---|---|---|
| `0x00` | `u32` | reflected CRC-32 as above | verified |
| `0x04` | `u32` | version (`0`) | observed |
| `0x08` | `u32` | minor version (`101`) | observed |
| `0x0c` | `u32` | build version (`1`) | inferred |
| `0x10` | `u32` | unknown constant (`666`) | inferred |
| `0x14` | `char[65]` | level name (`sr3_city`, NUL-padded) | observed |
| `0x58` | `u64` | closest crib object handle | documented |
| `0x60` | UTF-16LE `char[9]` | save time, e.g. `17:00:59` | observed |
| `0x72` | UTF-16LE `char[9]` | save date, e.g. `07.10.26` (MM.DD.YY) | observed |
| `0x84` | `u32` | mission save description id (`127` in new-game slot, `23`/`38` in others) | inferred |
| `0x88` | `u32` | percent complete (`0`, `98`, `97` observed) | observed |
| `0x9c` | `f32` | elapsed seconds (float copy) | observed |
| `0xa0` | `u32` | elapsed seconds (integer copy) | observed |

The 200-entry saved-cheat checksum array follows the cheat count near `0xcc`;
the package does not claim its fields.

## Known sections

- `0x3f0` four `i32` counters: aerial stunts found, secret areas found, jumps
  found, collectibles count. In observed saves these were `(0,0,0,0)` for the
  new-game slot and `(12,0,7,80)` / `(11,0,6,80)` for the two progressed
  saves. *Observed.*
- `0x400`: `collectibles count` × 16-byte records: `u64` handle at `0x00`,
  `u32` collectible type at `0x08` (`0..3`, 20 of each in the complete set),
  four bytes padding. *Observed.*
- `11156` (`0x2b94`): `60` activity records × 12 bytes — `u32` name hash,
  `u32` completed, `u8` single-player completed, `u8` co-op completed, two
  filler bytes. *Source: Corrodias Sr3SaveFile constants; observed.*
- `11928`: activity discovery bitfield (8 bytes). *Source: Corrodias.*
- `12856`: 32 gang-operation discovery handles × 8 bytes. *Source: Corrodias.*
- `14320`: 128 mission records × 16 bytes — `u64` handle, `u64` status
  bitfield. *Source: Corrodias.*
- `17204`: 28 homie records × 8 bytes — `u32` name hash, `u32` status
  (`1` = gained in observed saves). `91796`: 16 DLC homie records of the same
  shape. *Source: Corrodias; observed.*
- `19056`: player money in cents (`2478549` = `$24,785.49` observed).
  *Source: Corrodias Sr3SaveFile `OFFSET_FOR_MONEY`; observed.*
- `0x900..0x2b54`: avatar appearance and customization blob (8788 bytes).
  *Source: Corrodias.*

## Checksum

- Algorithm: `crc = (crc >> 8) ^ T[(crc ^ byte) & 0xFF]` with the standard
  reflected CRC-32 table (`T[1] = 0x77073096`), initial value `0`, final
  result not complemented, stored little-endian at `0x000`.
- Covered bytes: `file[0x004:0x1A8E8]` followed by `0x118` zero bytes (the
  in-memory buffer is `0x1AA00` bytes; the last `0x118` are never written to
  disk). Hashing only `0x04..EOF` without the zero tail does not match.
- Verified on all three owner `sr3save_00..02.sr3s_pc` files. The console
  Apollo patch's `CRC32(0x04..EOF) XOR 0xFFFFFFFF` does not apply to PC
  saves. *Confidence: verified; source: IdolRecomp SR3 save-format spec
  `team-a/spec-save-format.md` §6.1.*

## World map

- The original SR3 packfiles live under `packfiles\pc\cache\*.vpp_pc` and use
  VPP_PC version **6** (magic `0x51890ACE`, version `6`):
  header fields from `0x154` are entry count, package size, index size
  (`count * 24`), names size, uncompressed data size and compressed data size
  (`0xFFFFFFFF` when the archive is stored uncompressed). The index starts at
  `0x800`; each 24-byte entry is `name_offset, 0, data_offset, size,
  compressed_size, 0`; names follow at the next 0x800 boundary and data at the
  next 0x800 boundary after names. *Confidence: observed on the Steam
  install; matches the community v6 extractor layout.*
- The pause-map texture is in `interface.vpp_pc` (uncompressed):
  `ui_map_world_city.cvbm_pc` (118 bytes, data offset `0x4bc6000`) and
  `ui_map_world_city.gvbm_pc` (2,097,152 bytes, data offset `0x4bc6800`).
  The header is `GEKV` version 13, header size `0x76`, data size
  `0x00200000` at `0x0c`, width `2048` at `0x20`, height `2048` at `0x22`,
  pixel format `400` (DXT1) at `0x24`, source name
  `ui_map_world_city.tga` at the tail. The data is DXT1 as in SR2.
  The `saints-row-3-saves.vbm-pc` codec decodes it to a 2048x2048 RGBA image.
  *Confidence: observed; verified by decoding the owner install.*
- The world-to-image transform is not yet located; the map is uncalibrated
  pending calibration pairs or decompiled engine code. *Confidence: unknown.*

## Open questions

1. World-to-map calibration transform.
2. Full field offsets for the remaining gameplay sections beyond the verified
   layout entries.
