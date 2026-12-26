//! Open content categories a package declares for grouping materialized files.

use crate::model::RuntimeCapability;
use crate::prelude::*;
use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

mod viewer;

pub(crate) use self::viewer::{
    CompanionFiles, ContentViewer, DEFAULT_VIEWER_ID, ViewerBadge, ViewerColumn, ViewerColumnKind,
    ViewerGrouping, ViewerSection, validate_viewer_id,
};

/// An open content category id defined by loaded package `categories.toml`
/// data. The host renders its label, description and viewer from that
/// data rather than naming a game family in core.
///
/// Two games may use one id for different things, so a category taken from the
/// categories of a game (`planning::ContentCategories`) carries the rule it
/// stands for there. A bare id has the meaning shared packages give it. Either
/// way the id alone says whether two categories are the same one.
/// open-identity: ContentCategory
#[derive(Clone)]
pub(crate) struct ContentCategory
{
    id: Cow<'static, str>,
    rule: Option<Arc<ContentCategoryRule>>,
}

impl ContentCategory
{
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const ModLoader: Self = Self::named("modloader");
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const Cleo: Self = Self::named("cleo");
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const Asi: Self = Self::named("asi");
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const Text: Self = Self::named("text");
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const Data: Self = Self::named("data");

    const fn named(id: &'static str) -> Self
    {
        return Self { id: Cow::Borrowed(id), rule: None };
    }

    pub(crate) fn parse(text: &str) -> Result<Self, String>
    {
        let trimmed = text.trim();
        super::identifiers::validate_identifier("content category id", trimmed)?;
        return Ok(Self { id: Cow::Owned(trimmed.to_string()), rule: None });
    }

    pub(crate) fn from_str(value: &str) -> Option<Self>
    {
        let category = Self::parse(value).ok()?;
        return crate::settings::content_category_rule(&category).map(|_| category);
    }

    /// The category `rule` declares, with that meaning.
    pub(crate) fn of_rule(rule: &Arc<ContentCategoryRule>) -> Self
    {
        return Self { id: rule.id.id.clone(), rule: Some(Arc::clone(rule)) };
    }

    /// The category of a file no rule takes, where no package declares a
    /// fallback.
    pub(crate) fn uncategorized() -> Self
    {
        return Self::named("other");
    }

    pub(crate) fn as_str(&self) -> &str
    {
        return &self.id;
    }

    pub(crate) fn id(&self) -> &str
    {
        return &self.id;
    }

    pub(crate) fn key(&self) -> String
    {
        return self.id.to_string();
    }

    fn rule(&self) -> Option<&ContentCategoryRule>
    {
        return self.rule.as_deref().or_else(|| return crate::settings::content_category_rule(self));
    }

    pub(crate) fn label(&self) -> String
    {
        return self
            .rule()
            .map(|rule| return rule.label.clone())
            .unwrap_or_else(|| return self.id.to_string());
    }

    pub(crate) fn short_label(&self) -> String
    {
        return self
            .rule()
            .map(|rule| return rule.short_label.clone())
            .unwrap_or_else(|| return self.id.to_string());
    }

    pub(crate) fn description(&self) -> String
    {
        return self
            .rule()
            .map(|rule| return rule.description.clone())
            .unwrap_or_default();
    }

    /// How the category's files are shown.
    pub(crate) fn viewer(&self) -> ContentViewer
    {
        return self
            .rule()
            .map_or_else(ContentViewer::grouped, |rule| return rule.viewer.clone());
    }

    /// The runtime mechanisms the category's files take part in.
    pub(crate) fn capabilities(&self) -> Vec<RuntimeCapability>
    {
        return self.rule().map(|rule| return rule.capabilities.clone()).unwrap_or_default();
    }
}

impl PartialEq for ContentCategory
{
    fn eq(&self, other: &Self) -> bool
    {
        return self.id == other.id;
    }
}

impl Eq for ContentCategory {}

impl PartialOrd for ContentCategory
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering>
    {
        return Some(self.cmp(other));
    }
}

impl Ord for ContentCategory
{
    fn cmp(&self, other: &Self) -> Ordering
    {
        return self.id.cmp(&other.id);
    }
}

impl Hash for ContentCategory
{
    fn hash<Hashed: Hasher>(&self, state: &mut Hashed)
    {
        self.id.hash(state);
    }
}

impl Serialize for ContentCategory
{
    fn serialize<Target: serde::Serializer>(&self, serializer: Target) -> Result<Target::Ok, Target::Error>
    {
        return serializer.serialize_str(&self.id);
    }
}

/// Reports print a category this way, so it shows the id and nothing else.
impl fmt::Debug for ContentCategory
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.debug_tuple("ContentCategory").field(&self.id).finish();
    }
}

impl fmt::Display for ContentCategory
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(&self.id);
    }
}

/// One content category declaration from a package's `categories.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ContentCategoryRule
{
    pub(crate) id: ContentCategory,
    pub(crate) label: String,
    pub(crate) short_label: String,
    pub(crate) description: String,
    pub(crate) viewer: ContentViewer,
    /// The runtime mechanisms the category's files take part in, which bring
    /// their own panels above the viewer. One category owns each.
    pub(crate) capabilities: Vec<RuntimeCapability>,
    pub(crate) match_kinds: Vec<String>,
    pub(crate) match_roles: Vec<String>,
    pub(crate) match_any_segment_roles: Vec<String>,
    pub(crate) match_extensions: Vec<String>,
    pub(crate) match_folders: Vec<String>,
    pub(crate) fallback: bool,
}

impl ContentCategoryRule
{
    pub(crate) fn matches(&self, kind_lower: &str, target_lower: &str) -> bool
    {
        if self.fallback
        {
            return true;
        }
        if self.match_kinds.iter().any(|kind| return kind == kind_lower)
        {
            return true;
        }
        if self.match_any_segment_roles.iter().any(|role| {
            return target_lower
                .split('/')
                .any(|segment| return crate::parsing::component_rule_matches_role(segment, role));
        })
        {
            return true;
        }
        if self.match_roles.iter().any(|role| {
            return crate::parsing::component_rule_matches_role(target_lower, role);
        })
        {
            return true;
        }
        if self.match_extensions.iter().any(|extension| {
            let extension = extension.trim_start_matches('.').to_ascii_lowercase();
            return !extension.is_empty() && target_lower.ends_with(&format!(".{extension}"));
        })
        {
            return true;
        }
        if self.match_folders.iter().any(|folder| {
            return target_lower
                .split('/')
                .any(|segment| return segment.eq_ignore_ascii_case(folder));
        })
        {
            return true;
        }
        return false;
    }
}
