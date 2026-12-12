
impl SanAndreasModUi
{

    pub(super) fn start_managed_launch(
        &mut self,
        ctx: &egui::Context,
        request: ManagedLaunchRequest,
    )
    {
        let game_root = self.game_root();
        let profile = request.profile;
        let profile_name = profile.clone();
        let save_set = request.save_set;
        let save_set_label = save_set.clone();
        let adapter = request.adapter;
        let roots = request.roots;
        let accept_external = request.accept_external;
        let allow_cloud = request.allow_cloud;
        let warnings = request.warnings;
        let status_warnings = warnings.clone();
        let backend = request.backend;
        let native = request.native;
        let status_subject = match backend
        {
            ManagedBackend::Environment =>
            {
                format!("the isolated environment for {profile_name}")
            }
            ManagedBackend::Native => format!("{profile_name} natively"),
        };
        let (built, stale) = self
            .environment
            .as_ref()
            .filter(|(name, _)| name == &profile)
            .map(|(_, status)| (status.built, status.stale))
            .unwrap_or((false, false));
        let build_mode = if !built
        {
            Some(false)
        }
        else if stale
        {
            Some(true)
        }
        else
        {
            None
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<ManagedLaunchReport, AppError> {
                let sources: Vec<SaveRootSource<'_>> = roots
                    .iter()
                    .map(|(label, path)| SaveRootSource {
                        label: label.as_str(),
                        path: path.as_path(),
                    })
                    .collect();
                match backend
                {
                    ManagedBackend::Environment =>
                    {
                        match build_mode
                        {
                            Some(true) => {
                                rebuild_environment(&game_root, &profile)?;
                            }
                            Some(false) => {
                                build_environment(&game_root, &profile)?;
                            }
                            None => {}
                        }
                        let outcome = run_managed_save_session(
                            BeginSaveSession {
                                game_root: &game_root,
                                save_set: &save_set,
                                revision: None,
                                profile: &profile,
                                adapter: adapter.as_deref(),
                                backend: "environment",
                                roots: &sources,
                                accept_external,
                                allow_cloud,
                            },
                            |session_id| {
                                let report = launch_environment_with_pid_hook(
                                    &game_root,
                                    &profile,
                                    LaunchWait::Wait,
                                    |pid| {
                                        record_session_game_pid(
                                            &game_root,
                                            session_id,
                                            pid,
                                        )
                                    },
                                )?;
                                record_session_game_exit(
                                    &game_root,
                                    session_id,
                                    report.exit_code.map(i64::from),
                                );
                                Ok(report)
                            },
                        )?;
                        Ok(ManagedLaunchReport {
                            launch: outcome.run.map(ManagedLaunchOutcome::Environment),
                            ended: outcome.ended,
                            warnings,
                        })
                    }
                    ManagedBackend::Native =>
                    {
                        let native = native.unwrap_or_default();
                        let outcome = run_managed_save_session(
                            BeginSaveSession {
                                game_root: &game_root,
                                save_set: &save_set,
                                revision: None,
                                profile: &profile,
                                adapter: adapter.as_deref(),
                                backend: "native",
                                roots: &sources,
                                accept_external,
                                allow_cloud,
                            },
                            |session_id| {
                                return run_native_session_launch(&game_root, &profile, &native, session_id);
                            },
                        )?;
                        Ok(ManagedLaunchReport {
                            launch: outcome.run.map(|(pid, exit_code)| {
                                ManagedLaunchOutcome::Native {
                                    pid,
                                    exit_code,
                                }
                            }),
                            ended: outcome.ended,
                            warnings,
                        })
                    }
                }
            })();
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.launch.managed = Some(receiver);
        let mut status = format!(
            "launching {status_subject} with managed saves ({save_set_label})…"
        );
        if !status_warnings.is_empty()
        {
            status.push_str(&format!(" warning: {}", status_warnings.join("; ")));
        }
        self.status = status;
    }
}

/// One native launch inside a managed save session: materialize the profile,
/// start the game, wait for it (and any game it handed off to), and clean the
/// run up. Returns the launched
/// process id and its exit code.
fn run_native_session_launch(
    game_root: &Path,
    profile: &str,
    native: &NativeLaunchSettings,
    session_id: &str,
) -> Result<(u32, Option<i32>), AppError>
{
    let (active, mut child) = materialize_and_launch_profile(LaunchProfileRequest {
        game_root,
        profile,
        activate: native.activate,
        variant: native.variant.as_deref(),
        force: native.force,
    })?;
    let launched = std::time::Instant::now();
    let pid = child.id();
    if let Err(err) = record_session_game_pid(game_root, session_id, pid)
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }
    let status = child
        .wait()
        .with_context(|| format!("wait for game process {pid}"))?;
    record_session_game_exit(game_root, session_id, status.code().map(i64::from));
    record_native_run_outcome(game_root, &active, &status);
    // The process started may have handed the game off (a launcher, a game
    // Steam or the Rockstar launcher restarts) and exited while the game runs
    // on; its mods stay until that game has closed too.
    crate::game_launch::wait_for_handed_off_game(game_root, launched.elapsed());
    let cleanup = cleanup_journal_for_game_root(game_root, &active.journal);
    drop(active);
    cleanup?;
    return Ok((pid, status.code()));
}
