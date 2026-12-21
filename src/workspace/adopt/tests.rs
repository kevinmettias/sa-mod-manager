//! Adoption tests, grouped by the game or the adoption behavior each file exercises.

use super::*;

mod applied_run;
mod modloader_report;
mod profile_merge;
mod mod_matching;
mod identity_roots;
mod gta_iv;
mod saints_row;

/// Fixture values: the adopted profile under judgment is what these name.
const SAMPLE_TWO: usize = 2;
const SAMPLE_THREE: usize = 3;

fn adopt_plugin_fixture(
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile adopt plugin"))
        .fixture("write adopt plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.adopt").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_adopt".to_string()],
        module_path,
    };
}

#[test]
fn an_adopt_plugin_can_accept_or_reject_an_adopt()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-adopt-plugin-{}-{}",
        std::process::id(),
        unix_now()
    ));
    std::fs::create_dir_all(&root).fixture("create fixture");
    let report = AdoptReport {
        version: 1,
        game_root: root.display().to_string(),
        profile: "default".to_string(),
        candidates: Vec::new(),
        bootstrap: Vec::new(),
        root_asis: Vec::new(),
        cleo_files: 0,
        direct_changes: Vec::new(),
        warnings: Vec::new(),
    };
    let accept = adopt_plugin_fixture(&root, "accept", r#"{"accepted":true}"#);
    super::adopted_profile::validate_adopt_with_plugins(
        &[accept],
        &root,
        &report,
        "default",
        false,
        false,
    )
    .fixture("accept adopt");
    let reject = adopt_plugin_fixture(
        &root,
        "reject",
        r#"{"accepted":false,"reason":"adopt policy violation"}"#,
    );
    let error = super::adopted_profile::validate_adopt_with_plugins(
        &[reject],
        &root,
        &report,
        "default",
        false,
        true,
    )
    .expect_err("a rejecting plugin refuses the adopt");
    let message = error.to_string();
    assert!(
        message.contains("seventh.adopt") && message.contains("adopt policy violation"),
        "{message}"
    );
    let invalid = adopt_plugin_fixture(&root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::adopted_profile::validate_adopt_with_plugins(
        &[invalid],
        &root,
        &report,
        "default",
        false,
        false,
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.adopt") && message.contains("invalid adopt verdict"),
        "{message}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}
