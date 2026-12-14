//! Refuses a preset command output that would overwrite one of its own inputs.

use crate::prelude::{AppError, fs, Path};
use super::usage_error;

/// Refuse an output that is one of the command's own input files, in any
/// spelling. A mix written over its base replaced the player's original
/// preset with no backup, and one written over its overlay lost every
/// setting the mix did not pick: a derived file goes to a new path.
pub(super) fn refuse_output_over_input(output: &Path, inputs: &[&Path]) -> Result<(), AppError>
{
    // A file that does not exist yet is no input; the real path of one that
    // does names it in every spelling, case and link included.
    let Ok(output_file) = fs::canonicalize(output) else {
        return Ok(());
    };
    let Some(input) = inputs
        .iter()
        .find(|input| fs::canonicalize(input).is_ok_and(|input_file| input_file == output_file))
    else
    {
        return Ok(());
    };
    return Err(usage_error(&format!(
        "--output {} is the input {}; write the result to a new file",
        output.display(),
        input.display()
    )));
}
