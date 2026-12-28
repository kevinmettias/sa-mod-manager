//! Tests for importing packages, one file per topic; the temporary test root they all build on lives here.

use super::*;
use crate::prelude::FixtureValue;

mod refusals;
mod manifest;
mod library_source;
mod language_options;
mod install_roots;
mod live_package;
mod mod_id;
mod outline;
mod preparation;
mod archive_packages;
mod mod_config;

fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_directory_if_exists(&root)
        .fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&root)
        .fixture("the test fixture is created before this assertion reads it");
    return root;
}

fn import_plugin_fixture(
    game_root: &Path,
    name: &str,
    response: &str,
) -> crate::capabilities::package_store::ExternalPluginSpec
{
    let plugins = game_root.join("plugins");
    fs::create_dir_all(&plugins).fixture("create plugin fixture folder");
    let module_path = plugins.join(format!("{name}.wasm"));
    let escaped = response
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile import plugin"))
        .fixture("write import plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.import").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::MODULE_CONTRACT.to_string(),
        operations: vec!["validate_import".to_string()],
        module_path,
    };
}

#[test]
fn an_import_plugin_can_accept_or_reject_an_import()
{
    let root = test_root("import_plugin");
    let package = root.join("probe.zip");
    fs::write(&package, b"package").fixture("write package fixture");
    let accept = import_plugin_fixture(&root, "accept", r#"{"accepted":true}"#);
    super::execution::validate_import_with_plugins(
        &[accept],
        &root,
        &package,
        None,
        false,
        false,
    )
    .fixture("accept import");
    let reject = import_plugin_fixture(
        &root,
        "reject",
        r#"{"accepted":false,"reason":"import policy violation"}"#,
    );
    let error = super::execution::validate_import_with_plugins(
        &[reject],
        &root,
        &package,
        Some("probe"),
        true,
        true,
    )
    .expect_err("a rejecting plugin refuses the import");
    let message = error.to_string();
    assert!(
        message.contains("seventh.import") && message.contains("import policy violation"),
        "{message}"
    );
    let invalid = import_plugin_fixture(&root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::execution::validate_import_with_plugins(
        &[invalid],
        &root,
        &package,
        None,
        false,
        false,
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.import") && message.contains("invalid import verdict"),
        "{message}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
