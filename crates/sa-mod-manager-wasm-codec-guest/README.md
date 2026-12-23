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
not build the package copies separately:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p sa-mod-manager-wasm-codec-guest --target wasm32-unknown-unknown --release
WASM=target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm
for module in gta-sa.positions.wasm gta-sa.radar.wasm gta-v.save.wasm \
  saints-row-2.cts.wasm saints-row-2.peg.wasm saints-row-3.vbm.wasm
do
  cp "$WASM" "crates/sa-mod-manager-builtin-codecs/modules/$module"
done
for package in gta-sa gta-v saints-row-2 saints-row-3
do
  cp "$WASM" "packages/$package/codecs.wasm"
done
for module in gta-iv/domain.wasm gta-sa/domain.wasm \
  runtime-loaders/game-doctors.wasm runtime-loaders/modloader-ini.wasm
do
  cp "$WASM" "packages/$module"
done
```

The guest exports `memory`, `alloc` and `run` and reads only contained files
through the `host.read_file`, `host.file_size`, `host.read_file_range`,
`host.list_directory`, `host.sha256_file` and `host.find_sha256_window`
imports. The GTA SA radar-tiles codec hashes `models/gta3.img` through
`host.sha256_file` and decodes radar PNG/JPEG tiles from IMG sectors. The GTA V
save codec parses the executable's `.data` section, locates the 32-byte runtime
key through `host.find_sha256_window` and decrypts through the GTA V codec
crate. The CTS/CDS and Saints Row 2 PEG codecs read loose Mods files and
`VPP_PC` v4 archives and decode GEKV v10 DXT1 portraits; the Saints Row 3 VBM
codec reads VPP_PC v6 interface archives and decodes GEKV v13 DXT1 textures.
Saints Row 2 effective-file resolution, `VPP_PC` v4 index parsing, CTS
navpoint parsing, `VPP_PC` v6 index parsing for Saints Row 3 and GEKV/DXT1
texture decoding live in `sa-mod-manager-volition-codecs`; the guest supplies
a `FileSource` implementation backed by the contained host imports.
