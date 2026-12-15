//! `operation authorize`: authorize a proposed operation by its digest.

use super::{OperationCommandOptions, AppError, usage_error, authorize_operation, print_json_report};

/// One `operation authorize` invocation.
pub(in crate::cli) fn operation_authorize(options: OperationCommandOptions) -> Result<(), AppError>
{
    let digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            let [operation_id] = positional.as_slice()
            else
            {
                return Err(usage_error("operation authorize needs one operation id"));
            };
            let digest = digest.ok_or_else(|| {
                usage_error("operation authorize needs --digest <authorization digest>")
            })?;
            let report = authorize_operation(&game_root, operation_id, &digest)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "operation: {}  state: {:?}",
                report.operation.id, report.operation.state
            );
            println!("record: {}", report.path);
            return Ok(());

}
