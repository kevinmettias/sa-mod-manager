//! `storefront acquire`: fetch a resolved asset and create a typed import proposal.

use super::{AppError, default_game_root_path, PathBuf, usage_error, parse_nexus_flag, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, acquire_github_package, GithubAcquire, acquire_nexus_package, NexusAcquire, print_json_report};

pub(in crate::cli) fn handle_storefront_acquire_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut github: Option<String> = None;
    let mut nexus: Option<(String, u64)> = None;
    let mut asset_name: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut as_id: Option<String> = None;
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
            "--as-id" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--as-id requires a mod id"));
                };
                as_id = Some(value);
            }
            "--github" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--github requires owner/repo"));
                };
                github = Some(value);
            }
            "--nexus" => nexus = Some(parse_nexus_flag(&mut iter)?),
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let output = output.ok_or_else(|| {
        usage_error("storefront acquire needs --output <file>")
    })?;
    let report = match (github, nexus)
    {
        (Some(repository), None) =>
        {
            let (owner, repo) = repository.split_once('/').ok_or_else(|| {
                usage_error("--github needs owner/repo")
            })?;
            acquire_github_package(GithubAcquire {
                game_root: &game_root,
                owner,
                repo,
                asset_name: asset_name.as_deref(),
                output: &output,
                as_id: as_id.as_deref(),
            })?
        }
        (None, Some((domain, id))) =>
        {
            if asset_name.is_some()
            {
                return Err(usage_error(
                    "Nexus acquire selects the main file; --asset is not used",
                ));
            }
            acquire_nexus_package(NexusAcquire {
                game_root: &game_root,
                domain: &domain,
                mod_id: id,
                output: &output,
                as_id: as_id.as_deref(),
            })?
        }
        _ =>
        {
            return Err(usage_error(
                "storefront acquire needs exactly one of --github owner/repo or --nexus domain mod-id",
            ));
        }
    };
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "downloaded {} ({} bytes, {})",
        report.fetch.asset, report.fetch.bytes, report.fetch.sha256
    );
    println!("import proposal: {}", report.operation);
    println!("record: {}", report.record);
    if let Some(digest) = &report.authorization_digest
    {
        println!("authorization digest: {digest}");
    }
    println!(
        "authorize with `operation authorize {} --digest <digest>`, then `import \"{}\" --operation {}`",
        report.operation, report.fetch.output, report.operation
    );
    return Ok(());
}
