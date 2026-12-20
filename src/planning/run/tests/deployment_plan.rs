//! Tests of package-declared executable plugins validating a proposed deployment plan.

use crate::capabilities::package_store::{EXTERNAL_PLUGIN_CONTRACT, ExternalPluginSpec};
use crate::prelude::FixtureValue;
use super::*;
use crate::prelude::*;

fn plan_plugin_fixture(game_root: &Path, name: &str, response: &str) -> ExternalPluginSpec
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile plan plugin"))
        .fixture("write plan plugin");
    return ExternalPluginSpec {
        id: CodecId::parse("seventh.plan").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_deployment_plan".to_string()],
        module_path,
    };
}

fn plan_fixture(name: &str) -> PathBuf
{
    let game_root = test_root(name);
    ensure_state(&game_root).fixture("create state");
    single_payload_mod(&game_root, &[("a.dff", b"a")]);
    return game_root;
}

#[test]
fn a_deployment_plan_plugin_can_accept_a_proposed_plan()
{
    let game_root = plan_fixture("deployment_plan_accept");
    let plugin = plan_plugin_fixture(&game_root, "accept", r#"{"accepted":true}"#);
    let result =
        super::super::deployment_plan::validate_deployment_plan_with_plugins(
            &[plugin],
            &game_root,
            "default",
            false,
        );
    assert!(result.is_ok(), "{result:?}");
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn a_deployment_plan_plugin_can_reject_a_proposed_plan()
{
    let game_root = plan_fixture("deployment_plan_reject");
    let plugin = plan_plugin_fixture(
        &game_root,
        "reject",
        r#"{"accepted":false,"reason":"plan policy violation"}"#,
    );
    let error =
        super::super::deployment_plan::validate_deployment_plan_with_plugins(
            &[plugin],
            &game_root,
            "default",
            false,
        )
        .expect_err("a rejecting plugin refuses the deployment plan");
    let message = error.to_string();
    assert!(
        message.contains("seventh.plan") && message.contains("plan policy violation"),
        "{message}"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}

#[test]
fn a_deployment_plan_plugin_returning_an_invalid_verdict_is_refused()
{
    let game_root = plan_fixture("deployment_plan_invalid");
    let plugin = plan_plugin_fixture(&game_root, "invalid", r#"{"accepted":"yes"}"#);
    let error =
        super::super::deployment_plan::validate_deployment_plan_with_plugins(
            &[plugin],
            &game_root,
            "default",
            false,
        )
        .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.plan")
            && message.contains("invalid deployment plan verdict"),
        "{message}"
    );
    remove_directory_if_exists(&game_root).fixture("remove fixture");
}
