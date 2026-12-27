//! Made-up games and plugins for the tests of this crate and of those above it.

use crate::prelude::*;

pub use sa_mod_manager_foundation::test_support::{
    FixtureValue, remove_at_exit, remove_fixture_tree, repository_root, test_fixture_root,
};

mod shipped_names;
mod stub_games;

pub use self::stub_games::{AddedPackages, StubGame, added_package_root, packages_with_added};

/// What the save rules of `spec` say about a file name, with its strategy
/// resolved the way every production caller resolves it.
pub fn recognised_save(
    spec: &SaveSpec,
    name: &str,
) -> Option<crate::SaveName>
{
    return crate::SaveMatcher::resolve(spec)
        .and_then(|matcher| return matcher.recognise(&repository_root(), name))
        .fixture("the save strategy answers");
}

pub const ADAPTER_SA: &str = "gta-sa";
pub const ADAPTER_IV: &str = "gta-iv";
pub const ADAPTER_V: &str = "gta-v";
pub const ADAPTER_ROW_2: &str = "saints-row-2";
pub const ADAPTER_ROW_3: &str = "saints-row-3";
pub const ADAPTER_ROW_3_REMASTERED: &str = "saints-row-3-remastered";

/// Build a tiny WebAssembly plugin module that always returns `response` for
/// its exported `run`, and wrap it in the manifest spec the host invokes. The
/// fixture exercises real sandbox execution without a compiler toolchain.
pub fn stub_plugin(
    root: &Path,
    plugin_id: &str,
    operations: &[&str],
    response: &str,
) -> crate::package_store::ExternalPluginSpec
{
    fs::create_dir_all(root).fixture("create plugin fixture root");
    let escaped = response.replace('\\', "\\\\").replace('"', "\\\"");
    let wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{escaped}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        response.len()
    );
    let module_path = root.join("plugin.wasm");
    fs::write(&module_path, wat::parse_str(&wat).expect("compile stub plugin"))
        .fixture("write stub plugin");
    return crate::package_store::ExternalPluginSpec {
        id: CodecId::parse(plugin_id).expect("valid stub plugin id"),
        module: "plugin.wasm".to_string(),
        contract: crate::package_store::MODULE_CONTRACT.to_string(),
        operations: operations.iter().map(|operation| operation.to_string()).collect(),
        module_path,
    };
}

