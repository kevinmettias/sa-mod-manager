# What every package module shares

The library the [package modules](../package-modules/README.md) are built on. It
names no game and answers nothing itself: a package's crate decides which
operations and codecs it has, and takes from here what is the same for all.

| Module | Holds |
|---|---|
| `lib.rs` | `export_plugin!`, which gives a module its entry points |
| `request.rs` | the fields of a request, and the refusal of an operation or codec the module lacks |
| `answers.rs` | pictures, positions and file identities as the host reads them |
| `host_files.rs` | the game folder, through the host's contained imports |
| `archive_format.rs` | the `archive_format` protocol, for a package that says how its archives are laid out |
| `rage.rs`, `volition.rs` | archive layouts that several packages of one engine share |
| `failure.rs` | how a refusal or a crash reaches the user |

How to build the modules and add one is in the
[package modules' README](../package-modules/README.md).

## Exports and answers

A module exports `memory`, `alloc`, `run` and `failure`, and reads only
contained files through the `host.read_file`, `host.file_size`,
`host.read_file_range`, `host.read_unpacked_range`, `host.read_deflate_range`, `host.read_lz4_range`, `host.read_survey`,
`host.list_directory`, `host.sha256_file` and `host.find_sha256_window` imports.

- **Failures.** An operation that cannot answer calls `failure::refuse` with a
  sentence for the user. It records the sentence and traps; the host then reads
  it through `failure`. A panic is recorded the same way, as a codec bug. When
  the module ran out of memory, the host says how much it asked for and how much
  the operation may use.
- **Pictures.** `map_image` leaves the RGBA pixels in the module's memory and
  answers with `rgba_ptr` and `rgba_len`. The host checks the range and copies
  it once. The older answer with the pixels as `rgba_hex` in the JSON is still
  accepted from other modules, but it holds a picture three times over: a
  2048 × 2048 map did not fit in 64 MB that way.
- **Limits** are in the host's `limits.rs`: 64 MB of memory for an operation, and
  384 MB for `map_image`, whose largest picture is 8192 × 8192.

- **Nothing found is a failure.** A codec that finds no positions, no item names
  or no picture refuses and says which file lacks them. The host refuses an empty
  position list from any module.

## Codecs

The `lib.rs` of a package's crate chooses the reader for a codec id. The readers
are in the format crates; this library gives them the contained host imports.

- The GTA SA radar-tiles codec joins the `radarNN.txd` tiles of
  `models/gta3.img` ([format](../../docs/formats/gta-sa-radar-map.md)). Its source
  identity hashes those tiles, not the whole archive. The `gta-sa.*-positions`
  codecs read the mission script and the level files
  ([format](../../docs/formats/gta-sa-progress.md#positions)). Both are in
  `sa-mod-manager-gta-sa-codec`.
- The GTA IV codecs stitch the pause map and read stunt jumps, pigeons and most
  wanted from the scripts
  ([format](../../docs/formats/gta-iv-save.md#map-image-world-bounds-and-marker-positions-m24)),
  in `sa-mod-manager-rage-codecs`.
- The GTA V map-tiles codec draws the radar tiles of `x64b.rpf`
  ([format](../../docs/formats/gta-v-save.md)), in `sa-mod-manager-gta-v-codec`.
- The GTA V save codec parses the executable's `.data` section, locates the
  32-byte runtime key through `host.find_sha256_window` and decrypts through the
  GTA V codec crate.
- The Saints Row 2 navpoint, position and PEG codecs read loose Mods files and `VPP_PC` v4
  archives and decode GEKV v10 textures
  ([format](../../docs/formats/saints-row-2-packfiles.md)).
- The Saints Row 3 VBM codec reads `VPP_PC` v6 interface archives, of the original
  game and of the Remastered, and decodes GEKV v13 textures
  ([format](../../docs/formats/saints-row-3-packfiles.md)).

Saints Row 2 effective-file resolution, the packfile indexes, the LZ4 blocks of
the Remastered, CTS navpoint parsing and GEKV/DXT decoding live in
`sa-mod-manager-volition-codecs`; `host_files.rs` supplies the `FileSource`
backed by the contained host imports.
