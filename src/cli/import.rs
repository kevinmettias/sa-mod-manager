//! `import`, `import-batch`, `config-new` and `extract-stage`: bring packages into the library, staging or a mod config.

use crate::prelude::{acquire_run_lock, analyze_package, AppError, AuthorizedImportQuery, begin_operation_execution, build_install_plan, detected_option_sources, ExecutionRecord, extract_to_staging, finish_operation_execution, fs, import_package_with_options, import_package_with_options_as, ImportRequest, inspect_imported_mod, is_nested_archive_entry, OptionSelection, PathBuf, preview_import, record_operation_verification, require_authorized_import, RootRefresh, VerificationRecord, write_mod_config_json};
use super::{CliArguments, options_from_cli_arguments, usage_error, INCLUDE_FLAG, EXCLUDE_FLAG};

pub(super) fn handle_config_new_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let include_all_options = arguments.iter().any(|arg| arg == "--all-options");
    arguments.retain(|arg| arg != "--all-options");
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let mut options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    // The config keeps no library source, so a run extracts the package and
    // the archive it carries; the roots must describe that content.
    let analyzed = analyze_package(&package_path, &options.game_root)?;
    let report = crate::parsing::deployed_package_report(
        analyzed,
        |unpacked| analyze_package(unpacked, &options.game_root),
    )?;
    if include_all_options
    {
        options.includes.extend(detected_option_sources(&report));
    }
    let mut plan = build_install_plan(&report, &options);
    crate::planning::add_plugin_proposed_operations(&options.game_root, &report, &mut plan)?;
    return write_mod_config_json(&report, &plan);
}

