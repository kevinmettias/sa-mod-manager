
impl SanAndreasModUi
{
    pub(super) fn analyze_package(&mut self, ctx: &egui::Context)
    {
        let trimmed_package = self.inputs.import_path.trim();
        let package = PathBuf::from(trimmed_package);
        if package.as_os_str().is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let game_root = self.game_root();
        let deep = self.inputs.deep_inspect;
        // Hand the password to the 7-Zip backend for this process only. It is
        // never written to disk or logs.
        if self.inputs.archive_password.is_empty()
        {
            clear_archive_password();
        }
        else
        {
            set_archive_password(self.inputs.archive_password.clone());
        }
        // Listing/reading an archive can be slow; run it off the UI thread.
        self.spawn_task(ctx, "reviewing package", move || {
            let analysis_result = analyze_package_with_options(
                &package,
                &game_root,
                AnalyzeOptions {
                    deep,
                },
            );
            TaskResult::Analyze(analysis_result.map(Box::new))
        });
    }

    /// Approve the imported `mod.json` for the package under review so a shape
    /// that requires review can run. Writes only the `review` field.
    pub(super) fn approve_reviewed_mod(&mut self)
    {
        let package = self.inputs.import_path.trim();
        if package.is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let mod_id = import_mod_id(&self.game_root(), &PathBuf::from(package));
        match set_mod_config_review(&self.game_root(), &mod_id, "approved")
        {
            Ok(path) => self.record_review_approval(&mod_id, &path),
            Err(err) => self.record_error(err),
        }
    }

    fn record_review_approval(&mut self, mod_id: &str, path: &Path)
    {
        self.last_error = None;
        self.status = format!("approved review for {mod_id}");
        self.summaries.analysis = Some(format!(
            "{}; review approved ({})",
            self.summaries.analysis.take().unwrap_or_default(),
            path.display()
        ));
        self.refresh();
    }

    pub(super) fn apply_analysis(&mut self, result: Result<PackageReport, AppError>)
    {
        match result
        {
            Ok(report) => self.after_analysis_success(report),
            Err(err) => {
                self.readme_proposals.clear();
                self.summaries.analysis = None;
                self.record_error(err);
            }
        }
    }
    fn after_analysis_success(&mut self, report: PackageReport)
    {
        self.last_error = None;
        self.readme_proposals = readme_proposals_from_report(&report);
        let nested = if report.nested.is_empty()
        {
            String::new()
        }
        else
        {
            format!(", {} nested archives", report.nested.len())
        };
        self.summaries.analysis = Some(format!(
            "{} entries, {} install candidates, {} readmes, {} readme proposals, {} risks{}",
            report.entries.len(),
            report.install_candidates.len(),
            report.readmes.len(),
            self.readme_proposals.len(),
            report.risks.len(),
            nested
        ));
        self.status = format!(
            "{} entries, {} install candidates, {} readmes, {} risks{}",
            report.entries.len(),
            report.install_candidates.len(),
            report.readmes.len(),
            report.risks.len(),
            nested
        );
    }
}

impl SanAndreasModUi
{
    /// The `mod.json` for the package currently under review, if that package has
    /// been imported into the library. `None` when no package is entered.
    pub(super) fn reviewed_mod_config_path(&self) -> Option<PathBuf>
    {
        let package = self.inputs.import_path.trim();
        if package.is_empty()
        {
            return None;
        }
        let id = import_mod_id(&self.game_root(), &PathBuf::from(package));
        return Some(
            state_directory(&self.game_root())
                .join("mods")
                .join(id)
                .join("mod.json"),
        );
    }

