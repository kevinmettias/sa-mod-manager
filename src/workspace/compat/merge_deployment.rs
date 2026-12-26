//! Which shared targets a deployment replaces with merged bytes, decided once for every engine.
//!
//! The journaled run, the environment build and the VFS mount plan each place
//! the merges [`semantic_merges_to_deploy`] returns; the conflict report
//! explains the same decisions through [`semantic_merge_statuses`]. Nothing
//! here writes a file. With no `semantic_merge` plugin loaded, which is every
//! ordinary install, both stop before reading the profile.

use super::file_conflicts::decided_target_protection;
use super::semantic_merge::{
    MAX_SEMANTIC_MERGE_PROVIDER_BYTES, SemanticMerge, SemanticMergeProvider, SemanticMergeRequest, is_program_image,
    merge_with_plugins, merging_plugins,
};
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::game::GameContext;
use crate::planning::{DeploymentExecution, ProfileContent, ProfileDeployment, read_ordered_profile, resolve_profile_content};
use crate::prelude::{
    AppError, BTreeMap, ErrorContext, Path, PathBuf, fs, path_from_package_root, sha256_file,
};
use crate::workspace::sha256_bytes;

mod provided_copies;
mod status;

use self::provided_copies::{ProvidedCopies, ProvidedCopy, ProvidedTarget, provided_copies};
pub(crate) use self::status::{SemanticMergeState, SemanticMergeStatus, semantic_merge_statuses};

/// Fewer copies than this and there is nothing to merge.
const MIN_COPIES_TO_MERGE: usize = 2;

/// Merged bytes a deployment writes over the winning copy of one target.
#[derive(Clone, Debug)]
pub(crate) struct DeployableMerge
{
    /// The target, relative to the game root with forward slashes.
    pub(crate) target: String,
    /// The mod whose copy lands without the merge.
    pub(crate) winner: String,
    pub(crate) load_order: i32,
    winner_sha256: String,
    /// Mods whose copy of the target, if they have one, no merge can read.
    unlisted_mods: Vec<String>,
    pub(crate) merge: SemanticMerge,
}

impl DeployableMerge
{
    /// The target as a path below whichever root the engine deploys into.
    pub(crate) fn relative_path(&self) -> Result<PathBuf, AppError>
    {
        return path_from_package_root(&self.target);
    }

    /// Whether `deployed` holds the winning copy the merge was made from. An
    /// engine can have put something else there that the shared plan does not
    /// see (a package unpacked only while it is copied, a deployment
    /// strategy's own action), and a merge must not drop it.
    pub(crate) fn is_made_from(&self, deployed: &Path) -> bool
    {
        return sha256_file(deployed).is_ok_and(|sha256| return sha256 == self.winner_sha256);
    }
}

