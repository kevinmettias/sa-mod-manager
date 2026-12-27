use super::check_module;
use std::path::PathBuf;

fn problems_of(name: &str, module: &str) -> Vec<String>
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| return duration.as_nanos());
    let path: PathBuf =
        std::env::temp_dir().join(format!("sa-mod-manager-module-check-{name}-{}-{nanos}.wasm", std::process::id()));
    std::fs::write(&path, wat::parse_str(module).expect("compile fixture module")).expect("write module");
    let problems = check_module(&path);
    std::fs::remove_file(&path).expect("remove module");
    return problems;
}

const EXPORTS: &str = r#"(memory (export "memory") 1)
    (func (export "alloc") (param i32) (result i32) (i32.const 0))
    (func (export "run") (param i32 i32) (result i64) (i64.const 0))"#;

#[test]
fn a_module_that_keeps_the_contract_has_no_problems()
{
    let module = format!(
        r#"(module (import "host" "file_size" (func (param i32 i32) (result i64))) {EXPORTS})"#
    );
    assert_eq!(problems_of("sound", &module), Vec::<String>::new());
}

#[test]
fn every_missing_export_and_foreign_import_is_named()
{
    let module = r#"(module
        (import "host" "write_file" (func (param i32 i32) (result i32)))
        (import "host" "file_size" (func (param i32) (result i64)))
        (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))
        (func (export "run") (param i32) (result i64) (i64.const 0)))"#;
    let problems = problems_of("broken", module).join("\n");
    for expected in [
        "export its memory as `memory`",
        "export the function `alloc`",
        "function `run` does not take",
        "`host.write_file`",
        "`host.file_size`",
        "`wasi_snapshot_preview1.fd_write`",
    ]
    {
        assert!(problems.contains(expected), "{expected} in:\n{problems}");
    }
}

#[test]
fn a_file_that_is_no_module_is_said_to_be_none()
{
    let problems = check_module(&std::env::temp_dir().join("sa-mod-manager-no-such-module.wasm"));
    assert_eq!(problems.len(), 1, "{problems:?}");
}

/// The list a module is checked against is the one the sandbox starts it with:
/// a module that imports all of it, in the listed form, runs.
#[test]
fn every_call_that_is_listed_is_offered_when_a_module_runs()
{
    let imports: String = crate::host_calls::offered()
        .iter()
        .map(|(name, signature)| {
            let named = |types: &[wasmi::ValType]| {
                return types
                    .iter()
                    .map(|value| return if *value == wasmi::ValType::I64 { "i64" } else { "i32" })
                    .collect::<Vec<_>>()
                    .join(" ");
            };
            return format!(
                "(import \"host\" \"{name}\" (func (param {}) (result {})))\n",
                named(signature.params()),
                named(signature.results())
            );
        })
        .collect();
    let answer = r#"{"decision":"pass"}"#;
    let module = format!(
        r#"(module {imports} (memory (export "memory") 1)
            (data (i32.const 8) "{}")
            (func (export "alloc") (param i32) (result i32) (i32.const 1024))
            (func (export "run") (param i32 i32) (result i64) (i64.const {})))"#,
        answer.replace('"', "\\22"),
        sa_mod_manager_plugin_contract::pack_range(8, u32::try_from(answer.len()).expect("a short answer")),
    );
    assert_eq!(problems_of("all-calls", &module), Vec::<String>::new());

    let path = std::env::temp_dir().join(format!("sa-mod-manager-all-calls-{}.wasm", std::process::id()));
    std::fs::write(&path, wat::parse_str(&module).expect("compile fixture module")).expect("write module");
    let response = crate::invoke_plugin(
        "seventh.all",
        &path,
        "1.0",
        &std::env::temp_dir(),
        "validate_proposal",
        &serde_json::json!({}),
    );
    std::fs::remove_file(&path).expect("remove module");
    let response = response.expect("the module runs");
    assert_eq!(response.get("decision").and_then(serde_json::Value::as_str), Some("pass"));
}
