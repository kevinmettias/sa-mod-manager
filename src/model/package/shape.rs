// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;
use std::borrow::Cow;
use std::fmt;

/// An open package-shape id declared by a loaded package's `shapes.toml`.
/// A shape's review gate and wrapper-stripping behavior come from that data,
/// so an external game can declare its own archive or layout shape without
/// editing the host.
/// open-identity: PackageShape
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub(crate) struct PackageShape(Cow<'static, str>);

impl PackageShape
{
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const CleoPackage: Self = Self(Cow::Borrowed("cleo-package"));
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const WrapperFolder: Self = Self(Cow::Borrowed("wrapper-folder"));
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const Mixed: Self = Self(Cow::Borrowed("mixed"));
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const ModLoaderArchiveRoot: Self = Self(Cow::Borrowed("modloader-archive-root"));
    #[cfg(test)]
    #[allow(non_upper_case_globals)]
    pub(crate) const ImgPack: Self = Self(Cow::Borrowed("img-pack"));

    pub(crate) fn parse(value: &str) -> Result<Self, String>
    {
        let trimmed = value.trim();
        super::super::identifiers::validate_identifier("package shape id", trimmed)?;
        return Ok(Self(Cow::Owned(trimmed.to_string())));
    }

    /// Parse a persisted shape string; a shape not declared by any loaded
    /// package returns `None` so a typo or an unknown persisted value cannot
    /// silently gate or un-gate a package.
    pub(crate) fn from_str(value: &str) -> Option<Self>
    {
        let shape = Self::parse(value).ok()?;
        return crate::settings::package_shape_rule(&shape).map(|_| shape);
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

    fn rule(&self) -> Option<&'static PackageShapeRule>
    {
        return crate::settings::package_shape_rule(self);
    }

    pub(crate) fn label(&self) -> String
    {
        return self
            .rule()
            .map(|rule| return rule.label.clone())
            .filter(|label| return !label.is_empty())
            .unwrap_or_else(|| return self.0.to_string());
    }

    /// Whether package data marks packages of this shape for explicit review
    /// before a run.
    pub(crate) fn is_review_required(&self) -> bool
    {
        return self.rule().is_some_and(|rule| return rule.review_required);
    }

    /// Whether a package of this shape wraps a game tree under one folder the
    /// planner should strip.
    pub(crate) fn strips_wrapper_source(&self) -> bool
    {
        return self.rule().is_some_and(|rule| return rule.strips_wrapper_source);
    }

    // multi-match-resolution: package shape fallback lookup
    pub(crate) fn fallback() -> Option<Self>
    {
        let rules = crate::settings::package_shape_rules();
        let mut found: Option<Self> = None;
        for rule in rules
        {
            if rule.kind != PackageShapeRuleKind::Fallback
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
        return found.or_else(|| rules.last().map(|rule| return rule.id.clone()));
    }
}

impl fmt::Display for PackageShape
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(self.0.as_ref());
    }
}

impl<'de> serde::Deserialize<'de> for PackageShape
{
    fn deserialize<Deserializer>(deserializer: Deserializer) -> Result<Self, Deserializer::Error>
    where
        Deserializer: serde::Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        return Self::from_str(&value).ok_or_else(|| {
            return serde::de::Error::custom(format!("unknown package shape `{value}`"));
        });
    }
}

/// One package-shape rule from a package's `shapes.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackageShapeRule
{
    pub(crate) id: PackageShape,
    pub(crate) label: String,
    pub(crate) kind: PackageShapeRuleKind,
    pub(crate) review_required: bool,
    pub(crate) strips_wrapper_source: bool,
    pub(crate) role: Option<String>,
    pub(crate) extensions: Vec<String>,
    pub(crate) folders: Vec<String>,
    pub(crate) installer_extensions: Vec<String>,
}

/// Classify package entries by the shape rules of one game, in their order.
/// Unmatched entries take the declared fallback shape, or `None` when no
/// package supplies shape rules.
pub(crate) fn classify_package_shape(
    entries: &[PackageEntry],
    rules: &[PackageShapeRule],
) -> PackageShape
{
    let content_extensions = content_extensions();
    return classify_package_shape_with(entries, rules, &content_extensions);
}

