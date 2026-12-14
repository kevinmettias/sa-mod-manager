//! Resolving a GitHub repository or Nexus mod to the release assets it offers.

use super::{Serialize, AppError};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontAsset
{
    pub(crate) name: String,
    pub(crate) url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontResolution
{
    pub(crate) provider: String,
    pub(crate) name: String,
    pub(crate) version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) page_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) download_url: Option<String>,
    /// The provider requires a page handoff (for example a free Nexus account).
    pub(crate) manual: bool,
    pub(crate) assets: Vec<StorefrontAsset>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

/// Resolve a GitHub repository to its latest release assets. This is still an
/// external candidate: a selected asset must be downloaded, reviewed and
/// imported through the normal analysis path.
pub(crate) fn resolve_github_package(
    owner: &str,
    repo: &str,
) -> Result<StorefrontResolution, AppError>
{
    let release = super::super::update_provider::fetch_github_release(owner, repo)?;
    let page_url = release
        .page_url
        .clone()
        .or_else(|| Some(format!("https://github.com/{owner}/{repo}/releases")));
    let assets = release
        .assets
        .iter()
        .map(|asset| StorefrontAsset {
            name: asset.name.clone(),
            url: asset.url.clone(),
            size: asset.size,
            sha256: asset.sha256.clone(),
        })
        .collect::<Vec<_>>();
    return Ok(StorefrontResolution {
        provider: "github".to_string(),
        name: release
            .name
            .clone()
            .unwrap_or_else(|| format!("{owner}/{repo}")),
        version: release.tag,
        page_url,
        download_url: None,
        manual: false,
        assets,
        notes: if release.prerelease
        {
            vec!["latest release is marked prerelease".to_string()]
        }
        else
        {
            Vec::new()
        },
    });
}

/// Resolve a Nexus mod to its main file. Free accounts yield `manual = true`
/// and no download URL; the user opens the page and imports the archive.
pub(crate) fn resolve_nexus_package(
    domain: &str,
    mod_id: u64,
) -> Result<StorefrontResolution, AppError>
{
    let Some(api_key) = super::super::credentials::nexus_api_key().value
    else
    {
        return Err(AppError::Usage(
            "Nexus resolution needs an API key; store one with `config nexus-key set` or the environment".to_string(),
        ));
    };
    let release = super::super::update_provider::fetch_nexus_release(domain, mod_id, &api_key)?;
    let assets = release
        .file
        .as_ref()
        .map(|file| {
            vec![StorefrontAsset {
                name: file.name.clone(),
                url: format!(
                    "https://www.nexusmods.com/{domain}/mods/{mod_id}?tab=files&file_id={}",
                    file.file_id
                ),
                size: file.size,
                sha256: None,
            }]
        })
        .unwrap_or_default();
    let mut notes = Vec::new();
    if release.manual
    {
        notes.push(
            "the account has no direct download link; open the page and import the archive"
                .to_string(),
        );
    }
    return Ok(StorefrontResolution {
        provider: "nexus".to_string(),
        name: release
            .name
            .clone()
            .unwrap_or_else(|| format!("{domain}/{mod_id}")),
        version: release.version,
        page_url: Some(release.page_url),
        download_url: release.download_url,
        manual: release.manual,
        assets,
        notes,
    });
}