    /// Promote a readme "copy source -> target" proposal into a real install root
    /// on the imported mod's config. This is how a below-auto-threshold proposal
    /// (needs-review / warning) gets applied without hand-editing JSON.
    pub(super) fn accept_readme_proposal(&mut self, proposal: &ReadmeProposal)
    {
        let Some(config_path) = self.reviewed_mod_config_path() else {
            self.status = "review a package before accepting a proposal".to_string();
            return;
        };
        if !config_path.exists()
        {
            self.status = "import this package to the library first, then accept".to_string();
            return;
        }
        let (Some(source), Some(target)) = (&proposal.source, &proposal.target) else {
            self.status = "this proposal has no concrete source and target to apply".to_string();
            return;
        };
        let game_root = self.game_root();
        let package_id = import_mod_id(&game_root, &PathBuf::from(self.inputs.import_path.trim()));
        let root = readme_copy_install_root(ReadmeCopyInstallRoot {
            source,
            target,
            package_id: &package_id,
            game_root: &game_root,
        });
        // Gate the one-click accept through the same containment check the manual
        // editor uses, so a garbled readme source cannot land an escaping path in
        // the config that only fails much later at install time.
        if let Err(err) = validate_install_root(&root)
        {
            self.record_error(err);
            return;
        }
        match append_mod_config_install_root(&config_path, &root)
        {
            Ok(true) => self.set_action_result(
                "added install root from readme",
                Ok(format!("{} -> {}", root.source, root.target)),
            ),
            Ok(false) => self.status = "that install root is already in the mod config".to_string(),
            Err(err) => self.record_error(err),
        }
    }
}

fn readme_proposals_from_report(report: &PackageReport) -> Vec<ReadmeProposal>
{
    // Resolve the thresholds once, then classify every instruction against them.
    let thresholds = crate::settings::ReadmeThresholds::from_settings();
    return report
        .readme_instructions
        .iter()
        .map(|instruction| readme_proposal_from_instruction(instruction, thresholds))
        .collect();
}

fn readme_proposal_from_instruction(
    instruction: &ReadmeInstruction,
    thresholds: crate::settings::ReadmeThresholds,
) -> ReadmeProposal
{
    let source = instruction.source.as_deref().unwrap_or("unknown source");
    let target = instruction.target.as_deref().unwrap_or("unknown target");
    return ReadmeProposal {
        action: instruction.action.to_string(),
        proposed_install: format!("{source} -> {target}"),
        evidence: instruction.text.clone(),
        source_readme: instruction.source_readme.clone(),
        line_number: instruction.line_number,
        confidence: instruction.confidence,
        review_state: readme_proposal_state(instruction, thresholds),
        normalized_text: instruction.normalized_text.clone(),
        reasons: instruction.confidence_reasons.clone(),
        source: instruction.source.clone(),
        target: instruction.target.clone(),
    };
}

fn readme_proposal_state(
    instruction: &ReadmeInstruction,
    thresholds: crate::settings::ReadmeThresholds,
) -> ReadmeProposalState
{
    return if matches!(instruction.action, ReadmeAction::Copy) && instruction.confidence >= thresholds.auto
    {
        ReadmeProposalState::AutoSelected
    }
    else if instruction.confidence >= thresholds.review
    {
        ReadmeProposalState::NeedsReview
    }
    else
    {
        ReadmeProposalState::WarningOnly
    };
}

fn materialize_and_launch_profile(
    request: LaunchProfileRequest<'_>,
) -> Result<(ActiveRun, std::process::Child), AppError>
{
    let LaunchProfileRequest {
        game_root,
        profile,
        activate,
        variant,
        force,
    } = request;
    let (mut launch_args, launch_env) = profile_launch_settings(game_root, profile)?;
    // Fail closed before materializing: a single-player profile needs a
    // verified offline launch, which the adapter either supplies or the gate
    // refuses.
    let online_policy = profile_online_policy(game_root, profile)?;
    let online_launch_gate_value = online_launch_gate(game_root, profile, online_policy);
    launch_args.extend(online_launch_gate_value?);
    let fallback_variant = profile_variant(game_root, profile)?;
    let variant = variant
        .map(str::to_string)
        .or(fallback_variant);
    let fallback_launcher = profile_launch_executable(game_root, profile)?;
    let launcher = crate::settings::selected_launcher()
        .map(str::to_string)
        .or(fallback_launcher);
    // Fail before materializing when the chosen variant/launcher cannot resolve;
    // otherwise the whole profile is copied and only then the launch fails.
    if game_executable_path_for_launch(game_root, variant.as_deref(), launcher.as_deref())?
        .is_none()
    {
        return Err(AppError::Usage(format!(
            "game executable not found under {}",
            game_root.display()
        )));
    }
    // Hold the run lock across materialization *and* the game session, matching
    // `prepare-run --launch`. The lock moves into ActiveRun on success.
    let run_lock = acquire_run_lock(game_root)?;
    return launch_prepared_profile(PreparedLaunch {
        game_root,
        profile,
        activate,
        force,
        launch_args,
        launch_env,
        variant,
        launcher,
        run_lock,
    });
}

