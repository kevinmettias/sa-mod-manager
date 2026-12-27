//! `storefront fetch`: download a resolved asset, verifying its size and hash when available.

use super::{AppError, PathBuf, usage_error, parse_nexus_flag, fetch_github_asset, fetch_nexus_asset, print_json_report};

pub(in crate::cli) fn handle_storefront_fetch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut github: Option<String> = None;
    let mut nexus: Option<(String, u64)> = None;
    let mut asset_name: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--asset" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--asset requires a name"));
                };
                asset_name = Some(value);
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--github" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--github requires owner/repo"));
                };
                github = Some(value);
            }
            "--nexus" => nexus = Some(parse_nexus_flag(&mut iter)?),
            other =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let output = output.ok_or_else(|| {
        usage_error("storefront fetch needs --output <file>")
    })?;
    let report = match (github, nexus)
    {
        (Some(repository), None) =>
        {
            let (owner, repo) = repository.split_once('/').ok_or_else(|| {
                usage_error("--github needs owner/repo")
            })?;
            fetch_github_asset(owner, repo, asset_name.as_deref(), &output)?
        }
        (None, Some((domain, id))) =>
        {
            if asset_name.is_some()
            {
                return Err(usage_error(
                    "Nexus fetch selects the main file; --asset is not used",
                ));
            }
            fetch_nexus_asset(&domain, id, &output)?
        }
        _ =>
        {
            return Err(usage_error(
                "storefront fetch needs exactly one of --github owner/repo or --nexus domain mod-id",
            ));
        }
    };
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "downloaded {} from {} to {} ({} bytes, {}{})",
        report.asset,
        report.provider,
        report.output,
        report.bytes,
        report.sha256,
        report
            .verified
            .map(|verified| if verified { ", verified" } else { "" })
            .unwrap_or_default()
    );
    println!("review and import it through the normal package path");
    return Ok(());
}
