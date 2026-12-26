//! Whose content categories apply to which game.
//!
//! A package that belongs to a game groups the files of that game, and of no
//! other. Its categories are tried before the ones shared packages add for
//! every game, so it may claim a pattern or a category id they have too: for
//! that game its own meaning holds. Only packages that would speak for the same
//! game can contradict each other.

use super::plugin_scope::belongs_to_a_game;
use super::{
    ContentCategoriesSpec, InfrastructureSpec, LoadedPackage, PackageOutcome, PackageRecord, PackageSet,
};
use crate::model::ContentCategoryRule;
use crate::prelude::*;

impl LoadedPackage
{
    /// The categories this package adds for every game: none when it belongs to
    /// a game, whose files alone it describes.
    pub(crate) fn shared_content_categories(&self) -> Option<&ContentCategoriesSpec>
    {
        return self.content_categories.as_ref().filter(|_| return !belongs_to_a_game(self));
    }
}

impl PackageSet
{
    /// The category rules for the files of the game `package` describes, in the
    /// order a file is tried against them: its own, then the shared ones, and
    /// the fallback after all others. Without a package only the shared ones.
    pub(crate) fn content_category_rules(
        &self,
        package: Option<&LoadedPackage>,
    ) -> Vec<ContentCategoryRule>
    {
        let own = package.and_then(|package| return package.content_categories.as_ref());
        let runtimes = package.and_then(|package| return package.infrastructure.as_ref());
        let shared = self.records().iter().filter_map(|record| {
            return match &record.outcome
            {
                PackageOutcome::Loaded(package) => package.shared_content_categories(),
                _ => None,
            };
        });
        let mut rules: Vec<ContentCategoryRule> =
            own.map(|spec| return spec.rules.clone()).unwrap_or_default();
        for rule in shared.flat_map(|spec| return &spec.rules)
        {
            if !rules.iter().any(|known| return known.id == rule.id)
            {
                rules.push(named_after_runtime(rule.clone(), runtimes));
            }
        }
        // A stable sort: the rules otherwise keep the order above.
        rules.sort_by_key(|rule| return rule.fallback);
        return rules;
    }
}

/// A shared category for the files of a runtime, under the name the game's own
/// package gives that runtime: a shared package cannot know what it is called.
fn named_after_runtime(
    mut rule: ContentCategoryRule,
    runtimes: Option<&InfrastructureSpec>,
) -> ContentCategoryRule
{
    let runtime = runtimes.and_then(|spec| {
        return rule.capabilities.iter().find_map(|capability| return spec.runtime_with(*capability));
    });
    if let Some(runtime) = runtime
        && runtime.name != rule.label
    {
        rule.label = runtime.name.clone();
        rule.short_label = runtime.name.clone();
    }
    return rule;
}

/// Give `resolved` the categories of the games it builds on, behind its own.
/// The categories of shared dependencies apply to it as to every game.
pub(super) fn merge_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let inherited: Vec<ContentCategoryRule> = dependencies
        .iter()
        .filter(|dependency| return belongs_to_a_game(dependency))
        .filter_map(|dependency| return dependency.content_categories.as_ref())
        .flat_map(|spec| return spec.rules.iter().cloned())
        .collect();
    if inherited.is_empty()
    {
        return;
    }
    let spec = resolved.content_categories.get_or_insert_default();
    for rule in inherited
    {
        if !spec.rules.iter().any(|known| return known.id == rule.id)
        {
            spec.rules.push(rule);
        }
    }
}

/// Why packages that add categories for every game contradict each other, by
/// package id.
pub(super) fn shared_clashes(
    records: &BTreeMap<String, PackageRecord>,
) -> BTreeMap<String, Vec<String>>
{
    let shared: Vec<(&String, &ContentCategoriesSpec)> = records
        .iter()
        .filter_map(|(id, record)| {
            return match &record.outcome
            {
                PackageOutcome::Loaded(package) => Some((id, package.shared_content_categories()?)),
                _ => None,
            };
        })
        .collect();
    let mut reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (index, (left_owner, left)) in shared.iter().enumerate()
    {
        for (right_owner, right) in shared.iter().skip(index.saturating_add(1))
        {
            for reason in clashes_between(left, right)
            {
                let reason = format!("{reason} (loaded packages `{left_owner}` and `{right_owner}`)");
                for owner in [left_owner, right_owner]
                {
                    reasons.entry((*owner).clone()).or_default().push(reason.clone());
                }
            }
        }
    }
    return reasons;
}

fn clashes_between(left: &ContentCategoriesSpec, right: &ContentCategoriesSpec) -> Vec<String>
{
    let mut reasons = Vec::new();
    for left_rule in &left.rules
    {
        for right_rule in &right.rules
        {
            if left_rule.id == right_rule.id
            {
                reasons.push(format!(
                    "content category `{}` is claimed by more than one loaded package",
                    left_rule.id
                ));
            }
            if left_rule.fallback && right_rule.fallback
            {
                reasons.push(
                    "fallback category is declared by more than one loaded package".to_string(),
                );
            }
            let right_claims = claims_of(right_rule);
            for (descriptor, value) in claims_of(left_rule)
            {
                if right_claims.contains(&(descriptor, value.clone()))
                {
                    reasons.push(format!(
                        "content category {descriptor} `{value}` is claimed by both `{}` and `{}`",
                        left_rule.id, right_rule.id
                    ));
                }
            }
        }
    }
    return reasons;
}

/// What one category claims for itself among the shared ones.
fn claims_of(rule: &ContentCategoryRule) -> Vec<(&'static str, String)>
{
    let lists: [(&'static str, &[String]); 5] = [
        ("match kind", &rule.match_kinds),
        ("match role", &rule.match_roles),
        ("match any segment role", &rule.match_any_segment_roles),
        ("match extension", &rule.match_extensions),
        ("match folder", &rule.match_folders),
    ];
    let mut claims: Vec<(&'static str, String)> = lists
        .into_iter()
        .flat_map(|(descriptor, values)| {
            return values.iter().map(move |value| return (descriptor, value.clone()));
        })
        .collect();
    claims.extend(
        rule.capabilities.iter().map(|capability| return ("capability", capability.id().to_string())),
    );
    return claims;
}

#[cfg(test)]
mod tests;
