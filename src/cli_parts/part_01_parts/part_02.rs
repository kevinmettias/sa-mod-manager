
fn handle_install_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let permanent = arguments.iter().any(|arg| arg == "--permanent");
    let force = arguments.iter().any(|arg| arg == "--force");
    let include_all_options = if arguments.iter().any(|arg| arg == "--all-options")
    {
        OptionSelection::IncludeAll
    }
    else
    {
        OptionSelection::DeclaredOnly
    };
    arguments.retain(|arg| arg != "--permanent" && arg != "--force" && arg != "--all-options");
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
    if !permanent
    {
        return Err(usage_error(
            "install writes permanently; pass --permanent or use import/profile/prepare-run",
        ));
    }
    if operation_id.is_some()
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        && arguments
            .iter()
            .any(|argument| argument == INCLUDE_FLAG || argument == EXCLUDE_FLAG)
    {
        return Err(usage_error(
            "install --operation cannot combine with --include/--exclude; the operation binds the analyzed plan",
        ));
    }
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let mut options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    // The plan describes what the install copies: the content of an archive
    // the package carries, not the carrier's own listing.
    let analyzed = analyze_package(&package_path, &options.game_root)?;
    let report = crate::parsing::deployed_package_report(
        analyzed,
        |unpacked| analyze_package(unpacked, &options.game_root),
    )?;
    if include_all_options.has_all_inclusions()
    {
        options.includes.extend(detected_option_sources(&report));
    }
    let mut preflight_overrides = Vec::new();
    check_review_required(
        report.shape,
        ForceMode::from_force(force),
        &package_path,
        &mut preflight_overrides,
    )?;
    let (report, mut plan, authorized_digest) = if let Some(operation_id) = &operation_id
    {
        let operation = require_authorized_deploy(
            &options.game_root,
            operation_id,
            &package_path,
            include_all_options,
        )?;
        let Some(digest) = operation
            .proposal
            .as_ref()
            .map(|proposal| proposal.plan_digest.clone())
        else
        {
            return Err(AppError::Usage(format!(
                "operation {operation_id} binds no plan; propose the deployment again"
            )));
        };
        // Execute the plan the owner authorized, built as its preview built
        // it (the mod's stored option choices included), never a fresh one.
        let prepared = crate::workspace::authorized_operation_plan(
            &package_path,
            &options.game_root,
            include_all_options,
            &digest,
        )?;
        begin_operation_execution(&options.game_root, operation_id)?;
        (prepared.report, prepared.plan, Some(digest))
    }
    else
    {
        let plan = build_install_plan(&report, &options);
        (report, plan, None)
    };
    sort_operations_for_apply(&mut plan);
    let result = apply_install_plan_with_overrides(
        &package_path,
        &plan,
        &preflight_overrides,
    )
    .and_then(|_| write_package_manifest(&report, &plan));
    if let Some(operation_id) = &operation_id
    {
        match &result
        {
            Ok(()) => verify_authorized_deployment(DeploymentVerification {
                game_root: &options.game_root,
                operation_id,
                package_path: &package_path,
                include_all_options,
                authorized_digest: authorized_digest.as_ref(),
                package_id: &plan.package_id,
                planned_operations: plan.operations.len(),
            }),
            Err(err) =>
            {
                let _ = finish_operation_execution(
        &options.game_root,
        operation_id,
        ExecutionRecord {
            failed: true,
            summary: format!("permanent deployment failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
                let _ = record_operation_verification(
        &options.game_root,
        operation_id,
        VerificationRecord {
            verified: false,
            summary: "deployment did not complete".to_string(),
            evidence: Vec::new(),
        },
        );
            }
        }
    }
    return result;
}

/// Refuse a package shape the policy holds for review, recording the --force override.
fn check_review_required(
    shape: Option<PackageShape>,
    force: ForceMode,
    package_path: &Path,
    preflight_overrides: &mut Vec<String>,
) -> Result<(), AppError>
{
    let Some(shape) = shape else {
        return Ok(());
    };
    if !shape.is_review_required()
    {
        return Ok(());
    }
    if !force.is_forced()
    {
        return Err(AppError::Usage(format!(
            "{} is a {} package and needs review; inspect it, then pass --force to install",
            package_path.display(),
            shape.as_str()
        )));
    }
    preflight_overrides.push(format!(
        "package shape {} installed with --force",
        shape.as_str()
    ));
    return Ok(());
}

/// Record the deployment's success and whether its package plan still hashes
/// to the digest the owner authorized.
fn verify_authorized_deployment(verification: DeploymentVerification<'_>)
{
    let current = preview_import_operation(
        verification.package_path,
        verification.game_root,
        verification.include_all_options,
        None,
    )
    .ok()
    .map(|preview| preview.plan_digest);
    let verified = current.is_some() && current.as_ref() == verification.authorized_digest;
    let _ = finish_operation_execution(
        verification.game_root,
        verification.operation_id,
        ExecutionRecord {
            failed: false,
            summary: format!(
                "permanent deployment of `{}` completed",
                verification.package_id
            ),
            evidence: vec![format!(
                "{} planned operation(s)",
                verification.planned_operations
            )],
        },
    );
    let _ = record_operation_verification(
        verification.game_root,
        verification.operation_id,
        VerificationRecord {
            verified,
            summary: if verified
            {
                "the package plan is unchanged after deployment"
                    .to_string()
            }
            else
            {
                "the package plan could not be re-verified".to_string()
            },
            evidence: Vec::new(),
        },
    );
}

/// The facts needed to re-verify the plan a deployment was authorized for.
struct DeploymentVerification<'a>
{
    game_root: &'a Path,
    operation_id: &'a str,
    package_path: &'a Path,
    include_all_options: OptionSelection,
    authorized_digest: Option<&'a String>,
    package_id: &'a str,
    planned_operations: usize,
}

fn handle_config_new_command(arguments: Vec<String>) -> Result<(), AppError>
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
    let plan = build_install_plan(&report, &options);
    return write_mod_config_json(&report, &plan);
}

fn handle_import_command(arguments: Vec<String>) -> Result<(), AppError>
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

fn is_batch_archive(name: &str) -> bool
{
    return is_nested_archive_entry(name) || name.to_ascii_lowercase().ends_with(".wrap");
}
