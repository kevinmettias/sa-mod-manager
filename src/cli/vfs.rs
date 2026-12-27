//! `vfs status|plan|probe|launch`: the virtual file system deployment.

use crate::prelude::{AppError, collect_vfs_mount_plan, ForceMode, launch_profile_via_vfs, PathBuf, probe_vfs_provider, read_active_profile, safe_name, vfs_provider_status, VfsLaunchOptions};
use super::{usage_error, print_json_report, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

/// The parsed options one VFS subcommand runs on.
pub(super) struct VfsCommandOptions
{
    pub(super) vfs_save_set: Option<String>,
    pub(super) profile: Option<String>,
    pub(super) json: bool,
    pub(super) accept_live: bool,
    pub(super) allow_cloud: bool,
    pub(super) verify: bool,
    pub(super) allow_existing_writes: bool,
    pub(super) shared: bool,
    pub(super) game_root: PathBuf,
    /// Override the profile's preflight blockers, as `prepare-run --force` does.
    pub(super) force: ForceMode,
}

/// One `vfs status` invocation.
pub(super) fn vfs_status(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;

            if profile.is_some()
            {
                return Err(usage_error("vfs status takes no profile"));
            }
            let status = vfs_provider_status();
            if json
            {
                print_json_report(&status)?;
                return Ok(());
            }
            println!("provider: {}", status.path);
            println!("available: {}", status.available);
            println!(
                "abi: {} (expected {})",
                status
                    .abi_version
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
                status.expected_abi
            );
            println!(
                "sha256: {}",
                status.sha256.as_deref().unwrap_or("(unknown)")
            );
            println!(
                "capabilities: mount={} launch={} write_isolation={}",
                status.mount_supported,
                status.launch_supported,
                status.write_isolation_supported
            );
            if let Some(reason) = &status.reason
            {
                println!("reason: {reason}");
            }
            println!(
                "the provider is optional; native and copy-on-write deployments remain available"
            );
            return Ok(());

}

/// One `vfs launch` invocation.
pub(super) fn vfs_launch(options: VfsCommandOptions) -> Result<(), AppError>
{
    let vfs_save_set = options.vfs_save_set;
    let profile = options.profile;
    let json = options.json;
    let accept_live = options.accept_live;
    let allow_cloud = options.allow_cloud;
    let verify = options.verify;
    let allow_existing_writes = options.allow_existing_writes;
    let shared = options.shared;
    let game_root = options.game_root;
    crate::logging::open_for_game_root(&game_root);

            let profile_name = profile
                .ok_or_else(|| usage_error("vfs launch needs a profile"))?;
            if shared && vfs_save_set.is_some()
            {
                return Err(usage_error(
                    "--shared cannot be combined with --save-set",
                ));
            }
            let report = launch_profile_via_vfs(
                &game_root,
                &profile_name,
                VfsLaunchOptions {
                    accept_live,
                    allow_cloud,
                    verify,
                    allow_existing_writes,
                    manage_saves: !shared,
                    save_set: vfs_save_set,
                    force: options.force,
                },
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!("provider: {}", report.provider);
            println!("profile: {}", report.profile);
            println!("pid: {}", report.pid);
            println!("exit code: {}", report.exit_code);
            println!(
                "mounts: {} directory, {} file overlay(s), {} edited archive(s)",
                report.directory_mounts, report.file_overlays, report.edited_archives
            );
            println!("overwrite: {}", report.overwrite_root);
            println!("provider log: {}", report.provider_log);
            println!(
                "write isolation: {}",
                report.write_isolation_supported
            );
            if let Some(revision) = &report.managed_save_revision
            {
                println!(
                    "save session: captured {revision}; live restored: {}",
                    report.live_restored.unwrap_or(false)
                );
            }
            for line in &report.drift
            {
                println!("drift: {line}");
            }
            for note in &report.notes
            {
                println!("note: {note}");
            }
            return Ok(());

}

/// One `vfs probe` invocation.
pub(super) fn vfs_probe(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;
    let game_root = options.game_root;

            if profile.is_some()
            {
                return Err(usage_error("vfs probe takes no profile"));
            }
            let report = probe_vfs_provider(&game_root)?;
            if json
            {
                print_json_report(&report)?;
            }
            else
            {
                println!("provider: {}", report.provider);
                println!("mount: {}", report.mount_ok);
                println!("pid: {}", report.launch_pid);
                println!("exit code: {}", report.exit_code);
                println!("virtual read: {}", report.virtual_read_ok);
                println!("virtual read (32-bit): {}", report.virtual_read_32bit);
                println!("write isolation: {}", report.write_isolation_ok);
                println!("provider log: {}", report.provider_log);
                if let Some(detail) = &report.detail
                {
                    println!("detail: {detail}");
                }
            }
            if !report.virtual_read_ok
            {
                return Err(AppError::Tool(
                    report
                        .detail
                        .unwrap_or_else(|| "the virtual file was not visible".to_string()),
                ));
            }
            return Ok(());

}

/// One `vfs plan` invocation.
pub(super) fn vfs_plan(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;
    let game_root = options.game_root;

            let profile_name = profile.unwrap_or_else(|| read_active_profile(&game_root));
            let plan = collect_vfs_mount_plan(&game_root, &profile_name)?;
            if json
            {
                print_json_report(&plan)?;
                return Ok(());
            }
            println!("profile: {}", plan.profile);
            println!(
                "mounts: {} directory, {} file, {} edited archive(s)",
                plan.mounts.len(),
                plan.files.len(),
                plan.archives.len()
            );
            for mount in &plan.mounts
            {
                println!(
                    "  {} [{}]: {} -> {}",
                    mount.mod_id, mount.kind, mount.source, mount.target
                );
            }
            for file in &plan.files
            {
                println!(
                    "  {} [{} file]: {} -> {}",
                    file.mod_id, file.kind, file.source, file.target
                );
            }
            for archive in &plan.archives
            {
                println!("  edited copy of {} -> {}", archive.archive, archive.target);
                for edit in &archive.edits
                {
                    println!("    {}: {} -> entry {}", edit.mod_id, edit.payload, edit.entry);
                }
            }
            for note in &plan.notes
            {
                println!("note: {note}");
            }
            println!(
                "this is the overlay plan only; no provider mounted or launched anything"
            );
            return Ok(());

}

pub(super) fn handle_vfs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("vfs needs a subcommand; try `vfs status`"))?;
    let mut json = false;
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut verify = true;
    let mut allow_existing_writes = false;
    let mut shared = false;
    let mut force = false;
    let mut vfs_save_set: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--no-verify" => verify = false,
            "--allow-existing-writes" => allow_existing_writes = true,
            "--shared" => shared = true,
            "--force" => force = true,
            "--save-set" =>
            {
                vfs_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-set requires a name"))?,
                );
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("vfs takes at most one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    return match subcommand.as_str()
    {
        "status" => vfs_status(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        "launch" => vfs_launch(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        "probe" => vfs_probe(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        "plan" => vfs_plan(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown vfs subcommand `{other}`; expected status, plan, probe or launch"
            )))
        }
    };
}
