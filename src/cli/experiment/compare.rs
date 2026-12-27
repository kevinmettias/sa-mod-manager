//! `experiment compare`: compare two saved experiment records.

use super::{AppError, PathBuf, usage_error, compare_experiment_files, print_json_report};

pub(in crate::cli) fn handle_experiment_compare_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => paths.push(PathBuf::from(other)),
        }
    }
    let [a, b] = paths.as_slice() else
    {
        return Err(usage_error("experiment compare needs two record paths"));
    };
    let report = compare_experiment_files(a, b)?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("a: {}", report.a);
        println!("b: {}", report.b);
        println!("match: {}", report.matches);
        for note in &report.notes
        {
            println!("  {note}");
        }
    }
    if !report.matches
    {
        return Err(AppError::Tool(format!(
            "experiment records differ ({} difference(s))",
            report.notes.len()
        )));
    }
    return Ok(());
}
