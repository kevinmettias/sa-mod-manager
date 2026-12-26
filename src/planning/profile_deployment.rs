//! Which enabled entries a profile deploys, in what order, and which mod wins each shared target.
//!
//! The one authority behind the journaled run, the run preview and the
//! environment build made from it, the VFS mount plan, the order planner, the
//! conflict report, the content index winners and the winner-rule checks.
//! Nothing else sorts a profile's entries by `load_order` or reads its stored
//! `winners` to decide what is deployed, so all of them agree.
//!
//! Order comes from the game's load-order strategy, winners from the
//! profile's stored rules first and then from the game's conflict strategy.
//! A package strategy that fails or answers wrongly is an error here, so every
//! consumer refuses instead of deploying something else.

use crate::game::{ConflictStrategy, GameContext};
use crate::prelude::{
    AppError, BTreeMap, ContentIndex, IndexedMod, Path, ProfileJson, build_content_index,
    read_profile_json, state_directory,
};
use super::copy_journal::{WinnerClaims, WinnerProvides};

mod conflict_decisions;
mod entry_order;
mod indexed_entries;
mod strategy_identity;
#[cfg(test)]
mod tests;

use self::conflict_decisions::{ConflictDecisions, ConflictQuestion, resolve_conflict_decisions};
use self::entry_order::order_entries;
pub(crate) use self::strategy_identity::deployment_strategy_identity;

/// A profile whose `mods` are its enabled entries in deployment order: the
/// earliest is copied first and loses to every later one.
#[derive(Clone, Debug)]
pub(crate) struct OrderedProfile
{
    pub(crate) profile: ProfileJson,
    /// The profile's `skip_files` patterns.
    pub(crate) skip_files: Vec<String>,
}

impl OrderedProfile
{
    /// The profile's own `winners` rules, without anything a strategy decides.
    pub(crate) fn winner_rules(&self) -> WinnerClaims
    {
        return stored_winner_rules(&self.profile.extra);
    }
}

/// What a run of a profile deploys: its enabled entries in order, and who wins
/// where more than one of them writes a target.
#[derive(Clone, Debug)]
pub(crate) struct ProfileDeployment
{
    /// The profile with its enabled entries in deployment order.
    pub(crate) profile: ProfileJson,
    /// The profile's `skip_files` patterns.
    pub(crate) skip_files: Vec<String>,
    pub(crate) winners: WinnerClaims,
}

impl ProfileDeployment
{
    /// What each mod a stored rule names provides, for the copy policy.
    pub(crate) fn winner_provides(&self, game_root: &Path) -> Result<WinnerProvides, AppError>
    {
        return super::run::winner_provided_destinations(
            &self.profile.mods,
            game_root,
            &self.winners,
            &self.skip_files,
        );
    }

    /// The winner claims a copy policy applies; `None` when load order alone
    /// decides.
    pub(crate) fn copy_winners(&self) -> Option<&WinnerClaims>
    {
        return (!self.winners.is_empty()).then_some(&self.winners);
    }
}

/// A profile's files as a run deploys them, from one scan.
pub(crate) struct ProfileContent
{
    /// Every target with its providers in deployment order and the claims on
    /// it, so an entry's winner is the copy a run deploys.
    pub(crate) index: ContentIndex,
    pub(crate) winners: WinnerClaims,
    /// The package conflict strategy that was asked, when the game selects one.
    pub(crate) conflict_strategy: Option<String>,
    /// Target → whether that strategy says its copies can be merged.
    pub(crate) mergeable: BTreeMap<String, bool>,
}

/// The stored profile's enabled entries in deployment order.
pub(crate) fn read_ordered_profile(game_root: &Path, profile_name: &str) -> Result<OrderedProfile, AppError>
{
    let profile = read_stored_profile(game_root, profile_name)?;
    return order_profile(game_root, profile);
}

/// The enabled entries of a profile already in memory, in deployment order.
pub(crate) fn order_profile(game_root: &Path, profile: ProfileJson) -> Result<OrderedProfile, AppError>
{
    return order_profile_in(&GameContext::resolve(game_root), game_root, profile);
}

/// What a run of the stored profile deploys.
pub(crate) fn resolve_profile_deployment(game_root: &Path, profile_name: &str) -> Result<ProfileDeployment, AppError>
{
    let profile = read_stored_profile(game_root, profile_name)?;
    return resolve_deployment_of(game_root, profile);
}

/// What a run of a profile already in memory deploys. The content is scanned
/// only when the game selects a package conflict strategy, which has to know
/// every shared target.
pub(crate) fn resolve_deployment_of(game_root: &Path, profile: ProfileJson) -> Result<ProfileDeployment, AppError>
{
    let context = GameContext::resolve(game_root);
    let ordered = order_profile_in(&context, game_root, profile)?;
    let winners = match context.conflict_strategy()
    {
        ConflictStrategy::Custom(_) => content_of(&context, game_root, &ordered)?.winners,
        ConflictStrategy::ModLoaderVirtual | ConflictStrategy::Path => ordered.winner_rules(),
    };
    return Ok(ProfileDeployment {
        profile: ordered.profile,
        skip_files: ordered.skip_files,
        winners,
    });
}

/// The stored profile's targets, providers and winners as a run deploys them.
pub(crate) fn resolve_profile_content(game_root: &Path, profile_name: &str) -> Result<ProfileContent, AppError>
{
    let context = GameContext::resolve(game_root);
    let profile = read_stored_profile(game_root, profile_name)?;
    let ordered = order_profile_in(&context, game_root, profile)?;
    return content_of(&context, game_root, &ordered);
}

fn read_stored_profile(game_root: &Path, profile_name: &str) -> Result<ProfileJson, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    return read_profile_json(&path);
}

fn order_profile_in(
    context: &GameContext,
    game_root: &Path,
    mut profile: ProfileJson,
) -> Result<OrderedProfile, AppError>
{
    profile.mods.retain(|entry| entry.enabled);
    order_entries(context, game_root, &mut profile)?;
    let skip_files = super::run::profile_skip_files(&profile);
    return Ok(OrderedProfile { profile, skip_files });
}

fn content_of(
    context: &GameContext,
    game_root: &Path,
    ordered: &OrderedProfile,
) -> Result<ProfileContent, AppError>
{
    let mods: Vec<IndexedMod> = ordered.indexed_mods()?;
    let mut index = build_content_index(game_root, &mods);
    let rules = ordered.winner_rules();
    index.apply_winner_rules(&rules);
    let ConflictStrategy::Custom(strategy) = context.conflict_strategy() else
    {
        return Ok(ProfileContent {
            index,
            winners: rules,
            conflict_strategy: None,
            mergeable: BTreeMap::new(),
        });
    };
    let ConflictDecisions { winners, mergeable } = resolve_conflict_decisions(ConflictQuestion {
        context,
        game_root,
        strategy: &strategy,
        ordered,
        index: &index,
        rules: &rules,
    })?;
    let winners = rules.with_decisions(winners);
    index.apply_winner_rules(&winners);
    return Ok(ProfileContent {
        index,
        winners,
        conflict_strategy: Some(strategy),
        mergeable,
    });
}

/// The profile's `winners` map: destination pattern → mod id that should win.
fn stored_winner_rules(extra: &BTreeMap<String, serde_json::Value>) -> WinnerClaims
{
    let rules = extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
        .map(|object| {
            return object
                .iter()
                .filter_map(|(pattern, winner)| {
                    return winner.as_str().map(|winner| (pattern.clone(), winner.to_string()));
                })
                .collect();
        })
        .unwrap_or_default();
    return WinnerClaims::from_rules(rules);
}
