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

Rebuild the checked-in modules when guest code changes:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p sa-mod-manager-wasm-codec-guest --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm \
  crates/sa-mod-manager-builtin-codecs/modules/gta-sa.positions.wasm
cp target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm \
  crates/sa-mod-manager-builtin-codecs/modules/gta-sa.radar.wasm
cp target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm \
  crates/sa-mod-manager-builtin-codecs/modules/gta-v.save.wasm
cp target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm \
  crates/sa-mod-manager-builtin-codecs/modules/saints-row-2.cts.wasm
cp target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm \
  crates/sa-mod-manager-builtin-codecs/modules/saints-row-2.peg.wasm
cp target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm \
  crates/sa-mod-manager-builtin-codecs/modules/saints-row-3.vbm.wasm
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
