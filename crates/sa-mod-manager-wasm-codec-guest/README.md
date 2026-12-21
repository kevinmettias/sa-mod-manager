# Official codec WASM guest

Rust implementations of official codecs compiled to sandboxed WebAssembly
modules. Generated modules are checked in at
`crates/sa-mod-manager-builtin-codecs/modules/gta-sa.positions.wasm` and
`crates/sa-mod-manager-builtin-codecs/modules/saints-row-2.cts.wasm` and loaded
through `sa-mod-manager-builtin-codecs`.

Rebuild the checked-in modules when guest code changes:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p sa-mod-manager-wasm-codec-guest --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm \
  crates/sa-mod-manager-builtin-codecs/modules/gta-sa.positions.wasm
cp target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm \
  crates/sa-mod-manager-builtin-codecs/modules/saints-row-2.cts.wasm
```

The guest exports `memory`, `alloc` and `run` and reads only contained files
through the `host.read_file`, `host.file_size`, `host.read_file_range` and
`host.list_directory` imports. The CTS/CDS codecs use the range-read and
directory-listing calls to read loose Mods files and `VPP_PC` v4 archives.
