//! Import tunables: readme-confidence thresholds, hosted-metadata enrichment and the Mod Loader folder name.

use super::{settings, DEFAULT_README_AUTO_CONFIDENCE, DEFAULT_README_REVIEW_CONFIDENCE};

/// Confidence at/above which a readme copy is applied automatically on import.
pub(crate) fn readme_auto_confidence() -> f32
{
    return settings().readme_auto_confidence;
}

/// Confidence at/above which a readme instruction is shown for human review.
pub(crate) fn readme_review_confidence() -> f32
{
    return settings().readme_review_confidence;
}

/// Whether an import should enrich a confirmed hosted source with its name,
/// description and picture. `SA_MOD_MANAGER_NO_METADATA_FETCH=1` disables it
/// for tests and offline use.
pub(crate) fn is_hosted_metadata_on_import() -> bool
{
    return settings().hosted_metadata_on_import
        && std::env::var_os("SA_MOD_MANAGER_NO_METADATA_FETCH").is_none();
}

/// The pair of readme-confidence thresholds, resolved together so plan-building
/// and UI classification can be driven by explicit values. This gives callers an
/// injection seam: production resolves `from_settings`, while tests pass explicit
/// thresholds and stay independent of the machine's config file.
#[derive(Clone, Copy)]
pub(crate) struct ReadmeThresholds
{
    pub(crate) auto: f32,
    pub(crate) review: f32,
}

impl ReadmeThresholds
{
    pub(crate) fn from_settings() -> Self
    {
        return Self {
            auto: readme_auto_confidence(),
            review: readme_review_confidence(),
        };
    }
}

impl Default for ReadmeThresholds
{
    fn default() -> Self
    {
        return Self {
            auto: DEFAULT_README_AUTO_CONFIDENCE,
            review: DEFAULT_README_REVIEW_CONFIDENCE,
        };
    }
}

/// The Mod Loader folder name for a mod: `<order-prefix>_<package-id>`.
pub(crate) fn modloader_folder_name(package_id: &str) -> String
{
    return format!("{}_{package_id}", settings().modloader_order_prefix);
}
