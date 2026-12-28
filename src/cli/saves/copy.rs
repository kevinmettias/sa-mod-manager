//! `saves copy`: reproduce state by copying whole blocks or named-field prefixes from one save into a derived copy of another.

use crate::prelude::{AppError, CopyRequest, PathBuf, SaveCodec, plan_copy};
use super::checked_writing::{WriteChecks, print_findings};
use super::fields::refuse_layout_save;
use super::{GAME_FLAG, game_flag_value, usage_error, print_json_report};

pub(super) fn handle_save_copy_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut positional: Vec<PathBuf> = Vec::new();
    let mut game: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut blocks: Vec<usize> = Vec::new();
    let mut prefixes: Vec<String> = Vec::new();
    let mut json = false;
    let mut checks = WriteChecks::default();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        if checks.take(&argument, &mut iter)?
        {
            continue;
        }
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => game = Some(game_flag_value(iter.next())?),
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves copy --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--block" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves copy --block requires a block number"));
                };
                let number = value.parse::<usize>().map_err(|err| {
                    usage_error(&format!("saves copy --block requires a number: {err}"))
                })?;
                blocks.push(number);
            }
            "--address" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves copy --address requires a prefix"));
                };
                prefixes.push(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(PathBuf::from(other)),
        }
    }
    if positional.len() != 2
    {
        return Err(usage_error("saves copy needs a source save and a target save"));
    }
    let output = output.ok_or_else(|| usage_error("saves copy needs --output <new>"))?;
    let (source, target) = match positional.as_slice()
    {
        [source, target] => (source.clone(), target.clone()),
        _ => return Err(usage_error("saves copy needs a source save and a target save")),
    };
    refuse_layout_save("copy", &source, game.as_deref())?;
    let codec = SaveCodec::for_both_saves(&source, &target, game.as_deref())?;
    let request = CopyRequest { source: &source, target: &target, output: &output, blocks: &blocks, prefixes: &prefixes };
    let plan = plan_copy(&codec, &request)?;
    if checks.is_dry_run
    {
        if json
        {
            let copied = serde_json::json!({ "dry_run": true, "copied": plan.copied, "findings": plan.findings, "notes": plan.notes });
            return print_json_report(&copied);
        }
        println!("dry run, nothing is written: {}", target.display());
        plan.copied.iter().for_each(|item| println!("  would copy {item}"));
        print_findings(&plan.findings);
        plan.notes.iter().for_each(|note| println!("  note: {note}"));
        return Ok(());
    }
    checks.require(&plan.findings)?;
    let report = plan.write(&request, &checks.consent())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("target: {} ({})", report.target, report.target_sha256);
    println!("output: {} ({})", report.output, report.output_sha256);
    for item in &report.copied
    {
        println!("  copied {item}");
    }
    print_findings(&report.findings);
    for note in &report.notes
    {
        println!("  note: {note}");
    }
    println!("checksum: {}", if report.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}
