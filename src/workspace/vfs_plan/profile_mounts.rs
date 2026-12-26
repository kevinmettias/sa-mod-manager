//! Which of a profile's enabled install roots mount whole, overlay file by file, go into an archive, or are left out with a note, judged by the rules a copy run uses.

use super::layered_overlay::LayeredOverlay;
use super::overlay_targets::{WholeFolderMount, whole_folder_mount};
use super::strategy_answers::ask_strategy;
use super::unapplied_settings::settings_a_mount_leaves_out;
use super::{Path, VfsMountPlan, AppError, state_directory, safe_name, read_profile_json, read_mod_config_json, effective_install_roots, CopyPolicy, path_from_package_root, VfsFile, collect_files_recursive, ModInstallRootJson, ProfileModEntry};
use super::super::run_plan::{RunFileCheck, RunFileDecision, RunPlanPlacement, run_file_decision};
use crate::planning::DeploymentExecution;

/// How many left-out files one note names.
const NAMED_FILES: usize = 5;

/// Compute the overlay plan for a profile independently of any provider. This
/// is the data a virtual-filesystem engine would hand to a mount API; it does
/// not mount or launch anything and does not claim isolation.
///
/// Every file goes where the game's deployment strategy puts it in a run. The
/// archives it puts files into are named with their edits, not written: a
/// launch makes the edited copies, so looking at a plan stays cheap.
pub(crate) fn collect_vfs_mount_plan(
    game_root: &Path,
    profile_name: &str,
) -> Result<VfsMountPlan, AppError>
{
    let _packages = crate::planning::hold_packages();
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&profile_path).map_err(|err| {
        AppError::Usage(format!(
            "profile `{profile_name}` is not readable: {err}"
        ))
    })?;
    // A mount shows the game what a copy run would place, in the same order
    // and by the same rules (skip patterns, winners, the runtime layer, save
    // data, the deployment strategy).
    let deployment = crate::planning::resolve_deployment_of(game_root, profile)?;
    let winner_provides = deployment.winner_provides(game_root)?;
    let mut mounts = ProfileMounts {
        game_root,
        strategy: DeploymentExecution::for_game(game_root)?,
        overlay: LayeredOverlay::default(),
        notes: Vec::new(),
    };
    for entry in &deployment.profile.mods
    {
        let policy = CopyPolicy {
            skip: &deployment.skip_files,
            winners: deployment.copy_winners(),
            winner_provides: Some(&winner_provides),
            mod_id: &entry.id,
        };
        mounts.add_mod(entry, &policy)?;
    }
    let ProfileMounts { mut overlay, mut notes, .. } = mounts;
    let unmerged = super::semantic_merges::mount_semantic_merges(game_root, profile_name, &mut overlay)?;
    let layers = overlay.into_layers(game_root)?;
    notes.extend(unmerged);
    if layers.mounts.is_empty() && layers.files.is_empty() && layers.archives.is_empty()
    {
        notes.push("no mountable install roots in this profile".to_string());
    }
    let unapplied = settings_a_mount_leaves_out(game_root, profile_name);
    notes.extend(unapplied);
    return Ok(VfsMountPlan {
        profile: profile_name.to_string(),
        game_root: game_root.display().to_string(),
        mounts: layers.mounts,
        files: layers.files,
        archives: layers.archives,
        notes,
    });
}

/// A plan being collected, one mod after another in deployment order.
struct ProfileMounts<'a>
{
    game_root: &'a Path,
    /// What the game's package does with each mod file in a run.
    strategy: DeploymentExecution,
    overlay: LayeredOverlay,
    notes: Vec<String>,
}

/// One install root whose files are about to be placed.
#[derive(Clone, Copy)]
struct PlacedRoot<'a>
{
    entry: &'a ProfileModEntry,
    root: &'a ModInstallRootJson,
    source: &'a Path,
    /// The root's target, relative to the game folder.
    relative_target: &'a Path,
    /// Whether it is a folder of which a run copies every file.
    is_whole_folder: bool,
}

