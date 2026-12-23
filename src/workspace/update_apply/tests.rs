use super::*;

mod fixtures;
mod plan_building;
mod item_outcomes;
mod batch_lifecycle;
mod rollback_interruption;
mod rollback_restore;
mod environment_redeploy;

use self::fixtures::{SAMPLE_DOWNLOAD_SIZE, SAMPLE_ITEM_COUNT, UpdateFixture, fixture, PendingUpdateCase, two_mods_with_pending_updates};

fn update_apply_plugin_fixture(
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile update apply plugin"))
        .fixture("write update apply plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.update-apply").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_update_apply".to_string()],
        module_path,
    };
}

#[test]
fn an_update_apply_plugin_can_accept_or_reject_an_update_batch()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-update-apply-plugin-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let plan = super::plan_record::UpdatePlan {
        version: 1,
        plan_id: "plan-1".to_string(),
        created_unix: 1,
        profile: "default".to_string(),
        items: Vec::new(),
        skipped: Vec::new(),
        notes: Vec::new(),
    };
    let archives = BTreeMap::new();
    let accept = update_apply_plugin_fixture(&root, "accept", r#"{"accepted":true}"#);
    super::batch_execution::validate_update_apply_with_plugins(
        &[accept],
        &root,
        &plan,
        false,
        &archives,
    )
    .fixture("accept update apply");
    let reject = update_apply_plugin_fixture(
        &root,
        "reject",
        r#"{"accepted":false,"reason":"update policy violation"}"#,
    );
    let error = super::batch_execution::validate_update_apply_with_plugins(
        &[reject],
        &root,
        &plan,
        true,
        &archives,
    )
    .expect_err("a rejecting plugin refuses the update apply");
    let message = error.to_string();
    assert!(
        message.contains("seventh.update-apply") && message.contains("update policy violation"),
        "{message}"
    );
    let invalid = update_apply_plugin_fixture(&root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::batch_execution::validate_update_apply_with_plugins(
        &[invalid],
        &root,
        &plan,
        false,
        &archives,
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.update-apply")
            && message.contains("invalid update apply verdict"),
        "{message}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

fn update_rollback_plugin_fixture(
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile update rollback plugin"))
        .fixture("write update rollback plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.update-rollback").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_update_rollback".to_string()],
        module_path,
    };
}

#[test]
fn an_update_rollback_plugin_can_accept_or_reject_a_rollback()
{
    let root = std::env::temp_dir().join(format!(
        "sa-mod-manager-update-rollback-plugin-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let mods = vec!["m".to_string()];
    let accept = update_rollback_plugin_fixture(&root, "accept", r#"{"accepted":true}"#);
    super::rollback::validate_update_rollback_with_plugins(
        &[accept],
        &root,
        "batch-1",
        false,
        "applied",
        &mods,
    )
    .fixture("accept rollback");
    let reject = update_rollback_plugin_fixture(
        &root,
        "reject",
        r#"{"accepted":false,"reason":"rollback policy violation"}"#,
    );
    let error = super::rollback::validate_update_rollback_with_plugins(
        &[reject],
        &root,
        "batch-1",
        true,
        "applied",
        &mods,
    )
    .expect_err("a rejecting plugin refuses the rollback");
    let message = error.to_string();
    assert!(
        message.contains("seventh.update-rollback")
            && message.contains("rollback policy violation"),
        "{message}"
    );
    let invalid = update_rollback_plugin_fixture(&root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::rollback::validate_update_rollback_with_plugins(
        &[invalid],
        &root,
        "batch-1",
        false,
        "applied",
        &mods,
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.update-rollback")
            && message.contains("invalid update rollback verdict"),
        "{message}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