pub(super) fn handle_import_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let include_all_options = if arguments.iter().any(|arg| arg == "--all-options")
    {
        OptionSelection::IncludeAll
    }
    else
    {
        OptionSelection::DeclaredOnly
    };
    arguments.retain(|arg| arg != "--all-options");
    let refresh_roots = arguments.iter().any(|arg| arg == "--refresh-roots");
    arguments.retain(|arg| arg != "--refresh-roots");
    let dry_run = arguments.iter().any(|arg| arg == "--dry-run");
    arguments.retain(|arg| arg != "--dry-run");
    let mut operation_id: Option<String> = None;
    let mut filtered: Vec<String> = Vec::new();
    let mut operation_iter = arguments.into_iter();
    while let Some(argument) = operation_iter.next()
    {
        if argument == "--operation"
        {
            let Some(value) = operation_iter.next()
            else
            {
                return Err(usage_error("--operation needs an operation id"));
            };
            operation_id = Some(value);
            continue;
        }
        filtered.push(argument);
    }
    arguments = filtered;
    let mut as_id: Option<String> = None;
    let mut filtered: Vec<String> = Vec::new();
    let mut argument_iter = arguments.into_iter();
    while let Some(argument) = argument_iter.next()
    {
        if argument == "--as-id"
        {
            as_id = argument_iter.next();
            if as_id.is_none()
            {
                return Err(usage_error("--as-id needs a mod id"));
            }
            continue;
        }
        filtered.push(argument);
    }
    arguments = filtered;
    if operation_id.is_some()
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        && arguments
            .iter()
            .any(|argument| argument == INCLUDE_FLAG || argument == EXCLUDE_FLAG)
    {
        return Err(usage_error(
            "import --operation cannot combine with --include/--exclude; the operation binds the analyzed plan",
        ));
    }
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    if dry_run
    {
        return preview_import(&package_path, &options, include_all_options, as_id.as_deref());
    }
    // Serialize imports with runs/cleanup so library and game state cannot race.
    let _run_lock = acquire_run_lock(&options.game_root)?;
    let Some(operation_id) = operation_id
    else
    {
        return import_package_with_options_as(ImportRequest {
            package: &package_path,
            options: &options,
            include_all_options: include_all_options.has_all_inclusions(),
            refresh_roots,
            as_id: as_id.as_deref(),
        });
    };
    if refresh_roots
    {
        return Err(usage_error(
            "import --operation cannot combine with --refresh-roots; the operation binds the analyzed plan",
        ));
    }
    let (_, preview) = require_authorized_import(AuthorizedImportQuery {
        game_root: &options.game_root,
        operation_id: &operation_id,
        package: &package_path,
        as_id: as_id.as_deref(),
        include_all_options: include_all_options.has_all_inclusions(),
    })?;
    begin_operation_execution(&options.game_root, &operation_id)?;
    let result = import_package_with_options_as(ImportRequest {
        package: &package_path,
        options: &options,
        include_all_options: include_all_options.has_all_inclusions(),
        refresh_roots: false,
        as_id: as_id.as_deref(),
    });
    if let Err(err) = result
    {
        let _ = finish_operation_execution(
        &options.game_root,
        &operation_id,
        ExecutionRecord {
            failed: true,
            summary: format!("import failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
        let _ = record_operation_verification(
        &options.game_root,
        &operation_id,
        VerificationRecord {
            verified: false,
            summary: "import did not complete, so no postcondition could be verified".to_string(),
            evidence: Vec::new(),
        },
        );
        return Err(err);
    }
    let present = inspect_imported_mod(&options.game_root, &preview.package_id)
        .ok()
        .flatten()
        .is_some();
    let _ = finish_operation_execution(
        &options.game_root,
        &operation_id,
        ExecutionRecord {
            failed: !present,
            summary: format!(
            "imported package `{}`{}",
            preview.package_id,
            if present { "" } else { " (not found afterwards)" }
        ),
            evidence: vec![format!("package identity {}", preview.package_identity)],
        },
        );
    let _ = record_operation_verification(
        &options.game_root,
        &operation_id,
        VerificationRecord {
            verified: present,
            summary: if present
        {
            format!("package `{}` is present in the library", preview.package_id)
        }
        else
        {
            format!(
                "package `{}` could not be found after import",
                preview.package_id
            )
        },
            evidence: Vec::new(),
        },
        );
    return Ok(());
}

pub(super) fn is_batch_archive(name: &str) -> bool
{
    return is_nested_archive_entry(name) || name.to_ascii_lowercase().ends_with(".wrap");
}

pub(super) fn handle_import_batch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let include_all_options = if arguments.iter().any(|arg| arg == "--all-options")
    {
        OptionSelection::IncludeAll
    }
    else
    {
        OptionSelection::DeclaredOnly
    };
    arguments.retain(|arg| arg != "--all-options");
    let refresh_roots = arguments.iter().any(|arg| arg == "--refresh-roots");
    arguments.retain(|arg| arg != "--refresh-roots");
    let mut cursor = CliArguments::new(arguments);
    let directory = PathBuf::from(cursor.required("folder of packages")?);
    let options = options_from_cli_arguments(cursor)?;
    if !directory.is_dir()
    {
        return Err(AppError::CommandLine(format!(
            "import-batch needs a folder of packages: {}",
            directory.display()
        )));
    }
    let mut packages = Vec::new();
    for entry in fs::read_dir(&directory)?.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if !path.is_file()
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if is_batch_archive(&name)
        {
            packages.push(path);
        }
    }
    packages.sort();
    if packages.is_empty()
    {
        return Err(AppError::Usage(format!(
            "no package archives in {}",
            directory.display()
        )));
    }
    // Serialize the whole batch with runs/cleanup: imports mutate shared state.
    let _run_lock = acquire_run_lock(&options.game_root)?;
    let mut imported = 0usize;
    let mut failed = 0usize;
    for package in &packages
    {
        match import_package_with_options(
            package,
            &options,
            include_all_options,
            if refresh_roots
            {
                RootRefresh::Refresh
            }
            else
            {
                RootRefresh::Keep
            },
        )
        {
            Ok(()) => imported = imported.saturating_add(1),
            Err(err) => {
                failed = failed.saturating_add(1);
                println!("failed: {}: {err}", package.display());
            }
        }
    }
    println!(
        "imported {imported} of {} package(s) from {}",
        packages.len(),
        directory.display()
    );
    if failed > 0
    {
        return Err(AppError::Tool(format!(
            "{failed} package(s) failed to import"
        )));
    }
    return Ok(());
}

pub(super) fn handle_extract_stage_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    return extract_to_staging(&package_path, &options.game_root);
}
