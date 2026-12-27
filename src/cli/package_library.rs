//! `packages validate`, `packages install` and `packages remove`: the user's own game packages.

use crate::capabilities::package_store::{ModuleCheck, PackageCheck, PackagePlace, PackageSourceKind};
use crate::prelude::{AppError, DryRun, PathBuf};
use crate::reporting::command_word;
use crate::workspace::package_library::{
    PackageChange, PackageInstallReport, PackageRemovalReport, install_package, remove_package,
    validate_package,
};
use super::{print_json_report, usage_error};

/// What a command of this family was asked to do, and to what.
struct PackageArguments
{
    subject: String,
    replace: bool,
    dry_run: bool,
    json: bool,
}

/// Read the arguments. `flags` are the ones the command knows beside `--json`.
fn read_arguments(arguments: Vec<String>, subject: &str, flags: &[&str]) -> Result<PackageArguments, AppError>
{
    let mut read = PackageArguments { subject: String::new(), replace: false, dry_run: false, json: false };
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => read.json = true,
            "--replace" if flags.contains(&"--replace") => read.replace = true,
            "--dry-run" if flags.contains(&"--dry-run") => read.dry_run = true,
            other if other.starts_with('-') => return Err(usage_error(&format!("unexpected argument `{other}`"))),
            _ if !read.subject.is_empty() => return Err(usage_error(&format!("pass one {subject}, not several"))),
            _ => read.subject = argument,
        }
    }
    if read.subject.is_empty()
    {
        return Err(usage_error(&format!("pass the {subject}")));
    }
    return Ok(read);
}

const SOURCE: &str = "folder or .zip file of a game package";

pub(super) fn handle_validate_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let arguments = read_arguments(arguments, SOURCE, &[])?;
    let check = validate_package(&PathBuf::from(&arguments.subject))?;
    if arguments.json
    {
        print_json_report(&serde_json::json!({ "accepted": check.is_accepted(), "check": check }))?;
    }
    else
    {
        print_check(&check);
        print_folder_name_note(&check);
    }
    return refuse_unaccepted(&check, "it would not work");
}

pub(super) fn handle_install_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let arguments = read_arguments(arguments, SOURCE, &["--replace", "--dry-run"])?;
    let dry_run = if arguments.dry_run { DryRun::Check } else { DryRun::Apply };
    let report = install_package(&PathBuf::from(&arguments.subject), arguments.replace, dry_run)?;
    if arguments.json
    {
        print_json_report(&report)?;
    }
    else
    {
        print_check(&report.check);
        print_installation(&report);
    }
    return refuse_unaccepted(&report.check, "nothing was installed");
}

pub(super) fn handle_remove_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let arguments = read_arguments(arguments, "id of an installed package", &["--dry-run"])?;
    let dry_run = if arguments.dry_run { DryRun::Check } else { DryRun::Apply };
    let report = remove_package(&arguments.subject, dry_run)?;
    if arguments.json
    {
        return print_json_report(&report);
    }
    print_removal(&report);
    return Ok(());
}

fn refuse_unaccepted(check: &PackageCheck, consequence: &str) -> Result<(), AppError>
{
    if check.is_accepted()
    {
        return Ok(());
    }
    let faulty_modules = check.modules.iter().filter(|module| return !module.problems.is_empty()).count();
    let mut parts = Vec::new();
    if !check.reasons.is_empty()
    {
        parts.push(check.reasons.join("; "));
    }
    if faulty_modules > 0
    {
        parts.push(format!("{faulty_modules} of its {} declared modules cannot run", check.modules.len()));
    }
    return Err(AppError::Usage(format!(
        "{} is refused, {consequence}: {}",
        named(check),
        parts.join("; ")
    )));
}

fn named(check: &PackageCheck) -> String
{
    return match &check.id
    {
        Some(id) => format!("package `{id}`"),
        None => format!("the package in {}", check.directory.display()),
    };
}

