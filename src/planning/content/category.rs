//! Content category classification driven by loaded package `categories.toml` data.

pub(crate) use crate::model::ContentCategory;

/// Sort a materialized file into a viewer bucket. The install root's `kind`
/// and the target path are matched against the loaded package category rules
/// in declaration order.
pub(super) struct ContentCategoryTarget<'a>
{
    pub(super) kind: &'a str,
    pub(super) target_lower: &'a str,
}

pub(super) fn categorize_content_target(target: ContentCategoryTarget<'_>) -> ContentCategory
{
    let kind = target.kind.trim().to_ascii_lowercase();
    let lower = target.target_lower.to_ascii_lowercase();
    for rule in crate::settings::content_category_rules()
    {
        if rule.matches(&kind, &lower)
        {
            return rule.id.clone();
        }
    }
    return ContentCategory::fallback();
}

pub(super) fn categorize_by_path(lower: &str) -> ContentCategory
{
    let lower = lower.to_ascii_lowercase();
    for rule in crate::settings::content_category_rules()
    {
        if !rule.fallback && rule.matches("", &lower)
        {
            return rule.id.clone();
        }
    }
    return ContentCategory::fallback();
}