/// Classify package entries with an explicit shape-rule set and content
/// vocabulary, for package-data tests and callers resolving a specific package
/// registry.
pub(crate) fn classify_package_shape_with(
    entries: &[PackageEntry],
    rules: &[PackageShapeRule],
    content_extensions: &BTreeSet<String>,
) -> PackageShape
{
    if rules.is_empty()
    {
        return default_shape();
    }
    let mut installer = false;
    let mut content = false;
    let mut top_level: BTreeSet<String> = BTreeSet::new();
    for entry in entries.iter().filter(|entry| return !entry.is_dir)
    {
        let normalized = entry.path.replace('\\', "/");
        let first = normalized.split('/').next().unwrap_or("").to_ascii_lowercase();
        top_level.insert(first);
        let extension = Path::new(&normalized)
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        installer |= rules.iter().any(|rule| {
            return rule.installer_extensions.iter().any(|known| {
                return known.eq_ignore_ascii_case(&extension);
            });
        });
        content |= content_extensions.contains(&extension);
    }
    for rule in rules
    {
        let matched = match rule.kind
        {
            PackageShapeRuleKind::InstallerWithoutContent => installer && !content,
            PackageShapeRuleKind::TopFolderRole =>
            {
                rule.role.as_deref().is_some_and(|role| {
                    return top_level.iter().any(|folder| {
                        return crate::parsing::component_rule_matches_role(folder, role);
                    });
                })
            }
            PackageShapeRuleKind::RootRole =>
            {
                rule.role.as_deref().is_some_and(|role| {
                    return entries.iter().filter(|entry| return !entry.is_dir).any(|entry| {
                        let normalized = entry.path.replace('\\', "/");
                        return !normalized.contains('/')
                            && crate::parsing::component_rule_matches_role(
                                &normalized.to_ascii_lowercase(),
                                role,
                            );
                    });
                })
            }
            PackageShapeRuleKind::AnyExtension =>
            {
                return_extension_match(entries, &rule.extensions)
            }
            PackageShapeRuleKind::TopFolderAny => rule
                .folders
                .iter()
                .any(|folder| return top_level.contains(&folder.to_ascii_lowercase())),
            PackageShapeRuleKind::SingleTopFolder => top_level.len() == 1,
            PackageShapeRuleKind::Fallback => true,
        };
        if matched
        {
            return rule.id.clone();
        }
    }
    return PackageShape::fallback().unwrap_or_else(default_shape);
}

fn default_shape() -> PackageShape
{
    return PackageShape::parse("mixed").unwrap_or_else(|_| return PackageShape::parse("other").expect("fallback shape id"));
}

fn return_extension_match(entries: &[PackageEntry], extensions: &[String]) -> bool
{
    return entries.iter().any(|entry| {
        let lower = entry.path.to_ascii_lowercase();
        return extensions.iter().any(|extension| {
            let extension = extension.trim_start_matches('.').to_ascii_lowercase();
            return !extension.is_empty() && lower.ends_with(&format!(".{extension}"));
        });
    });
}

fn content_extensions() -> BTreeSet<String>
{
    let mut extensions: BTreeSet<String> = crate::settings::package_shape_content_extensions()
        .iter()
        .map(|extension| return extension.trim_start_matches('.').to_ascii_lowercase())
        .collect();
    for rule in crate::settings::component_rules()
    {
        for suffix in &rule.suffixes
        {
            let suffix = suffix.trim_start_matches('.').to_ascii_lowercase();
            if let Some(extension) = suffix.rsplit('.').next().filter(|extension| return !extension.is_empty())
            {
                extensions.insert(extension.to_string());
            }
        }
    }
    return extensions;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn fixture_entry(path: &str) -> PackageEntry
    {
        return PackageEntry {
            path: path.to_string(),
            size: 0,
            is_dir: false,
        };
    }

    fn shape(id: &str) -> PackageShape
    {
        return PackageShape::from_str(id).expect("bundled shape rule is declared");
    }

    fn classify(entries: &[PackageEntry]) -> PackageShape
    {
        return classify_package_shape(entries, crate::settings::package_shape_rules());
    }

    #[test]
    fn classifies_observed_package_shapes()
    {
        assert_eq!(
            classify(&[fixture_entry("modloader/Mod/a.dff")]),
            shape("modloader-archive-root")
        );
        assert_eq!(
            classify(&[fixture_entry("CLEO/script.cs")]),
            shape("cleo-package")
        );
        assert_eq!(
            classify(&[fixture_entry("plugin.asi"), fixture_entry("plugin.ini")]),
            shape("root-asi")
        );
        assert_eq!(
            classify(&[fixture_entry("models/player.img")]),
            shape("img-pack")
        );
        assert_eq!(
            classify(&[fixture_entry("update/update.rpf")]),
            shape("img-pack")
        );
        assert_eq!(
            classify(&[fixture_entry("packfiles/pc/customize.vpp_pc")]),
            shape("img-pack")
        );
        assert_eq!(
            classify(&[fixture_entry("data/handling.cfg")]),
            shape("direct-game-tree")
        );
        assert_eq!(
            classify(&[fixture_entry("Wrapper/readme.txt")]),
            shape("wrapper-folder")
        );
        assert_eq!(
            classify(&[fixture_entry("setup.exe"), fixture_entry("setup.mmrc")]),
            shape("installer-payload")
        );
        assert!(shape("installer-payload").is_review_required());
        assert!(!shape("modloader-archive-root").is_review_required());
        assert!(shape("wrapper-folder").strips_wrapper_source());
    }
}
