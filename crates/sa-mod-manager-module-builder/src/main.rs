//! Builds the packages' plugin modules and installs them.
//!
//! `cargo run -p sa-mod-manager-module-builder` builds the modules whose source
//! changed since they were installed; `-- <package>...` builds those named, and
//! `-- --all` every one.

use sa_mod_manager_module_builder::{
    InstalledModule, PackageModule, module_digest, package_modules, read_installed, source_digest,
    write_installed,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const TARGET: &str = "wasm32-unknown-unknown";
const PROFILE: &str = "package-module";

fn main() -> ExitCode
{
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    return match build(&arguments)
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) =>
        {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    };
}

fn build(arguments: &[String]) -> Result<(), String>
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("this crate is not inside the repository")?;
    let modules = package_modules(root)?;
    let is_every = arguments.iter().any(|argument| return argument == "--all");
    let named: Vec<&String> =
        arguments.iter().filter(|argument| return !argument.starts_with("--")).collect();
    for name in &named
    {
        if !modules.iter().any(|module| return module.package == **name)
        {
            return Err(format!("no package `{name}` has a module crate"));
        }
    }
    let mut installed = read_installed(root)?;
    installed.retain(|package, _| {
        return modules.iter().any(|module| return module.package == *package);
    });
    for module in &modules
    {
        let source = source_digest(root, &module.crate_directory())?;
        let is_wanted = if named.is_empty()
        {
            is_every || !is_current(root, module, &source, installed.get(&module.package))
        }
        else
        {
            named.contains(&&module.package)
        };
        if !is_wanted
        {
            println!("{}: up to date", module.package);
            continue;
        }
        let digest = install(root, module)?;
        println!("{}: installed as {}", module.package, module.files.join(", "));
        installed.insert(module.package.clone(), InstalledModule { source, module: digest });
        // After each one, so a later failure leaves a true record.
        write_installed(root, &installed)?;
    }
    return Ok(());
}

/// Whether every installed copy is the module this source makes.
fn is_current(
    root: &Path,
    module: &PackageModule,
    source: &str,
    installed: Option<&InstalledModule>,
) -> bool
{
    return installed.is_some_and(|installed| {
        return installed.source == source
            && module.files.iter().all(|file| {
                return module_digest(&root.join(file)).as_ref() == Ok(&installed.module);
            });
    });
}

/// Compiler flags that take this computer's folders out of the module: the
/// compiler writes source paths into panic messages, and modules are published.
fn source_path_flags() -> String
{
    return [("USERPROFILE", "~"), ("HOME", "~"), ("RUSTUP_HOME", "rustup"), ("CARGO_HOME", "cargo")]
        .into_iter()
        .filter_map(|(variable, name)| {
            let folder = std::env::var(variable).ok().filter(|folder| return !folder.is_empty())?;
            return Some(format!("--remap-path-prefix={folder}={name}"));
        })
        .collect::<Vec<_>>()
        .join("\x1f");
}

/// Build the module and put a copy at each of its places; its digest.
fn install(root: &Path, module: &PackageModule) -> Result<String, String>
{
    let cargo = std::env::var_os("CARGO").map_or_else(|| return PathBuf::from("cargo"), PathBuf::from);
    let status = Command::new(cargo)
        .current_dir(root)
        .args(["build", "--locked", "--profile", PROFILE, "--target", TARGET, "-p"])
        .arg(module.crate_name())
        .env("CARGO_ENCODED_RUSTFLAGS", source_path_flags())
        .status()
        .map_err(|error| format!("start cargo: {error}"))?;
    if !status.success()
    {
        return Err(format!(
            "{} was not built; a missing target is added with `rustup target add {TARGET}`",
            module.crate_name()
        ));
    }
    let built = root
        .join("target")
        .join(TARGET)
        .join(PROFILE)
        .join(format!("{}.wasm", module.crate_name().replace('-', "_")));
    for file in &module.files
    {
        fs::copy(&built, root.join(file))
            .map_err(|error| format!("copy {} to {file}: {error}", built.display()))?;
    }
    return module_digest(&built);
}