/// Every merge a deployment of the profile writes, in target order. A plugin
/// that fails, answers wrongly or contradicts another refuses the deployment.
pub(crate) fn semantic_merges_to_deploy(
    context: &GameContext,
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<DeployableMerge>, AppError>
{
    let mut merges = Vec::new();
    for decision in decide_merges(context, game_root, profile_name)?.into_values()
    {
        match decision.outcome
        {
            MergeOutcome::Deploy(merge) => merges.push(merge),
            MergeOutcome::Refuse(err) => return Err(err),
            MergeOutcome::Identical | MergeOutcome::Declined | MergeOutcome::KeepWinner(_) =>
            {}
        }
    }
    return Ok(merges);
}

/// What a deployment does with one shared target.
enum MergeOutcome
{
    /// Every copy holds the same bytes.
    Identical,
    /// Every plugin declined.
    Declined,
    /// No plugin was asked, for the reason given.
    KeepWinner(String),
    Deploy(DeployableMerge),
    Refuse(AppError),
}

struct MergeDecision
{
    winner: String,
    providers: Vec<String>,
    outcome: MergeOutcome,
}

/// Decide every target two or more of the profile's deployed mods provide,
/// keyed by its case-folded path. A stored winner rule leaves one copy, so
/// such a target is never merged. A conflict strategy only names the copy that
/// wins without a merge.
fn decide_merges(
    context: &GameContext,
    game_root: &Path,
    profile_name: &str,
) -> Result<BTreeMap<String, MergeDecision>, AppError>
{
    let plugins = merging_plugins(context);
    if plugins.is_empty()
    {
        return Ok(BTreeMap::new());
    }
    let ordered = read_ordered_profile(game_root, profile_name)?;
    let by_stored_rules = ProfileDeployment {
        winners: ordered.winner_rules(),
        profile: ordered.profile,
        skip_files: ordered.skip_files,
    };
    let ProvidedCopies { targets, unlisted_mods } = provided_copies(game_root, &by_stored_rules)?;
    let judge = MergeJudge {
        context,
        game_root,
        plugins: &plugins,
        content: &resolve_profile_content(game_root, profile_name)?,
        unlisted_mods: &unlisted_mods,
    };
    let deployment = DeploymentExecution::for_game(game_root)?;
    let mut decisions = BTreeMap::new();
    for (key, mut target) in targets
    {
        if target.copies.len() >= MIN_COPIES_TO_MERGE
        {
            keep_deployed_copies(&mut target, &deployment, game_root)?;
        }
        if target.copies.len() < MIN_COPIES_TO_MERGE && !target.is_used_in_place
        {
            continue;
        }
        let Some(winning) = judge.winning_copy(&target) else
        {
            continue;
        };
        let outcome = judge.outcome(&target, winning).unwrap_or_else(|err| {
            return MergeOutcome::Refuse(err.context(format!("semantic merge of `{}`", target.path)));
        });
        decisions.insert(
            key,
            MergeDecision {
                winner: winning.mod_id.clone(),
                providers: target.copies.iter().map(|copy| return copy.mod_id.clone()).collect(),
                outcome,
            },
        );
    }
    return Ok(decisions);
}

/// Drop the copies the package's deployment strategy leaves out: the game
/// never sees them, so a merge must not carry their changes.
fn keep_deployed_copies(
    target: &mut ProvidedTarget,
    deployment: &DeploymentExecution,
    game_root: &Path,
) -> Result<(), AppError>
{
    let destination = path_from_package_root(&target.path)?;
    let mut kept = Vec::with_capacity(target.copies.len());
    for copy in std::mem::take(&mut target.copies)
    {
        let relative = copy.source.strip_prefix(&copy.root).unwrap_or(&copy.source);
        if !deployment.leaves_out(game_root, &copy.root, relative, &destination, &copy.mod_id)?
        {
            kept.push(copy);
        }
    }
    target.copies = kept;
    return Ok(());
}

/// What every target of one deployment is judged with.
struct MergeJudge<'a>
{
    context: &'a GameContext,
    game_root: &'a Path,
    plugins: &'a [&'a ExternalPluginSpec],
    /// What the game's conflict strategy decided about the profile.
    content: &'a ProfileContent,
    unlisted_mods: &'a [String],
}

