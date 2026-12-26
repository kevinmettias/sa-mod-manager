# Official codec WASM guest

Rust implementations of official codecs compiled to sandboxed WebAssembly
modules. Generated modules are checked in at
`crates/sa-mod-manager-builtin-codecs/modules/gta-sa.positions.wasm`,
`crates/sa-mod-manager-builtin-codecs/modules/gta-sa.radar.wasm`,
`crates/sa-mod-manager-builtin-codecs/modules/gta-v.save.wasm`,
`crates/sa-mod-manager-builtin-codecs/modules/saints-row-2.cts.wasm`,
`crates/sa-mod-manager-builtin-codecs/modules/saints-row-2.peg.wasm` and
`crates/sa-mod-manager-builtin-codecs/modules/saints-row-3.vbm.wasm` and
loaded through `sa-mod-manager-builtin-codecs`.

Rebuild the checked-in modules when guest code changes. One release build is
the source of truth for both the embedded modules and every package copy; do
not build the package copies separately. The last command replaces every copy
there is; `official_codec_wasm_modules_share_one_build` in
`tests/architecture.rs` fails when one was missed:

```sh
rustup target add wasm32-unknown-unknown
HOME_FOLDER=$(cygpath -w "$HOME" 2>/dev/null || echo "$HOME")
RUSTFLAGS="--remap-path-prefix=$HOME_FOLDER=~" \
cargo build -p sa-mod-manager-wasm-codec-guest --target wasm32-unknown-unknown --release
WASM=target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm
find crates/sa-mod-manager-builtin-codecs/modules packages -name '*.wasm' -exec cp "$WASM" {} \;
```

Rust writes the paths of its sources into panic messages, and by default those
start with your home folder. The flag replaces it; `modules_name_no_home_folder` in
`tests/architecture.rs` fails when it was left out.

To add a module to a new package, copy the build there once under the name its
`codecs.toml` or `plugins.toml` declares. A package needs one copy: both files may
name the same module, as in `packages/gta-iv`.

## Exports and answers

The guest exports `memory`, `alloc`, `run` and `failure`, and reads only
contained files through the `host.read_file`, `host.file_size`,
`host.read_file_range`, `host.list_directory`, `host.sha256_file` and
`host.find_sha256_window` imports.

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

`pictures.rs` and `positions.rs` choose the reader for a codec id. The readers are
in the format crates; the guest gives them the contained host imports.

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
`sa-mod-manager-volition-codecs`; the guest supplies a `FileSource`
implementation backed by the contained host imports.
