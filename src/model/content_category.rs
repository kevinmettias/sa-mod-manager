//! Open content categories a package declares for grouping materialized files.

use crate::prelude::*;
use std::borrow::Cow;
use std::fmt;

/// An open content category id defined by loaded package `categories.toml`
/// data. The host renders its label, description and viewer kind from that
/// data rather than naming a game family in core.
/// open-identity: ContentCategory
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub(crate) struct ContentCategory(Cow<'static, str>);

impl ContentCategory
{
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const ModLoader: Self = Self(Cow::Borrowed("modloader"));
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const Cleo: Self = Self(Cow::Borrowed("cleo"));
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const Asi: Self = Self(Cow::Borrowed("asi"));
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const Text: Self = Self(Cow::Borrowed("text"));
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const Data: Self = Self(Cow::Borrowed("data"));

    pub(crate) fn parse(text: &str) -> Result<Self, String>
    {
        let trimmed = text.trim();
        super::identifiers::validate_identifier("content category id", trimmed)?;
        return Ok(Self(Cow::Owned(trimmed.to_string())));
    }

    pub(crate) fn from_str(value: &str) -> Option<Self>
    {
        let category = Self::parse(value).ok()?;
        return crate::settings::content_category_rule(&category).map(|_| category);
    }

    pub(crate) fn as_str(&self) -> &str
    {
        return &self.0;
    }

    pub(crate) fn id(&self) -> &str
    {
        return &self.0;
    }

    pub(crate) fn key(&self) -> String
    {
        return self.0.to_string();
    }

    /// Every declared category in package data order.
    pub(crate) fn all() -> Vec<ContentCategory>
    {
        let rules = crate::settings::content_category_rules();
        if rules.is_empty()
        {
            return Self::parse("other").into_iter().collect();
        }
        return rules.iter().map(|rule| return rule.id.clone()).collect();
    }

    fn rule(&self) -> Option<&'static ContentCategoryRule>
    {
        return crate::settings::content_category_rule(self);
    }

    pub(crate) fn label(&self) -> String
    {
        return self
            .rule()
            .map(|rule| return rule.label.clone())
            .unwrap_or_else(|| return self.0.to_string());
    }

    pub(crate) fn short_label(&self) -> String
    {
        return self
            .rule()
            .map(|rule| return rule.short_label.clone())
            .unwrap_or_else(|| return self.0.to_string());
    }

    pub(crate) fn description(&self) -> String
    {
        return self
            .rule()
            .map(|rule| return rule.description.clone())
            .unwrap_or_default();
    }

    pub(crate) fn viewer(&self) -> ContentViewerKind
    {
        return self
            .rule()
            .map(|rule| return rule.viewer)
            .unwrap_or(ContentViewerKind::Grouped);
    }

    pub(crate) fn groups_by_loader_folder(&self) -> bool
    {
        return self.viewer() == ContentViewerKind::LoaderFolders;
    }

    pub(crate) fn fallback() -> Self
    {
        let rules = crate::settings::content_category_rules();
        if let Some(rule) = rules.iter().find(|rule| return rule.fallback)
        {
            return rule.id.clone();
        }
        if let Some(rule) = rules.first()
        {
            return rule.id.clone();
        }
        return Self(Cow::Borrowed("other"));
    }

    // multi-match-resolution: content category viewer lookup
    pub(crate) fn for_viewer(viewer: ContentViewerKind) -> Option<Self>
    {
        let mut found: Option<Self> = None;
        for rule in crate::settings::content_category_rules()
        {
            if rule.viewer != viewer
            {
                continue;
            }
            let ambiguous = found.is_some() && viewer != ContentViewerKind::Grouped;
            if ambiguous
            {
                return None;
            }
            if found.is_none()
            {
                found = Some(rule.id.clone());
            }
        }
        return found;
    }

    /// The package-declared label for a viewer kind, or a generic fallback.
    pub(crate) fn viewer_label(viewer: ContentViewerKind, fallback: &str) -> String
    {
        return Self::for_viewer(viewer)
            .map(|category| return category.label())
            .unwrap_or_else(|| return fallback.to_string());
    }

    /// The category whose package data matches an install-root kind alone.
    // multi-match-resolution: content category kind lookup
    pub(crate) fn matching_kind(kind: &str) -> Option<Self>
    {
        let lower = kind.trim().to_ascii_lowercase();
        let mut found: Option<Self> = None;
        for rule in crate::settings::content_category_rules()
        {
            if !rule.match_kinds.iter().any(|candidate| return candidate == &lower)
            {
                continue;
            }
            let ambiguous = found.is_some();
            if ambiguous
            {
                return None;
            }
            found = Some(rule.id.clone());
        }
        return found;
    }
}

impl fmt::Display for ContentCategory
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.0.as_ref());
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
    pub(crate) viewer: ContentViewerKind,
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
