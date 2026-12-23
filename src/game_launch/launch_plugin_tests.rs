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

#[test]
fn a_launch_strategy_plugin_resolves_program_args_and_environment()
{
    let root = crate::test_support::test_fixture_root("launch-resolve");
    fs::write(root.join("ModLauncher.exe"), b"launcher").expect("write launcher");
    let plugin = crate::test_support::stub_plugin(
        &root.join("plugin"),
        "seventh.launch",
        &["resolve_launch"],
        "{\"program\":\"ModLauncher.exe\",\"args\":[\"-modded\",\"-run\"],\"env\":{\"MOD_STRATEGY\":\"yes\"}}",
    );
    let args = vec!["base-arg".to_string()];
    let env = BTreeMap::from([("KEEP".to_string(), "1".to_string())]);
    let strategy_id = StrategyId::parse("seventh-launch").expect("valid strategy id");
    let resolved = resolve_launch_with_plugin(
        &plugin,
        &root,
        &strategy_id,
        Some("classic"),
        Some("mod-launcher"),
        &args,
        &env,
    )
    .expect("launch plugin resolves");
    assert_eq!(resolved.executable, root.join("ModLauncher.exe"));
    assert_eq!(resolved.args, vec!["-modded".to_string(), "-run".to_string()]);
    assert_eq!(resolved.env.get("KEEP").map(String::as_str), Some("1"));
    assert_eq!(
        resolved.env.get("MOD_STRATEGY").map(String::as_str),
        Some("yes")
    );
    fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn a_launch_strategy_plugin_response_is_validated_by_the_host()
{
    let cases = [
        (
            "missing-program",
            "{\"args\":[]}",
            &["resolve_launch"][..],
            "no launch program",
        ),
        (
            "escaping-program",
            "{\"program\":\"../escape.exe\"}",
            &["resolve_launch"][..],
            "launch program",
        ),
        (
            "missing-executable",
            "{\"program\":\"Missing.exe\"}",
            &["resolve_launch"][..],
            "is not a file",
        ),
        (
            "bad-args",
            "{\"program\":\"Game.exe\",\"args\":\"-modded\"}",
            &["resolve_launch"][..],
            "args must be an array",
        ),
        (
            "bad-env",
            "{\"program\":\"Game.exe\",\"env\":[\"MOD_STRATEGY=yes\"]}",
            &["resolve_launch"][..],
            "env must be an object",
        ),
        (
            "missing-operation",
            "{\"program\":\"Game.exe\"}",
            &["validate_launch"][..],
            "does not declare `resolve_launch`",
        ),
    ];
    for (name, response, operations, expected) in cases
    {
        let root = crate::test_support::test_fixture_root(&format!("launch-invalid-{name}"));
        if response.contains("Game.exe")
        {
            fs::write(root.join("Game.exe"), b"game").expect("write game");
        }
        let plugin = crate::test_support::stub_plugin(
            &root.join("plugin"),
            "seventh.launch",
            operations,
            response,
        );
        let strategy_id = StrategyId::parse("seventh-launch").expect("valid strategy id");
        let error = resolve_launch_with_plugin(
            &plugin,
            &root,
            &strategy_id,
            None,
            None,
            &[],
            &BTreeMap::new(),
        )
        .expect_err("invalid launch strategy response is refused");
        assert!(
            error.to_string().contains(expected),
            "{name}: {error}"
        );
        fs::remove_dir_all(&root).expect("remove fixture root");
    }
}
