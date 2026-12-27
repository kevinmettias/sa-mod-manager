//! The shape, category and file-extension rules every loaded package adds to
//! the host's vocabulary.

use super::{PackageSet, extend_unique};
use crate::package_store::{
    ContentCategoriesSpec, GameMetadataSpec, GraphicsOverlay, ManualPayloadRuleSpec, ShapesSpec,
};
use crate::model::{ContentCategoryRule, PackageShapeRule, PackageShapeRuleKind};
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

/// The vocabulary of one loaded package set. The first package to declare a
/// shape or a category owns it, and fallback rules come last.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PackageVocabulary
{
    pub shape_rules: Vec<PackageShapeRule>,
    pub(crate) shape_content_extensions: Vec<String>,
    pub content_category_rules: Vec<ContentCategoryRule>,
    pub archive_extensions: Vec<String>,
    pub streamed_asset_extensions: Vec<String>,
    pub linkable_extensions: Vec<String>,
    pub copy_only_extensions: Vec<String>,
    pub text_data_extensions: Vec<String>,
    pub data_extensions: Vec<String>,
    pub executable_extensions: Vec<String>,
    pub loader_state_folders: Vec<String>,
    /// The spelling of an acronym in a readable name, by its lowercased form
    /// without spaces.
    pub acronyms: BTreeMap<String, String>,
    /// The tools that change the picture of any game, each name once.
    pub graphics_overlays: Vec<GraphicsOverlay>,
    /// The files that are a whole package of another tool.
    pub containers: Vec<ManualPayloadRuleSpec>,
    pub(crate) vortex_aliases: BTreeMap<String, Vec<String>>,
}

// scope: allow: the model types answer `'static` references into the vocabulary; this list keeps one copy of each distinct vocabulary, not one per loaded set
static KNOWN: Mutex<Vec<&'static PackageVocabulary>> = Mutex::new(Vec::new());

impl PackageVocabulary
{
    /// The one kept copy of the vocabulary `packages` declare. Reloading
    /// packages whose rules did not change gives the same copy again.
    pub(super) fn shared(packages: &PackageSet) -> &'static PackageVocabulary
    {
        let vocabulary = gather(packages);
        // this lock guards leaf state: nothing is called while it is held
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(same) = known.iter().find(|kept| return ***kept == vocabulary)
        {
            return same;
        }
        let kept: &'static PackageVocabulary = Box::leak(Box::new(vocabulary));
        known.push(kept);
        return kept;
    }

    fn add_shapes(&mut self, shapes: &ShapesSpec)
    {
        extend_unique(&mut self.shape_content_extensions, &shapes.content_extensions);
        for rule in &shapes.rules
        {
            if !self.shape_rules.iter().any(|known| return known.id == rule.id)
            {
                self.shape_rules.push(rule.clone());
            }
        }
    }

    fn add_categories(&mut self, categories: &ContentCategoriesSpec)
    {
        for rule in &categories.rules
        {
            if !self.content_category_rules.iter().any(|known| return known.id == rule.id)
            {
                self.content_category_rules.push(rule.clone());
            }
        }
    }

    fn add_vortex_aliases(&mut self, metadata: &GameMetadataSpec)
    {
        let Some(vortex) = &metadata.vortex else
        {
            return;
        };
        let name = vortex.to_ascii_lowercase();
        let mut values = vec![name.clone()];
        values.extend(metadata.vortex_aliases.iter().map(|alias| return alias.to_ascii_lowercase()));
        extend_unique(self.vortex_aliases.entry(name).or_default(), &values);
    }

    fn add_acronyms(&mut self, metadata: &GameMetadataSpec)
    {
        for acronym in &metadata.acronyms
        {
            let word: String = acronym.split_whitespace().collect();
            self.acronyms.entry(word.to_lowercase()).or_insert_with(|| return acronym.clone());
        }
    }
}

fn gather(packages: &PackageSet) -> PackageVocabulary
{
    let mut vocabulary = PackageVocabulary::default();
    for package in packages.loaded()
    {
        if let Some(shapes) = &package.shapes
        {
            vocabulary.add_shapes(shapes);
        }
        if let Some(categories) = package.shared_content_categories()
        {
            vocabulary.add_categories(categories);
        }
        for overlay in &package.graphics_overlays
        {
            if !vocabulary.graphics_overlays.iter().any(|known| return known.name == overlay.name)
            {
                vocabulary.graphics_overlays.push(overlay.clone());
            }
        }
        if let Some(metadata) = &package.metadata
        {
            vocabulary.add_vortex_aliases(metadata);
            vocabulary.add_acronyms(metadata);
        }
        if let Some(compatibility) = &package.compatibility
        {
            let content = &compatibility.content;
            extend_unique(&mut vocabulary.containers, &compatibility.containers);
            extend_unique(&mut vocabulary.archive_extensions, &content.archive_extensions);
            extend_unique(
                &mut vocabulary.streamed_asset_extensions,
                &content.streamed_asset_extensions,
            );
            extend_unique(&mut vocabulary.linkable_extensions, &content.linkable_extensions);
            extend_unique(&mut vocabulary.copy_only_extensions, &content.copy_only_extensions);
            extend_unique(&mut vocabulary.text_data_extensions, &content.text_data_extensions);
            extend_unique(&mut vocabulary.data_extensions, &content.data_extensions);
            extend_unique(&mut vocabulary.executable_extensions, &content.executable_extensions);
            extend_unique(&mut vocabulary.loader_state_folders, &content.loader_state_folders);
        }
    }
    // A stable sort: the rules otherwise keep the order they were declared in.
    vocabulary
        .shape_rules
        .sort_by_key(|rule| return rule.kind == PackageShapeRuleKind::Fallback);
    vocabulary.content_category_rules.sort_by_key(|rule| return rule.fallback);
    return vocabulary;
}
