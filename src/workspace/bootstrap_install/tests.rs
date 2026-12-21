//! Bootstrap install tests: the shared game-folder fixture, with the cases grouped by the behavior they exercise.

use super::*;
use crate::prelude::DryRun;
use crate::prelude::FixtureValue;
use crate::prelude::Path;
use crate::prelude::PathBuf;
use crate::prelude::fs;
use crate::prelude::state_directory;
use crate::prelude::unix_now;
use std::env;

mod round_trips;
mod read_only_files;
mod protected_files;
mod destination_conflicts;
mod uninstall_refusals;
mod interrupted_runs;
mod rollback;
mod status;

/// Fixture paths handed back by `fixture`.
struct BootstrapFixture
{
    root: PathBuf,
    source: PathBuf,
}

fn test_fixture(name: &str) -> BootstrapFixture
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-bootstrap-install-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(root.join("source")).fixture("create fixture");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
    let source = root.join("source");
    let state = state_directory(&root);
    fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
    fs::write(
        state.join("mods").join("m").join("mod.json"),
        format!(
            r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
            source.display().to_string().replace('\\', "\\\\")
        ),
    )
    .fixture("write fixture");
    return BootstrapFixture { root, source };
}

fn uninstall_plugin_fixture(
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile uninstall plugin"))
        .fixture("write uninstall plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.uninstall").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_bootstrap_uninstall".to_string()],
        module_path,
    };
}

#[test]
fn a_bootstrap_uninstall_plugin_can_accept_or_reject_an_uninstall()
{
    let fixture = test_fixture("uninstall_plugin");
    let manifest = super::manifest::BootstrapManifest {
        version: 1,
        mod_id: "m".to_string(),
        installed_unix: 1,
        in_progress: false,
        files: Vec::new(),
    };
    let accept = uninstall_plugin_fixture(&fixture.root, "accept", r#"{"accepted":true}"#);
    super::uninstall::validate_bootstrap_uninstall_with_plugins(
        &[accept],
        &fixture.root,
        &manifest,
    )
    .fixture("accept uninstall");
    let reject = uninstall_plugin_fixture(
        &fixture.root,
        "reject",
        r#"{"accepted":false,"reason":"uninstall policy violation"}"#,
    );
    let error = super::uninstall::validate_bootstrap_uninstall_with_plugins(
        &[reject],
        &fixture.root,
        &manifest,
    )
    .expect_err("a rejecting plugin refuses the uninstall");
    let message = error.to_string();
    assert!(
        message.contains("seventh.uninstall") && message.contains("uninstall policy violation"),
        "{message}"
    );
    let invalid = uninstall_plugin_fixture(&fixture.root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::uninstall::validate_bootstrap_uninstall_with_plugins(
        &[invalid],
        &fixture.root,
        &manifest,
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.uninstall")
            && message.contains("invalid bootstrap uninstall verdict"),
        "{message}"
    );
    fs::remove_dir_all(&fixture.root).fixture("remove fixture");
}

fn install_plugin_fixture(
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile install plugin"))
        .fixture("write install plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.install").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_bootstrap_install".to_string()],
        module_path,
    };
}

#[test]
fn a_bootstrap_install_plugin_can_accept_or_reject_an_install()
{
    let fixture = test_fixture("install_plugin");
    let accept = install_plugin_fixture(&fixture.root, "accept", r#"{"accepted":true}"#);
    super::install::validate_bootstrap_install_with_plugins(&[accept], &fixture.root, "m", &[])
        .fixture("accept install");
    let reject = install_plugin_fixture(
        &fixture.root,
        "reject",
        r#"{"accepted":false,"reason":"install policy violation"}"#,
    );
    let error = super::install::validate_bootstrap_install_with_plugins(
        &[reject],
        &fixture.root,
        "m",
        &[],
    )
    .expect_err("a rejecting plugin refuses the install");
    let message = error.to_string();
    assert!(
        message.contains("seventh.install") && message.contains("install policy violation"),
        "{message}"
    );
    let invalid = install_plugin_fixture(&fixture.root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::install::validate_bootstrap_install_with_plugins(
        &[invalid],
        &fixture.root,
        "m",
        &[],
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.install")
            && message.contains("invalid bootstrap install verdict"),
        "{message}"
    );
    fs::remove_dir_all(&fixture.root).fixture("remove fixture");
}
