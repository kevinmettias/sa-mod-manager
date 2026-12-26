use crate::prelude::*;

mod category;
mod mod_flags;
mod indexing;
mod entry_groups;
mod modloader;
mod viewer_sections;

pub(crate) use self::category::{ContentCategories, ContentCategory};
pub(crate) use self::mod_flags::{ModContentFlags, per_mod_flags};
pub(crate) use self::indexing::{build_content_index, effective_install_roots, locate_source_for_target};
pub(crate) use self::entry_groups::group_entries;
pub(crate) use self::modloader::{
    invoke_modloader_ini,
    LoaderFolders, ModLoaderConflict, ModLoaderLogSummary, ModLoaderManagedProfileRender, ModLoaderPriorities,
    is_mergeable_game_resource_file, modloader_active_profile, modloader_conflicts,
    modloader_managed_parent, modloader_managed_profile_name, modloader_priority_limit,
    parse_modloader_priorities_for, read_modloader_ini, read_modloader_log, read_modloader_priorities,
    read_modloader_priorities_for_profile, render_modloader_managed_profile, set_folder_config_profile,
    spread_priority,
};
#[cfg(test)]
use self::modloader::MODLOADER_BUILTIN_DEFAULT_PRIORITY;
#[cfg(test)]
pub(crate) use self::modloader::{parse_modloader_log, parse_modloader_priorities, render_modloader_priority_ini};
pub(crate) use self::viewer_sections::{SectionRows, ViewerRow, viewer_sections};

/// One enabled mod resolved to what it will actually copy: where its files live
/// on disk (`source_root`) and the effective install roots (profile overrides
/// already applied, disabled roots already dropped). Built by the UI from the
/// selected profile, kept here so the index logic is testable in isolation.
pub(crate) struct IndexedMod
{
    pub(crate) id: String,
    pub(crate) source_root: PathBuf,
    pub(crate) roots: Vec<ModInstallRootJson>,
    /// The profile's `skip_files` patterns: files a run keeps out, matched
    /// against each file's name and root-relative path, as the run does.
    pub(crate) skip_files: Vec<String>,
}

/// One materialized target path and every enabled mod that writes it, listed in
/// deployment order, with the winner claims on it once applied
/// ([`ContentIndex::apply_winner_rules`]). The winner is the mod whose copy a
/// run deploys: the claimed provider, or the last in load order.
#[derive(Clone, Debug)]
pub(crate) struct ContentEntry
{
    pub(crate) target: String,
    pub(crate) category: ContentCategory,
    pub(crate) providers: Vec<String>,
    /// Mods the profile's `winners` rules name for this target, then the one
    /// the game's conflict strategy chose where no rule decides.
    pub(crate) claims: Vec<String>,
}

impl ContentEntry
{
    /// The mod whose copy a run deploys, or `None` when disagreeing winner
    /// claims suppress every copy (see [`effective_winner`]).
    pub(crate) fn deployed_winner(&self) -> Option<&str>
    {
        return effective_winner(&self.providers, &self.claims).map(String::as_str);
    }

    /// The mod that wins this file; empty when no provider's copy is deployed.
    pub(crate) fn winner(&self) -> &str
    {
        return self.deployed_winner().unwrap_or("");
    }

    /// Whether more than one enabled mod writes this exact target.
    pub(crate) fn is_conflict(&self) -> bool
    {
        return self.providers.len() > 1;
    }
}

/// The full picture of what a profile materializes: every target file with its
/// providers, plus any mods whose files could not be read (e.g. an archive that
/// was never extracted to the library).
pub(crate) struct ContentIndex
{
    pub(crate) entries: Vec<ContentEntry>,
    pub(crate) not_indexed: Vec<String>,
    /// The categories of the game whose files these are.
    pub(crate) categories: ContentCategories,
}

/// The provider whose copy a run deploys, exactly as a run applies `winners`
/// claims: a claim by a mod that does not provide the target decides nothing;
/// with no effective claim load order decides (the last provider); agreeing
/// claims name the winner; disagreeing claims suppress each other, so nothing
/// is copied and there is no winner.
pub(crate) fn effective_winner<'a>(providers: &'a [String], claims: &[String]) -> Option<&'a String>
{
    let effective: Vec<&String> = claims
        .iter()
        .filter(|claim| providers.iter().any(|provider| provider.eq_ignore_ascii_case(claim)))
        .collect();
    let Some(first) = effective.first() else {
        return providers.last();
    };
    if !effective.iter().all(|claim| claim.eq_ignore_ascii_case(first))
    {
        return None;
    }
    return providers
        .iter()
        .find(|provider| provider.eq_ignore_ascii_case(first));
}

impl ContentIndex
{
    /// Record the winner claims on every entry, so each entry's winner is the
    /// provider a run actually deploys.
    pub(crate) fn apply_winner_rules(&mut self, winners: &crate::planning::WinnerClaims)
    {
        for entry in &mut self.entries
        {
            entry.claims = crate::planning::winner_claims(winners, &entry.target);
        }
    }

    /// Where the game's priority loader keeps its mods.
    pub(crate) fn loader_folders(&self) -> &LoaderFolders
    {
        return self.categories.loader_folders();
    }

    pub(crate) fn conflict_count(&self) -> usize
    {
        return self.entries
            .iter()
            .filter(|entry| entry.is_conflict())
            .count();
    }

    pub(crate) fn category_count(&self, category: &ContentCategory) -> usize
    {
        return self.entries
            .iter()
            .filter(|entry| entry.category == *category)
            .count();
    }
}

#[cfg(test)]
mod tests;
