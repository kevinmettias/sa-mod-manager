//! `operation list` and `operation show`: the recorded operations and one operation's details.

use super::{OperationCommandOptions, AppError, usage_error, list_operations, print_json_report, read_operation};

/// One `operation list` invocation.
pub(in crate::cli) fn operation_list(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if !positional.is_empty()
            {
                return Err(usage_error("operation list takes no positional argument"));
            }
            let operations = list_operations(&game_root);
            if json
            {
                print_json_report(&serde_json::json!({
                    "operations": operations,
                }))?;
                return Ok(());
            }
            if operations.is_empty()
            {
                println!("no operations recorded");
                return Ok(());
            }
            for operation in &operations
            {
                println!(
                    "{}  {:?}  {}  {} `{}`",
                    operation.id,
                    operation.state,
                    operation.kind,
                    operation.subject.target,
                    operation.subject.plan_id
                );
                if let Some(proposal) = &operation.proposal
                {
                    println!(
                        "  authorization digest: {}",
                        proposal.authorization_digest
                    );
                }
            }
            return Ok(());

}

/// One `operation show` invocation.
pub(in crate::cli) fn operation_show(options: OperationCommandOptions) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            let [operation_id] = positional.as_slice()
            else
            {
                return Err(usage_error("operation show needs one operation id"));
            };
            let operation = read_operation(&game_root, operation_id)?;
            if json
            {
                print_json_report(&operation)?;
                return Ok(());
            }
            println!("operation: {}  state: {:?}", operation.id, operation.state);
            println!(
                "kind: {}  profile: {}  plan: {}",
                operation.kind, operation.subject.profile, operation.subject.plan_id
            );
            for phase in &operation.phases
            {
                println!(
                    "  {:?}  {:?}  {}",
                    phase.kind, phase.outcome, phase.summary
                );
                for evidence in &phase.evidence
                {
                    println!("    {evidence}");
                }
            }
            return Ok(());

}
