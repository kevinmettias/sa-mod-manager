//! Inspection and derived editing of GTA San Andreas save files.
//!
//! Format facts (file size 0x31800, `BLOCK`-framed payloads, block 0 header,
//! block 1 script fields, block 15 money, trailing additive checksum) follow the
//! GTAMods format description. The editor only ever writes a *derived* file:
//! opening a save proves the untouched document round-trips byte for byte, the
//! bounded field edits are validated, the checksum is recalculated, and the
//! output is independently re-read before it is reported. The original path is
//! never opened for writing.
include!("save_inspect_parts/part_01.rs");
include!("save_inspect_parts/part_02.rs");
