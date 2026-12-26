//! Values the host builds from a whole loaded package set, each at most once
//! per set. They live with the set, so a reloaded set never answers from the
//! packages it replaced.

use super::{
    LoadedPackage, PackageCatalogs, PackageOutcome, PackageSet, RuntimeStepSpec, SourceHintSpec,
};
use std::sync::OnceLock;

mod vocabulary;

use self::vocabulary::PackageVocabulary;

/// The lazily built values of one loaded package set.
#[derive(Debug, Default)]
pub(super) struct HostValues
{
    catalogs: OnceLock<PackageCatalogs>,
    runtime_names: OnceLock<RuntimeNames>,
    merge_rules: OnceLock<ResourceMergeRules>,
    shared_readme: OnceLock<SharedReadmeVocabulary>,
    vocabulary: OnceLock<&'static PackageVocabulary>,
}

/// Lowercased executable and loader file names from the loaded packages'
/// `discovery` capabilities.
#[derive(Debug, Default)]
pub(crate) struct RuntimeNames
{
    pub(crate) executables: Vec<String>,
    pub(crate) loaders: Vec<String>,
}

/// Which resource files loaded packages merge by record and which loader data
/// files are only overridden, from the `compatibility` capabilities.
#[derive(Debug, Default)]
pub(crate) struct ResourceMergeRules
{
    pub(crate) mergeable_files: Vec<String>,
    pub(crate) mergeable_suffixes: Vec<String>,
    pub(crate) override_only_loader_data: Vec<String>,
}

/// Readme vocabulary the loaded non-game packages declare, for a folder no
/// game package resolves.
#[derive(Debug, Default)]
pub(crate) struct SharedReadmeVocabulary
{
    pub(crate) runtime_steps: Vec<RuntimeStepSpec>,
    pub(crate) source_hints: Vec<SourceHintSpec>,
}

impl PackageSet
{
    pub(crate) fn catalogs(&self) -> &PackageCatalogs
    {
        return self
            .host_values
            .catalogs
            .get_or_init(|| return PackageCatalogs::from_packages(self));
    }

    pub(crate) fn runtime_names(&self) -> &RuntimeNames
    {
        return self
            .host_values
            .runtime_names
            .get_or_init(|| return gather_runtime_names(self));
    }

    pub(crate) fn resource_merge_rules(&self) -> &ResourceMergeRules
    {
        return self
            .host_values
            .merge_rules
            .get_or_init(|| return gather_resource_merge_rules(self));
    }

    pub(crate) fn shared_readme(&self) -> &SharedReadmeVocabulary
    {
        return self
            .host_values
            .shared_readme
            .get_or_init(|| return gather_shared_readme(self));
    }

    /// The shape, category and file-extension rules of the loaded packages.
    pub(crate) fn vocabulary(&self) -> &'static PackageVocabulary
    {
        return *self
            .host_values
            .vocabulary
            .get_or_init(|| return PackageVocabulary::shared(self));
    }

    fn loaded(&self) -> impl Iterator<Item = &LoadedPackage>
    {
        return self.records().iter().filter_map(|record| {
            return match &record.outcome
            {
                PackageOutcome::Loaded(package) => Some(package),
                _ => None,
            };
        });
    }
}

fn gather_runtime_names(packages: &PackageSet) -> RuntimeNames
{
    let mut names = RuntimeNames::default();
    for discovery in packages.loaded().filter_map(|package| package.discovery.as_ref())
    {
        names
            .executables
            .extend(discovery.executables.iter().map(|name| name.to_ascii_lowercase()));
        names
            .loaders
            .extend(discovery.loaders.iter().map(|name| name.to_ascii_lowercase()));
    }
    names.executables.sort();
    names.executables.dedup();
    names.loaders.sort();
    names.loaders.dedup();
    return names;
}

fn gather_resource_merge_rules(packages: &PackageSet) -> ResourceMergeRules
{
    let mut rules = ResourceMergeRules::default();
    for compatibility in packages.loaded().filter_map(|package| package.compatibility.as_ref())
    {
        let content = &compatibility.content;
        extend_unique(&mut rules.mergeable_files, &content.mergeable_files);
        extend_unique(&mut rules.mergeable_suffixes, &content.mergeable_suffixes);
        extend_unique(&mut rules.override_only_loader_data, &content.override_only_loader_data);
    }
    return rules;
}

fn gather_shared_readme(packages: &PackageSet) -> SharedReadmeVocabulary
{
    let mut vocabulary = SharedReadmeVocabulary::default();
    for package in packages.loaded()
    {
        if package.discovery.is_some() || package.is_compiled_adapter()
        {
            continue;
        }
        let Some(readme) = &package.readme else
        {
            continue;
        };
        extend_unique(&mut vocabulary.runtime_steps, &readme.runtime_steps);
        extend_unique(&mut vocabulary.source_hints, &readme.source_hints);
    }
    return vocabulary;
}

fn extend_unique<Item: Clone + PartialEq>(target: &mut Vec<Item>, values: &[Item])
{
    for value in values
    {
        if !target.contains(value)
        {
            target.push(value.clone());
        }
    }
}
