//! Every copy a profile's mods provide of each target, as a run would place them if load order alone decided.
//!
//! A run plan leaves out the copies a package's conflict strategy passes over,
//! and those are exactly what a merge needs. The walk therefore applies every
//! rule of a run (skip patterns, stored winners, the runtime layer, save data,
//! the review gate) through the shared per-file judgment, and only leaves the
//! strategy's choice to its caller.

use crate::planning::{ProfileDeployment, is_mod_config_deployable};
use crate::prelude::{
    AppError, BTreeMap, CopyPolicy, Path, PathBuf, collect_files_recursive, effective_install_roots,
    path_from_package_root, read_mod_config_json,
};
use crate::workspace::run_plan::{RunFileCheck, RunFileDecision, RunFileRoute, run_file_decision};

/// One mod's copy of a target.
pub(super) struct ProvidedCopy
{
    pub(super) mod_id: String,
    pub(super) load_order: i32,
    pub(super) source: PathBuf,
    /// The folder of the install root the file belongs to.
    pub(super) root: PathBuf,
}

/// A target and the mods that provide it, earliest in load order first.
#[derive(Default)]
pub(super) struct ProvidedTarget
{
    /// Relative to the game root with forward slashes.
    pub(super) path: String,
    pub(super) copies: Vec<ProvidedCopy>,
    /// Whether an adopted mod provides it where it already lies in the game.
    pub(super) is_used_in_place: bool,
}

/// What the mods of one deployment provide.
pub(super) struct ProvidedCopies
{
    /// By case-folded path.
    pub(super) targets: BTreeMap<String, ProvidedTarget>,
    /// Mods whose archive is unpacked only while a run copies them, so nothing
    /// here says what they provide.
    pub(super) unlisted_mods: Vec<String>,
}

/// Collect the copies `deployment` provides. Its winners must be the
/// profile's stored rules alone.
pub(super) fn provided_copies(game_root: &Path, deployment: &ProfileDeployment) -> Result<ProvidedCopies, AppError>
{
    let winner_provides = deployment.winner_provides(game_root)?;
    let mut targets = BTreeMap::new();
    let mut unlisted_mods = Vec::new();
    for entry in &deployment.profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        if !is_mod_config_deployable(&config)
        {
            continue;
        }
        let unpacked = config
            .source_root
            .clone()
            .or_else(|| return config.package.is_dir().then(|| return config.package.clone()));
        let Some(source_root) = unpacked else
        {
            unlisted_mods.push(entry.id.clone());
            continue;
        };
        let policy = CopyPolicy {
            skip: &deployment.skip_files,
            winners: deployment.copy_winners(),
            winner_provides: Some(&winner_provides),
            mod_id: &entry.id,
        };
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            if !root.enabled || root.kind.eq_ignore_ascii_case("bootstrap")
            {
                continue;
            }
            let source = if root.source == "."
            {
                source_root.clone()
            }
            else
            {
                source_root.join(path_from_package_root(&root.source)?)
            };
            let target_relative = path_from_package_root(&root.target)?;
            let single_file = source.is_file();
            let root_folder = match source.parent()
            {
                Some(folder) if single_file => folder.to_path_buf(),
                _ => source.clone(),
            };
            let check = RunFileCheck {
                policy: &policy,
                game_root,
                source: &source,
                target_relative: &target_relative,
                single_file,
                include_runtime: false,
            };
            for file in root_files(&source)?
            {
                let RunFileRoute { decision, destination } = run_file_decision(&check, &file)?;
                let Some(path) = game_relative(&destination, game_root) else
                {
                    continue;
                };
                match decision
                {
                    RunFileDecision::Copy => record_copy(
                        &mut targets,
                        path,
                        ProvidedCopy {
                            mod_id: entry.id.clone(),
                            load_order: entry.load_order,
                            source: file,
                            root: root_folder.clone(),
                        },
                    ),
                    RunFileDecision::InPlace => target_entry(&mut targets, path).is_used_in_place = true,
                    RunFileDecision::ManagerState
                    | RunFileDecision::Runtime
                    | RunFileDecision::Save
                    | RunFileDecision::Skipped
                    | RunFileDecision::Suppressed =>
                    {}
                }
            }
        }
    }
    return Ok(ProvidedCopies { targets, unlisted_mods });
}

fn root_files(source: &Path) -> Result<Vec<PathBuf>, AppError>
{
    if !source.exists()
    {
        return Ok(Vec::new());
    }
    return collect_files_recursive(source);
}

fn record_copy(targets: &mut BTreeMap<String, ProvidedTarget>, path: String, copy: ProvidedCopy)
{
    let target = target_entry(targets, path);
    // A mod's later root overlays its earlier one: one provider, whose copy is
    // the one that lands.
    if target.copies.last().is_some_and(|earlier| return earlier.mod_id == copy.mod_id)
    {
        target.copies.pop();
    }
    target.copies.push(copy);
}

fn target_entry(targets: &mut BTreeMap<String, ProvidedTarget>, path: String) -> &mut ProvidedTarget
{
    let target = targets.entry(path.to_lowercase()).or_default();
    // Spelled as the last mod that provides it spells it.
    target.path = path;
    return target;
}

fn game_relative(destination: &Path, game_root: &Path) -> Option<String>
{
    let relative = destination.strip_prefix(game_root).ok()?;
    return Some(relative.to_string_lossy().replace('\\', "/"));
}
