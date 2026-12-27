# Package modules

One crate per package that answers in code. Each compiles to the sandboxed
WebAssembly module its package ships, and names only its own game's operations,
codecs and doctor.

| Crate | Built into |
|---|---|
| `gta-sa` | `packages/gta-sa/codecs.wasm`, `packages/gta-sa/domain.wasm` |
| `gta-iv` | `packages/gta-iv/domain.wasm` |
| `gta-v` | `packages/gta-v/codecs.wasm` |
| `saints-row-2` | `packages/saints-row-2/codecs.wasm` |
| `saints-row-3` | `packages/saints-row-3/domain.wasm` |
| `saints-row-3-remastered` | `packages/saints-row-3-remastered/domain.wasm` |
| `saints-row-3-saves` | `packages/saints-row-3-saves/codecs.wasm` |
| `openiv-payloads` | `packages/openiv-payloads/assembly.wasm` |
| `runtime-loaders` | `packages/runtime-loaders/modloader-ini.wasm`, `packages/runtime-loaders/game-doctors.wasm` |

The files are those the package's `plugins.toml` and `codecs.toml` name.
`tests/shipped_modules.rs` asks their codecs through the plugin host, on made-up
game folders.

## Building

```sh
rustup target add wasm32-unknown-unknown
cargo run -p sa-mod-manager-module-builder
```

This builds and installs the modules whose source changed and records each in
`installed.toml`: the digest of its sources (its crate and every repository crate
that one uses) and of the module. `-- <package>` builds one, `-- --all` every one.
`every_package_module_is_built_from_its_source` in `tests/architecture.rs` fails
when a source changed and its module was not rebuilt.

## Adding a package

1. Create `crates/package-modules/<package>` with a `cdylib` crate named
   `sa-mod-manager-package-<package>` and add it to the workspace members.
2. Write `fn answer(request: &Value) -> Value`, one arm per operation the
   package's `plugins.toml` and `codecs.toml` declare, and
   `export_plugin!(answer);`.
3. Name the module file in those manifests, then build.

No other crate changes. What every module needs (the entry points, reading the
game folder, pictures, file identities, the `archive_format` protocol) is in
[`sa-mod-manager-wasm-codec-guest`](../sa-mod-manager-wasm-codec-guest/README.md).
A module may also be written without it, in any language that compiles to
WebAssembly.
