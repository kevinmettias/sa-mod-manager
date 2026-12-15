# Saints Row: The Third (original PC) save format

Facts used by the `saints-row-3` package (`packages/saints-row-3/`) and its
layout. Observed facts were measured read-only on the owner's saves on
2026-12-15. No save files or game data are committed (OD3).

Sources:

- saintsrowmods forum thread "SR:TT save game schema" — community field-order
  notes for the `.sr3s_pc` format.
- Corrodias "SR3 Save Editor C" source archive — offsets used for money,
  activities, missions, homies and other sections.
- Owner saves `sr3save_00..02.sr3s_pc` (108,776 bytes each) in the Steam
  `978300` remote folder. *Observed.*

## Framing

- The file is exactly 108,776 bytes. The first `u32` is documented as a
  checksum, but its algorithm is not established; the community editor
  preserves it unchanged. The package exposes it as a field without checksum
  verification. *Confidence: observed / open question.*
- Offsets below are absolute from the start of the file. All integers are
  little-endian unless noted. *Observed.*

## Header

| Offset | Type | Meaning | Confidence |
|---|---|---|---|
| `0x00` | `u32` | checksum/hash (algorithm unknown) | documented |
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

## Open questions

1. The checksum algorithm at `0x00`.
2. World-map texture/archive path and world-to-map calibration.
3. Full field offsets for the remaining gameplay sections beyond the verified
   layout entries.