fn print_check(check: &PackageCheck)
{
    let unknown = "(not given)";
    println!("{} {}", named(check), check.version.as_deref().unwrap_or(unknown));
    println!("  from: {}", check.directory.display());
    println!("  game: {}", check.game.as_deref().unwrap_or(unknown));
    if check.reasons.is_empty()
    {
        println!("  package data: ok");
    }
    else
    {
        println!("  problems:");
        for reason in &check.reasons
        {
            println!("    - {reason}");
        }
    }
    print_modules(&check.modules);
    if let Some(current) = &check.current
        && check.is_accepted()
    {
        println!("  {}", place_note(current));
    }
    for lost in &check.stops_loading
    {
        println!("  warning: with it, package `{}` does not load any more: {}", lost.id, lost.reason);
    }
}

fn print_modules(modules: &[ModuleCheck])
{
    if modules.is_empty()
    {
        println!("  modules: none declared");
        return;
    }
    println!("  modules:");
    for module in modules
    {
        let verdict = if module.problems.is_empty() { "ok".to_string() } else { module.problems.join("; ") };
        println!("    {} ({}, {}): {verdict}", module.module, module.name, module.declared_in);
    }
}

/// What the package means for the one that has its id now.
fn place_note(current: &PackagePlace) -> String
{
    let version = current.version.as_deref().map_or_else(
        || return "which does not load".to_string(),
        |version| return format!("version {version}"),
    );
    let place = current.directory.display();
    return match current.source
    {
        PackageSourceKind::Bundled => format!(
            "installed, it takes the place of the package with this id that came with the manager ({version}, {place})"
        ),
        PackageSourceKind::Installed => format!("a package with this id is installed ({version}, {place})"),
        PackageSourceKind::Configured => format!(
            "a configured folder has a package with this id ({version}, {place}); that one is used before an installed one"
        ),
    };
}

/// The loader wants the folder named by the id. `packages install` sees to
/// that; a package used where it lies needs it already.
fn print_folder_name_note(check: &PackageCheck)
{
    let Some(id) = &check.id else
    {
        return;
    };
    let name = check.directory.file_name().map(|name| return name.to_string_lossy().into_owned());
    if check.directory.is_dir() && name.as_ref() != Some(id)
    {
        println!("  note: to be used where it lies, its folder has to be named `{id}`; `packages install` does that by itself");
    }
}

fn print_installation(report: &PackageInstallReport)
{
    let Some(destination) = &report.destination else
    {
        return;
    };
    match report.change
    {
        PackageChange::Refused => {}
        PackageChange::Previewed =>
        {
            println!("would install it in {}", destination.display());
            if report.replaces_installed
            {
                println!("would move the installed package to the trash folder of the packages first");
            }
            println!("dry run: nothing was changed");
        }
        PackageChange::Done =>
        {
            println!("installed in {}", destination.display());
            if let Some(kept) = &report.replaced_moved_to
            {
                println!("the package it replaces is kept in {}", kept.display());
            }
        }
    }
}

fn print_removal(report: &PackageRemovalReport)
{
    match &report.moved_to
    {
        Some(trash) =>
        {
            println!("removed package `{}`; it is kept in {}", report.id, trash.display());
            println!("to put it back: packages install {}", command_word(&trash.display().to_string()));
        }
        None => println!("would move package `{}` from {} to the trash folder of the packages", report.id, report.directory.display()),
    }
    match &report.successor
    {
        Some(next) if next.source == PackageSourceKind::Bundled =>
        {
            println!("the package with this id that came with the manager is used again ({})", described(next));
        }
        Some(next) => println!("the package with this id in {} is used", described(next)),
        None => println!("no other package has this id"),
    }
    for lost in &report.stops_loading
    {
        println!("warning: without it, package `{}` does not load any more: {}", lost.id, lost.reason);
    }
    for install in &report.installs_without_support
    {
        println!(
            "warning: {} at {} (registered as {}) loses its game support until its package is installed again",
            install.display_name, install.root, install.id
        );
    }
    println!("profiles, mods and saves are not touched");
    if report.change == PackageChange::Previewed
    {
        println!("dry run: nothing was changed");
    }
}

fn described(place: &PackagePlace) -> String
{
    let version = place.version.as_deref().map_or_else(
        || return "it does not load".to_string(),
        |version| return format!("version {version}"),
    );
    return format!("{version}, {}", place.directory.display());
}