/// Everything a locked UI launch needs after the executable checks passed.
struct PreparedLaunch<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    activate: bool,
    force: bool,
    launch_args: Vec<String>,
    launch_env: BTreeMap<String, String>,
    variant: Option<String>,
    launcher: Option<String>,
    run_lock: RunLock,
}

/// Materialize, record and launch under the run lock, moving the lock into the
/// active run on success.
fn launch_prepared_profile(
    prepared: PreparedLaunch<'_>,
) -> Result<(ActiveRun, std::process::Child), AppError>
{
    let PreparedLaunch {
        game_root,
        profile,
        activate,
        force,
        launch_args,
        launch_env,
        variant,
        launcher,
        run_lock,
    } = prepared;
    let journal = materialize_profile_for_run_preflighted_with_force(
        game_root,
        profile,
        if activate
        {
            Activation::Activate
        }
        else
        {
            Activation::LeaveInactive
        },
        ForceMode::from_force(force),
    )?;
    let launch_args = launch_arguments_after_run(game_root, profile, launch_args);
    // Record the pending run first, before anything slower: it is how a later
    // session finds and cleans this run if this one dies. Without it the
    // materialization must not stay in the game folder untracked.
    if let Err(record_error) = remember_pending_run(game_root, &journal, None)
    {
        return Err(match rollback_journal(&journal, game_root)
        {
            Ok(()) => record_error.context("record the pending run; the profile was rolled back"),
            Err(rollback_error) => AppError::Usage(format!(
                "could not record the pending run ({record_error}) and the rollback also failed: {rollback_error}; journal: {}",
                journal.display()
            )),
        });
    }
    // The materialization already recorded the run in the deploy history.
    // Capture the saves before the session starts. The manual button exists, but
    // a launch must not depend on remembering it; the snapshot is taken only
    // after materialization succeeded, and unchanged saves reuse the newest one.
    let save_policy = resolve_save_policy(game_root, profile, &SavePolicyOverrides::default());
    if let Err(err) = snapshot_saves(game_root, profile, &save_policy, "launch")
    {
        log_warn!("save snapshot failed (continuing): {err}");
    }
    let started_unix = unix_now();
    return match launch_game_executable_with_launcher(GameLaunch {
        game_root,
        variant: variant.as_deref(),
        launcher: launcher.as_deref(),
        args: &launch_args,
        env: &launch_env,
    })
    {
        Ok(child) => {
            // The game is running: never drop its handle (and the run lock)
            // over a failed record update. The record without a pid remains,
            // and this session keeps watching the child, which is what keeps
            // Clean from rolling back under the game.
            if let Err(err) = remember_pending_run(game_root, &journal, Some(child.id()))
            {
                log_warn!("could not record the game's pid for the pending run: {err}");
            }
            let active = ActiveRun {
                txid: txid_from_journal(&journal),
                journal,
                profile: profile.to_string(),
                launch_args,
                started_unix,
                _run_lock: Some(run_lock),
            };
            Ok((active, child))
        }
        Err(launch_error) => {
            // The executable never started: record a launch-failed outcome so
            // this rolled-back attempt is not later counted as a run.
            record_launch_failed_outcome(LaunchFailedOutcomeContext {
                game_root,
                journal: &journal,
                profile,
                launch_args: &launch_args,
                started_unix,
            });
            let rollback_result = rollback_journal(&journal, game_root)
                .and_then(|_| forget_pending_run(game_root, &journal));
            match rollback_result
            {
                Ok(()) => Err(launch_error),
                Err(rollback_error) => Err(AppError::Usage(format!(
                    "failed to launch game: {launch_error}; rollback also failed: {rollback_error}; journal: {}",
                    journal.display()
                ))),
            }
        }
    };
}