impl ProfileMounts<'_>
{
    fn add_mod(&mut self, entry: &ProfileModEntry, policy: &CopyPolicy<'_>) -> Result<(), AppError>
    {
        let config = match read_mod_config_json(&entry.config)
        {
            Ok(config) => config,
            Err(err) =>
            {
                self.notes.push(format!("{}: mod config unreadable ({err})", entry.id));
                return Ok(());
            }
        };
        // Mount exactly what a copy run deploys: a mod awaiting review or
        // disabled in its own mod.json supplies nothing, so the review gate
        // holds for a VFS launch too.
        if !crate::planning::is_mod_config_deployable(&config)
        {
            self.notes.push(format!(
                "{}: not mounted (disabled in its mod.json or awaiting review)",
                entry.id
            ));
            return Ok(());
        }
        let source_base = config
            .source_root
            .clone()
            .filter(|path| path.is_dir())
            .or_else(|| {
                config
                    .package
                    .is_dir()
                    .then(|| config.package.clone())
            });
        let Some(source_base) = source_base else {
            if !config.install_roots.is_empty()
            {
                self.notes.push(format!(
                    "{}: no extracted source tree to mount",
                    entry.id
                ));
            }
            return Ok(());
        };
        let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
        if roots.is_empty()
        {
            self.notes.push(format!("{}: no enabled install roots", entry.id));
            return Ok(());
        }
        for root in &roots
        {
            self.add_root(entry, root, &source_base, policy)?;
        }
        return Ok(());
    }

    fn add_root(
        &mut self,
        entry: &ProfileModEntry,
        root: &ModInstallRootJson,
        source_base: &Path,
        policy: &CopyPolicy<'_>,
    ) -> Result<(), AppError>
    {
        // A run never deploys a bootstrap root: the loader it carries is
        // installed only through the reviewed bootstrap flow.
        if root.kind.eq_ignore_ascii_case("bootstrap")
        {
            self.notes.push(format!(
                "{}: bootstrap root {} not mounted; install it with bootstrap-install",
                entry.id, root.source
            ));
            return Ok(());
        }
        // Resolve both ends the way a run does: a source outside the
        // mod's package or a target outside the game is refused.
        let (Ok(relative_source), Ok(relative_target)) = (
            path_from_package_root(&root.source),
            path_from_package_root(&root.target),
        ) else
        {
            self.notes.push(format!(
                "{}: root {} -> {} leaves the package or the game; not mounted",
                entry.id, root.source, root.target
            ));
            return Ok(());
        };
        let source = if relative_source.as_os_str().is_empty()
        {
            source_base.to_path_buf()
        }
        else
        {
            source_base.join(&relative_source)
        };
        let is_single_file = source.is_file();
        if !is_single_file && !source.is_dir()
        {
            self.notes.push(format!(
                "{}: source {} does not exist",
                entry.id,
                source.display()
            ));
            return Ok(());
        }
        let files = if is_single_file { vec![source.clone()] } else { collect_files_recursive(&source)? };
        let check = RunFileCheck {
            policy,
            game_root: self.game_root,
            source: &source,
            target_relative: &relative_target,
            single_file: is_single_file,
            include_runtime: false,
        };
        let mut copied = Vec::with_capacity(files.len());
        for file in &files
        {
            let route = run_file_decision(&check, file)?;
            if route.decision == RunFileDecision::Copy
            {
                copied.push(RunPlanPlacement {
                    mod_id: entry.id.clone(),
                    root: source.clone(),
                    source: file.clone(),
                    destination: route.destination,
                });
            }
        }
        let held_back = files.len().saturating_sub(copied.len());
        if held_back > 0 && is_single_file
        {
            self.notes.push(format!(
                "{}: {} not mounted; a run does not copy it",
                entry.id, root.source
            ));
            return Ok(());
        }
        if held_back > 0
        {
            self.notes.push(format!(
                "{}: {} mounted file by file; {held_back} file(s) a run does not copy are left out",
                entry.id, root.source
            ));
        }
        let is_whole_folder = !is_single_file && held_back == 0;
        let placed = PlacedRoot { entry, root, source: &source, relative_target: &relative_target, is_whole_folder };
        return self.place_files(&placed, &copied);
    }

    /// Add the files a run copies from one install root, each where the
    /// deployment strategy puts it.
    fn place_files(&mut self, placed: &PlacedRoot<'_>, copied: &[RunPlanPlacement]) -> Result<(), AppError>
    {
        let PlacedRoot { entry, root, source, relative_target, is_whole_folder } = *placed;
        let answers = ask_strategy(&self.strategy, self.game_root, copied)?;
        if !answers.skipped.is_empty()
        {
            self.notes.push(format!(
                "{}: {} file(s) not mounted; the game's deployment strategy leaves them out: {}",
                entry.id,
                answers.skipped.len(),
                first_names(&answers.skipped)
            ));
        }
        // A folder mounts whole only when every file in it appears at its own
        // path; otherwise the files that do are overlaid one by one.
        if is_whole_folder && answers.loose.len() == copied.len()
        {
            let mount = whole_folder_mount(WholeFolderMount {
                mod_id: &entry.id,
                load_order: entry.load_order,
                source,
                kind: &root.kind,
                declared_target: &root.target,
                relative_target,
            });
            self.overlay.push_mount(mount, answers.loose);
            return Ok(());
        }
        // A single-file root is overlaid where the run places it: under its
        // own name in its target folder.
        for (file, target) in answers.loose
        {
            self.overlay.push_file(VfsFile {
                mod_id: entry.id.clone(),
                load_order: entry.load_order,
                source: file.display().to_string(),
                target,
                kind: root.kind.clone(),
            });
        }
        // As in a run, after the root's own files: it may bring the archive.
        for (target, edit) in answers.edits
        {
            self.overlay.push_archive_edit(&entry.id, &target, edit);
        }
        return Ok(());
    }
}

/// The first few names of a list a note cannot hold whole.
fn first_names(names: &[String]) -> String
{
    let named: Vec<&str> = names.iter().take(NAMED_FILES).map(String::as_str).collect();
    let unnamed = names.len().saturating_sub(named.len());
    let named = named.join(", ");
    return if unnamed == 0 { named } else { format!("{named} and {unnamed} more") };
}
