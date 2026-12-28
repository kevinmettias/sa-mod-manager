//! Sorting the files of one game into the content categories that apply to it.

pub use crate::model::ContentCategory;
use super::{ContentEntry, LoaderFolders, Path};
use crate::game::GameContext;
use crate::model::{ContentCategoryRule, RuntimeCapability};
use std::sync::Arc;

/// The content categories of one game, in the order a file is tried against
/// them: the ones its own package declares, then the shared ones. What another
/// game's package declares is not among them.
#[derive(Clone, Debug, Default)]
pub struct ContentCategories
{
    rules: Vec<Arc<ContentCategoryRule>>,
    loader_folders: LoaderFolders,
}

impl ContentCategories
{
    pub fn of_game(game_root: &Path) -> Self
    {
        return Self::of_context(game_root, &GameContext::resolve(game_root));
    }

    pub(crate) fn of_context(game_root: &Path, context: &GameContext) -> Self
    {
        return Self {
            rules: context.content_category_rules().into_iter().map(Arc::new).collect(),
            loader_folders: LoaderFolders::of_context(game_root, context),
        };
    }

    /// Where the game's priority loader keeps its mods.
    pub fn loader_folders(&self) -> &LoaderFolders
    {
        return &self.loader_folders;
    }

    /// Every category of the game, in order.
    pub fn all(&self) -> impl Iterator<Item = ContentCategory>
    {
        return self.rules.iter().map(ContentCategory::of_rule);
    }

    /// The category whose files a runtime mechanism handles. The game's own
    /// comes before a shared one, and of the shared ones one owns each.
    // multi-match-resolution: content category capability lookup
    pub fn for_capability(&self, capability: RuntimeCapability) -> Option<ContentCategory>
    {
        return self
            .rules
            .iter()
            .find(|rule| return rule.capabilities.contains(&capability))
            .map(ContentCategory::of_rule);
    }

    /// The category an install root's kind names, whatever its files are.
    // multi-match-resolution: content category kind lookup
    pub fn matching_kind(&self, kind: &str) -> Option<ContentCategory>
    {
        let lower = kind.trim().to_ascii_lowercase();
        return self
            .rules
            .iter()
            .find(|rule| return rule.match_kinds.contains(&lower))
            .map(ContentCategory::of_rule);
    }

    /// What a file is, whoever reads it: for one the priority loader reads, the
    /// category it has by its name, and that of the loader only where the name
    /// tells nothing. For any other file its category.
    // multi-match-resolution: content category file name lookup
    pub fn kind_of(&self, entry: &ContentEntry) -> ContentCategory
    {
        return self.kind_by_name(&entry.category, &entry.target);
    }

    /// What the file is that an install root of `kind` puts at `target`, whoever reads it.
    pub(super) fn kind_at(&self, kind: &str, target: &str) -> ContentCategory
    {
        return self.kind_by_name(&self.categorize(kind, target), target);
    }

    fn kind_by_name(&self, category: &ContentCategory, target: &str) -> ContentCategory
    {
        let is_of_loader = |category: &ContentCategory| return category.capabilities().contains(&RuntimeCapability::FolderPriorities);
        if !is_of_loader(category)
        {
            return category.clone();
        }
        let lower = target.to_ascii_lowercase();
        return self
            .rules
            .iter()
            .filter(|rule| return !rule.fallback && !rule.capabilities.contains(&RuntimeCapability::FolderPriorities))
            .find(|rule| return rule.matches("", &lower))
            .map_or_else(|| return category.clone(), ContentCategory::of_rule);
    }

    /// The category of a file that an install root of `kind` puts at `target`.
    /// The first rule that takes it decides. A category that belongs to the
    /// priority loader also takes the files in that loader's folder, so it need
    /// not know what each game calls the folder.
    pub(super) fn categorize(&self, kind: &str, target: &str) -> ContentCategory
    {
        let kind = kind.trim().to_ascii_lowercase();
        let lower = target.to_ascii_lowercase();
        let in_loader_folder = self.loader_folders.holds(target);
        return self
            .rules
            .iter()
            .find(|rule| {
                let is_loader_file = in_loader_folder
                    && rule.capabilities.contains(&RuntimeCapability::FolderPriorities);
                return is_loader_file || rule.matches(&kind, &lower);
            })
            .map_or_else(ContentCategory::uncategorized, ContentCategory::of_rule);
    }
}
