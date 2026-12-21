# Official codec WASM guest

Rust implementations of official codecs compiled to sandboxed WebAssembly
modules. The generated module is checked in at
`crates/sa-mod-manager-builtin-codecs/modules/gta-sa.positions.wasm` and loaded
through `sa-mod-manager-builtin-codecs`.

Rebuild the checked-in module when guest code changes:

```sh
rustup target add wasm32-unknown-unknown
cargo build -p sa-mod-manager-wasm-codec-guest --target wasm32-unknown-unknown --release
cp target/wasm32-unknown-unknown/release/sa_mod_manager_wasm_codec_guest.wasm \
  crates/sa-mod-manager-builtin-codecs/modules/gta-sa.positions.wasm
```

The guest exports `memory`, `alloc` and `run` and reads only contained files
through the `host.read_file` import.
