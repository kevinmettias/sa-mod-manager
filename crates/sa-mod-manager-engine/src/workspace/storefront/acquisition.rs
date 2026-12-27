//! Fetching a release asset and turning it straight into a typed import proposal.

use super::{Serialize, StorefrontFetchReport, AppError, fetch_github_asset, Path, fetch_nexus_asset};

#[derive(Clone, Debug, Serialize)]
pub struct StorefrontAcquireReport
{
    pub fetch: StorefrontFetchReport,
    pub operation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authorization_digest: Option<String>,
    pub record: String,
}

pub fn acquire_github_package(
    request: GithubAcquire<'_>,
) -> Result<StorefrontAcquireReport, AppError>
{
    let GithubAcquire {
        game_root,
        owner,
        repo,
        asset_name,
        output,
        as_id,
    } = request;
    let fetch = fetch_github_asset(owner, repo, asset_name, output)?;
    return proposal_for_fetched(game_root, fetch, as_id);
}

/// Fetch a GitHub asset and immediately create a typed import proposal. The
/// download is still unverified as a package until import analysis runs; the
/// proposal records that analysis and requires explicit authorization.
/// A GitHub asset to fetch and propose as an import.
pub struct GithubAcquire<'a>
{
    pub game_root: &'a Path,
    pub owner: &'a str,
    pub repo: &'a str,
    pub asset_name: Option<&'a str>,
    pub output: &'a Path,
    pub as_id: Option<&'a str>,
}

pub fn acquire_nexus_package(
    request: NexusAcquire<'_>,
) -> Result<StorefrontAcquireReport, AppError>
{
    let NexusAcquire {
        game_root,
        domain,
        mod_id,
        output,
        as_id,
    } = request;
    let fetch = fetch_nexus_asset(domain, mod_id, output)?;
    return proposal_for_fetched(game_root, fetch, as_id);
}

/// Fetch a Nexus main file and immediately create a typed import proposal.
/// A Nexus main file to fetch and propose as an import.
pub struct NexusAcquire<'a>
{
    pub game_root: &'a Path,
    pub domain: &'a str,
    pub mod_id: u64,
    pub output: &'a Path,
    pub as_id: Option<&'a str>,
}

pub(super) fn proposal_for_fetched(
    game_root: &Path,
    fetch: StorefrontFetchReport,
    as_id: Option<&str>,
) -> Result<StorefrontAcquireReport, AppError>
{
    let report = super::super::operation::propose_import_operation(
        game_root,
        Path::new(&fetch.output),
        as_id,
        super::super::import::OptionSelection::DeclaredOnly,
    )?;
    let authorization_digest = report
        .operation
        .proposal
        .as_ref()
        .map(|proposal| proposal.authorization_digest.clone());
    return Ok(StorefrontAcquireReport {
        fetch,
        operation: report.operation.id,
        authorization_digest,
        record: report.path,
    });
}