/// A profile to materialize and launch.
struct LaunchProfileRequest<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    activate: bool,
    variant: Option<&'a str>,
    force: bool,
}

/// The arguments a UI launch passes once the run has materialized `profile`:
/// the managed ModLoader profile the run wrote is activated the same way
/// `prepare-run --launch` activates it.
fn launch_arguments_after_run(game_root: &Path, profile: &str, mut launch_args: Vec<String>) -> Vec<String>
{
    crate::planning::add_modloader_profile_argument(game_root, profile, &mut launch_args);
    return launch_args;
}

fn remember_pending_run(
    game_root: &Path,
    journal: &Path,
    pid: Option<u32>,
) -> Result<(), AppError>
{
    let dir = pending_runs_directory(game_root);
    fs::create_dir_all(&dir)?;
    let path = pending_record_path(game_root, journal);
    let mut text = format!("journal={}\n", journal.display());
    if let Some(pid) = pid
    {
        text.push_str(&format!("pid={pid}\n"));
        // The id alone can later name another program; its creation
        // fingerprint tells the game apart from one given its id after it.
        if let Some(start) = crate::game_launch::program_start_ticks(pid)
        {
            text.push_str(&format!("pid_start={start}\n"));
        }
    }
    text.push_str(&format!("created_unix={}\n", unix_now()));
    write_text_atomic(&path, &text)?;
    return Ok(());
}

fn record_launch_failed_outcome(context: LaunchFailedOutcomeContext<'_>)
{
    let finished_unix = unix_now();
    let outcome = RunOutcome {
        version: 1,
        txid: txid_from_journal(context.journal),
        profile: context.profile.to_string(),
        result: RUN_RESULT_LAUNCH_FAILED.to_string(),
        exit_code: None,
        duration_ms: Some(
            finished_unix
                .saturating_sub(context.started_unix)
                .saturating_mul(MILLISECONDS_PER_SECOND),
        ),
        launch_args: context.launch_args.to_vec(),
        started_unix: context.started_unix,
        finished_unix,
    };
    if let Err(err) = write_run_outcome(&state_directory(context.game_root), &outcome)
    {
        log_warn!("could not record launch-failed outcome: {err}");
    }
}

struct LaunchFailedOutcomeContext<'a>
{
    game_root: &'a Path,
    journal: &'a Path,
    profile: &'a str,
    launch_args: &'a [String],
    started_unix: u64,
}

/// Mark a pending run whose launched process exited while the game may run on
/// in another process (a launcher, a Steam or Rockstar restart): the watcher
/// keeps it while the game runs, or for the grace period it needs to appear.
fn mark_pending_run_handed_off(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    let path = pending_record_path(game_root, journal);
    let mut text = read_capped(&path, README_ACCEPT_MAX_BYTES)?;
    if !text.ends_with('\n')
    {
        text.push('\n');
    }
    text.push_str(&format!("handed_off_unix={}\n", unix_now()));
    write_text_atomic(&path, &text)?;
    return Ok(());
}

fn cleanup_journal_for_game_root(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    return validate_pending_journal(game_root, journal)
        .and_then(|_| rollback_journal_with_options(journal, game_root, RollbackOptions::after_play()))
        .and_then(|_| forget_pending_run(game_root, journal));
}
