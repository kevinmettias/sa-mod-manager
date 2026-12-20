use super::*;

fn launch_plugin_fixture(name: &str, response: &str) -> (PathBuf, crate::capabilities::package_store::ExternalPluginSpec)
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-launch-plugin-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("create fixture root");
    let escaped = response.replace('"', "\\\"");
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
    let module_path = root.join("launch.wasm");
    fs::write(&module_path, wat::parse_str(&wat).expect("compile plugin")).expect("write plugin");
    let plugin = crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.launch").expect("valid plugin id"),
        module: "launch.wasm".to_string(),
        contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_launch".to_string()],
        module_path,
    };
    return (root, plugin);
}

#[test]
fn a_launch_plugin_can_accept_a_launch()
{
    let (root, plugin) = launch_plugin_fixture("accept", r#"{"accepted":true,"reason":"ok"}"#);
    let executable = root.join("Game.exe");
    let result = validate_launch_with_plugins(
        &[plugin],
        &root,
        &executable,
        Some("classic"),
        None,
        &[],
    );
    assert!(result.is_ok(), "{result:?}");
    fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn a_launch_plugin_can_reject_a_launch()
{
    let (root, plugin) = launch_plugin_fixture("reject", r#"{"accepted":false,"reason":"unsafe profile"}"#);
    let executable = root.join("Game.exe");
    let error = validate_launch_with_plugins(
        &[plugin],
        &root,
        &executable,
        None,
        None,
        &["-arg".to_string()],
    )
    .expect_err("a rejecting plugin refuses the launch");
    let message = error.to_string();
    assert!(
        message.contains("seventh.launch") && message.contains("unsafe profile"),
        "{message}"
    );
    fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn a_launch_plugin_returning_an_invalid_verdict_is_refused()
{
    let (root, plugin) = launch_plugin_fixture("invalid", r#"{"accepted":"yes"}"#);
    let executable = root.join("Game.exe");
    let error = validate_launch_with_plugins(
        &[plugin],
        &root,
        &executable,
        None,
        None,
        &[],
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.launch") && message.contains("invalid launch verdict"),
        "{message}"
    );
    fs::remove_dir_all(&root).expect("remove fixture root");
}