impl MergeJudge<'_>
{
    /// The copy that lands without a merge.
    fn winning_copy<'target>(&self, target: &'target ProvidedTarget) -> Option<&'target ProvidedCopy>
    {
        return match self.content.winners.strategy_winner(&target.path)
        {
            Some(winner) => target.copies.iter().find(|copy| return copy.mod_id.eq_ignore_ascii_case(winner)),
            None => target.copies.last(),
        };
    }

    fn is_ruled_out_by_strategy(&self, path: &str) -> bool
    {
        return self.content.mergeable.iter().any(|(decided, is_mergeable)| {
            return !is_mergeable && decided.to_lowercase() == path.to_lowercase();
        });
    }

    fn outcome(&self, target: &ProvidedTarget, winning: &ProvidedCopy) -> Result<MergeOutcome, AppError>
    {
        if let Some(kind) = protected_kind(self.context, &target.path)?
        {
            return Ok(MergeOutcome::KeepWinner(protected_reason(&kind)));
        }
        if target.is_used_in_place
        {
            // Its copy is the game file the run has just replaced, so the
            // merge could not read every provider.
            return Ok(MergeOutcome::KeepWinner(
                "a mod used where it lies in the game folder provides it too".to_string(),
            ));
        }
        if self.is_ruled_out_by_strategy(&target.path)
        {
            return Ok(MergeOutcome::KeepWinner(
                "the game's conflict strategy says its copies cannot be merged".to_string(),
            ));
        }
        let mut providers = Vec::with_capacity(target.copies.len());
        for copy in &target.copies
        {
            let bytes = fs::metadata(&copy.source)
                .with_context(|| format!("read metadata {}", copy.source.display()))?
                .len();
            if bytes > MAX_SEMANTIC_MERGE_PROVIDER_BYTES
            {
                return Ok(MergeOutcome::KeepWinner(format!(
                    "`{}`'s copy is {bytes} bytes, above the {MAX_SEMANTIC_MERGE_PROVIDER_BYTES} byte limit",
                    copy.mod_id
                )));
            }
            providers.push(SemanticMergeProvider {
                mod_id: copy.mod_id.clone(),
                content: fs::read(&copy.source).with_context(|| format!("read {}", copy.source.display()))?,
            });
        }
        let Some(winner) = providers.iter().find(|provider| return provider.mod_id == winning.mod_id) else
        {
            return Ok(MergeOutcome::Identical);
        };
        if providers.iter().all(|provider| return provider.content == winner.content)
        {
            return Ok(MergeOutcome::Identical);
        }
        if providers.iter().any(|provider| return is_program_image(&provider.content))
        {
            return Ok(MergeOutcome::KeepWinner(protected_reason("program image")));
        }
        let request = SemanticMergeRequest {
            target: &target.path,
            winner: &winner.mod_id,
            providers: &providers,
        };
        let Some(merge) = merge_with_plugins(self.plugins, self.game_root, &request)? else
        {
            return Ok(MergeOutcome::Declined);
        };
        return Ok(MergeOutcome::Deploy(DeployableMerge {
            target: target.path.clone(),
            winner: winner.mod_id.clone(),
            load_order: winning.load_order,
            winner_sha256: sha256_bytes(&winner.content),
            unlisted_mods: self.unlisted_mods.to_vec(),
            merge,
        }));
    }
}

/// Why a target holds no mod content a plugin may rewrite: the shared
/// protected-target classification, and what the game's package declares as
/// the player's own data (script saves, the folders the game writes during
/// play, and the settings files kept beside saves). A settings file the
/// package also lists as mergeable is mod content where a mod ships it.
fn protected_kind(context: &GameContext, target: &str) -> Result<Option<String>, AppError>
{
    if let Some(kind) = decided_target_protection(Some(context), target)?
    {
        return Ok(Some(kind));
    }
    let lower = target.to_lowercase();
    let is_script_save = lower
        .split('/')
        .any(|segment| return crate::parsing::component_rule_matches_role(segment, "script-save"));
    if is_script_save
    {
        return Ok(Some("save".to_string()));
    }
    let is_in_player_folder = context.game_tree_user_data_folders().iter().any(|folder| {
        return lower
            .strip_prefix(&folder.to_lowercase())
            .is_some_and(|rest| return rest.starts_with('/'));
    });
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    // The saves were settled above, so only the declared names are left.
    let is_player_settings =
        context.is_declared_user_data_name(name) && !crate::constants::is_package_mergeable_resource_file(name);
    if is_in_player_folder || is_player_settings
    {
        return Ok(Some("user-data".to_string()));
    }
    return Ok(None);
}

fn protected_reason(kind: &str) -> String
{
    return format!("it is a protected target ({kind})");
}
