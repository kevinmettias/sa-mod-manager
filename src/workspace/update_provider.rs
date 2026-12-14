use crate::prelude::*;

mod github;
mod nexus;
mod rate_limit_retry;
mod page_version;
mod page_version_scan;
mod page_cache;
mod asset_download;

pub(crate) use self::github::{PrereleaseAllowance, fetch_github_release, fetch_github_release_matching, select_github_asset};
#[cfg(test)]
pub(crate) use self::github::{
    GitHubAsset, GitHubRelease, parse_github_release, parse_github_releases, select_github_release,
};
pub(crate) use self::nexus::{fetch_nexus_mod_metadata, fetch_nexus_release};
use self::nexus::{NEXUS_METADATA_CONNECT_TIMEOUT_SECS, NEXUS_METADATA_TIMEOUT_SECS};
#[cfg(test)]
pub(crate) use self::nexus::{
    parse_nexus_download_link, parse_nexus_files, parse_nexus_mod, parse_nexus_mod_metadata, select_nexus_main_file,
};
#[cfg(test)]
use self::nexus::BYTES_PER_KIB;
use self::rate_limit_retry::{NEXUS_MAX_BACKOFF_SECS, retry_rate_limited};
#[cfg(test)]
use self::rate_limit_retry::throttle_backoff_seconds;
pub(crate) use self::page_version::{PageVersion, fetch_page_version};
pub(crate) use self::page_version_scan::extract_page_version;
pub(crate) use self::page_cache::{read_page_cache, write_page_cache};
pub(crate) use self::asset_download::{DownloadProgress, DownloadRequest, download_asset, download_asset_with_progress};

/// A provider's declared capabilities. The update pipeline and the UI consult
/// this registry instead of hard-coding what each source kind can do, which is
/// the package-lifecycle boundary storefront-style consumers need.
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct ProviderDescriptor
{
    pub(crate) kind: &'static str,
    pub(crate) display: &'static str,
    /// The provider can resolve a direct download URL for an update.
    pub(crate) direct_download: bool,
    /// The provider requires a credential (Credential Manager or environment).
    pub(crate) requires_credential: bool,
    /// The provider uses ETag/Last-Modified conditional requests.
    pub(crate) conditional_get: bool,
    pub(crate) notes: &'static str,
}

const PROVIDERS: &[ProviderDescriptor] = &[
    ProviderDescriptor {
        kind: "manual",
        display: "Manual version",
        direct_download: false,
        requires_credential: false,
        conditional_get: false,
        notes: "User-entered latest version; the archive is supplied locally.",
    },
    ProviderDescriptor {
        kind: "github",
        display: "GitHub releases",
        direct_download: true,
        requires_credential: false,
        conditional_get: false,
        notes: "Release list filtered by tag; asset chosen by pattern.",
    },
    ProviderDescriptor {
        kind: "nexus",
        display: "Nexus Mods",
        direct_download: true,
        requires_credential: true,
        conditional_get: false,
        notes: "API v1 with a Credential Manager key; direct links need Premium.",
    },
    ProviderDescriptor {
        kind: "page",
        display: "Mod page version",
        direct_download: false,
        requires_credential: false,
        conditional_get: true,
        notes: "HTTPS page scan with a version pattern; confidence is marked low.",
    },
];

pub(crate) fn provider_descriptors() -> &'static [ProviderDescriptor]
{
    return PROVIDERS;
}

pub(crate) fn provider_descriptor(kind: &str) -> Option<&'static ProviderDescriptor>
{
    let kind = kind.trim().to_ascii_lowercase();
    return PROVIDERS.iter().find(|provider| provider.kind == kind);
}

#[cfg(test)]
mod tests;
