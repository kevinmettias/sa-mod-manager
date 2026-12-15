//! `operation propose-patch|deploy|import|rollback|update`: propose a typed operation for authorization.

use super::{OperationCommandOptions, AppError, usage_error, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, propose_patch_operation, print_json_report, propose_deploy_operation, Path, propose_import_operation, propose_rollback_operation, propose_update_operation};

/// One `operation propose-patch` invocation.
pub(in crate::cli) fn operation_propose_patch(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let patch_file = options.patch_file;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            let [profile, target_path] = positional.as_slice()
            else
            {
                return Err(usage_error(
                    "operation propose-patch needs a profile and a target path",
                ));
            };
            let file = patch_file.as_deref().ok_or_else(|| {
                usage_error("operation propose-patch needs --file <patch.json>")
            })?;
            let text = read_capped(file, MAX_CONTROL_FILE_BYTES)
                .with_context(|| format!("read patch proposal {}", file.display()))?;
            let value: serde_json::Value = serde_json::from_str(&text)
                .map_err(|err| usage_error(&format!("invalid patch proposal: {err}")))?;
            let operations = match value
            {
                serde_json::Value::Array(operations) => operations,
                serde_json::Value::Object(mut object) =>
                {
                    object
                        .remove("operations")
                        .and_then(|value| value.as_array().cloned())
                        .ok_or_else(|| {
                            usage_error(
                                "patch proposal object needs an `operations` array",
                            )
                        })?
                }
                _ =>
                {
                    return Err(usage_error(
                        "patch proposal must be an array of operations or an object with `operations`",
                    ));
                }
            };
            let report = propose_patch_operation(
                &game_root,
                profile,
                target_path,
                operations,
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("patch digest: {}", proposal.plan_digest);
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

/// One `operation propose-deploy` invocation.
pub(in crate::cli) fn operation_propose_deploy(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let include_all_options = options.include_all_options;
    let positional = options.positional;

            let [package_path] = positional.as_slice()
            else
            {
                return Err(usage_error(
                    "operation propose-deploy needs one package path",
                ));
            };
            let report = propose_deploy_operation(
                &game_root,
                Path::new(package_path),
                include_all_options,
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("plan digest: {}", proposal.plan_digest);
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

/// One `operation propose-import` invocation.
pub(in crate::cli) fn operation_propose_import(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let as_id = options.as_id;
    let game_root = options.game_root;
    let json = options.json;
    let include_all_options = options.include_all_options;
    let positional = options.positional;

            let [package_path] = positional.as_slice()
            else
            {
                return Err(usage_error(
                    "operation propose-import needs one package path",
                ));
            };
            let report = propose_import_operation(
                &game_root,
                Path::new(package_path),
                as_id.as_deref(),
                include_all_options,
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("plan digest: {}", proposal.plan_digest);
                for item in &proposal.items
                {
                    println!(
                        "  import {} as `{}`{}",
                        item.download_sha256.as_deref().unwrap_or("(unknown)"),
                        item.mod_id,
                        if item.include { "" } else { " (excluded)" }
                    );
                }
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

/// One `operation propose-rollback` invocation.
pub(in crate::cli) fn operation_propose_rollback(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            let [batch_id] = positional.as_slice()
            else
            {
                return Err(usage_error(
                    "operation propose-rollback needs one update batch id",
                ));
            };
            let report = propose_rollback_operation(&game_root, batch_id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("batch digest: {}", proposal.plan_digest);
                for item in &proposal.items
                {
                    println!(
                        "  {} {} -> {}",
                        item.mod_id,
                        item.from_version.as_deref().unwrap_or("?"),
                        item.to_version
                    );
                }
                for skip in &proposal.skipped
                {
                    println!("  skipped: {skip}");
                }
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

/// One `operation propose-update` invocation.
pub(in crate::cli) fn operation_propose_update(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            let [plan_id] = positional.as_slice()
            else
            {
                return Err(usage_error(
                    "operation propose-update needs one update plan id",
                ));
            };
            let report = propose_update_operation(&game_root, plan_id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("plan digest: {}", proposal.plan_digest);
                for item in &proposal.items
                {
                    println!(
                        "  {} {} -> {}{}",
                        item.mod_id,
                        item.from_version.as_deref().unwrap_or("?"),
                        item.to_version,
                        item.download_sha256
                            .as_deref()
                            .map(|digest| format!("  {digest}"))
                            .unwrap_or_else(|| "  (needs a local archive)".to_string())
                    );
                }
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}
