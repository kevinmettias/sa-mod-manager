use crate::prelude::FixtureValue;

mod backup_restoration;
mod new_file_removal;
mod case_variants;
mod preflight_refusals;
mod damaged_records;
mod interrupted_transactions;
mod kept_modloader_ini;
mod already_rolled_back;
mod moved_game_folder;
mod read_only_files;

use super::super::copy_journal::file_hash;
use crate::prelude::*;

fn new_line(dest: &Path) -> String
{
    return format!("new={}", escape_value(&dest.display().to_string()));
}

fn backup_line(dest: &Path, backup: &Path) -> String
{
    return format!(
        "backup={}|{}|{}",
        escape_value(&dest.display().to_string()),
        escape_value(&backup.display().to_string()),
        file_hash(backup).fixture("the test fixture is created before this assertion reads it")
    );
}

fn copy_line(source: &Path, dest: &Path) -> String
{
    return format!(
        "copy={}|{}|{}",
        escape_value(&source.display().to_string()),
        escape_value(&dest.display().to_string()),
        file_hash(dest).fixture("the test fixture is created before this assertion reads it")
    );
}

fn write_journal(path: &Path, lines: &[String])
{
    let mut text = "version=1\nmode=ephemeral-run\n".to_string();
    for line in lines
    {
        text.push_str(line);
        text.push('\n');
    }
    write_file(path, &text);
}

fn write_file(path: &Path, text: &str)
{
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
    }
    fs::write(path, text).fixture("the test fixture is created before this assertion reads it");
}

fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
    fs::write(root.join("gta_sa.exe"), b"exe").fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(root.join(".sa-mod-manager").join("journals")).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(root.join(".sa-mod-manager").join("backups")).fixture("the test fixture is created before this assertion reads it");
    return root;
}

fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}

fn rollback_plugin_fixture(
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile rollback plugin"))
        .fixture("write rollback plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.rollback").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_rollback".to_string()],
        module_path,
    };
}

#[test]
fn a_rollback_plugin_can_accept_or_reject_a_rollback()
{
    let root = test_root("rollback_plugin");
    let journal = root.join(".sa-mod-manager").join("journals").join("run-1.journal");
    let accept = rollback_plugin_fixture(&root, "accept", r#"{"accepted":true}"#);
    super::validate_rollback_with_plugins(&[accept], &root, &journal, false, false)
        .fixture("accept rollback");
    let reject = rollback_plugin_fixture(
        &root,
        "reject",
        r#"{"accepted":false,"reason":"rollback policy violation"}"#,
    );
    let error = super::validate_rollback_with_plugins(&[reject], &root, &journal, true, true)
        .expect_err("a rejecting plugin refuses the rollback");
    let message = error.to_string();
    assert!(
        message.contains("seventh.rollback") && message.contains("rollback policy violation"),
        "{message}"
    );
    let invalid = rollback_plugin_fixture(&root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::validate_rollback_with_plugins(&[invalid], &root, &journal, false, false)
        .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.rollback") && message.contains("invalid rollback verdict"),
        "{message}"
    );
    remove_directory_if_exists(&root).fixture("remove fixture");
}
