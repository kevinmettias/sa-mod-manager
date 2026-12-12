
fn collect_save_set_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let sets_root = super::save_sets::save_sets_root(game_root);
    let objects = super::save_sets::save_objects_root(game_root);
    let Ok(entries) = fs::read_dir(&sets_root)
    else
    {
        return;
    };
    let mut damaged = Vec::new();
    let mut missing_artifacts = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_dir()
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            || entry.file_name().to_string_lossy() == "objects"
        {
            continue;
        }
        let index_path = path.join("index.json");
        let Ok(text) = read_capped(&index_path, MAX_CONTROL_FILE_BYTES)
        else
        {
            continue;
        };
        let Ok(index) = serde_json::from_str::<serde_json::Value>(&text)
        else
        {
            continue;
        };
        let set_name = index
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_else(|| {
                // Borrowed from the directory entry; kept alive by `path`.
                path.file_name().and_then(|name| name.to_str()).unwrap_or("set")
            });
        let Some(revisions) = index.get("revisions").and_then(serde_json::Value::as_array)
        else
        {
            continue;
        };
        for revision in revisions
        {
            scan_save_revision(
                RevisionScan {
                    revision,
                    set_name,
                    set_path: &path,
                    objects: &objects,
                },
                &mut missing_artifacts,
                &mut damaged,
            );
        }
    }
    if !missing_artifacts.is_empty()
    {
        findings.push(Finding {
            id: "saves.linked-artifact-missing".to_string(),
            severity: Severity::Warning,
            category: "saves".to_string(),
            title: "Linked experiment artifacts are missing".to_string(),
            detail: format!(
                "{} artifact(s) linked to save revisions no longer exist at their recorded \
                 path; experiment provenance cannot be verified. Re-link the artifact or \
                 restore it where its owning tool keeps it",
                missing_artifacts.len()
            ),
            evidence: missing_artifacts,
            suppressed: false,
            suggested_fix: Some("saves set link".to_string()),
        });
    }
    if damaged.is_empty()
    {
        return;
    }
    findings.push(Finding {
        id: "saves.objects-missing".to_string(),
        severity: Severity::Warning,
        category: "saves".to_string(),
        title: "Save history files are missing from storage".to_string(),
        detail: format!(
            "{} save file(s) in history have no stored object and no legacy copy; restoring those \
             revisions will refuse. Re-capture the set from live saves or keep a current backup",
            damaged.len()
        ),
        evidence: damaged,
        suppressed: false,
        suggested_fix: Some("saves set capture".to_string()),
    });
}

/// Record missing linked artifacts and damaged object references for a revision.
fn scan_save_revision(
    scan: RevisionScan<'_>,
    missing_artifacts: &mut Vec<String>,
    damaged: &mut Vec<String>,
)
{
    let RevisionScan {
        revision,
        set_name,
        set_path,
        objects,
    } = scan;
    let Some(id) = revision.get("id").and_then(serde_json::Value::as_str) else {
        return;
    };
    let revision_dir = set_path.join("revisions").join(id);
    if let Some(artifacts) = revision
        .get("linked_artifacts")
        .and_then(serde_json::Value::as_array)
    {
        for artifact in artifacts
        {
            let Some(artifact_path) = artifact
                .get("path")
                .and_then(serde_json::Value::as_str)
            else
            {
                continue;
            };
            if !Path::new(artifact_path).exists()
            {
                missing_artifacts.push(format!("{set_name}: {id} ({artifact_path})"));
            }
        }
    }
    let Some(roots) = revision.get("roots").and_then(serde_json::Value::as_array)
    else
    {
        return;
    };
    for (root_index, root) in roots.iter().enumerate()
    {
        let Some(files) = root.get("files").and_then(serde_json::Value::as_array)
        else
        {
            continue;
        };
        for file in files
        {
            let Some(sha) = file.get("sha256").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Some(relative) = file.get("path").and_then(serde_json::Value::as_str) else {
                continue;
            };
            if objects.join(safe_name(sha)).is_file()
            {
                continue;
            }
            let legacy = revision_dir
                .join("roots")
                .join(root_index.to_string())
                .join(relative);
            if legacy.is_file()
            {
                continue;
            }
            damaged.push(format!("{set_name}: {id} ({relative})"));
        }
    }
}

/// A version-history index entry whose snapshot directory is gone cannot be
/// rolled back to. Pruning reconciles these, but doctor should say so before a
/// user relies on the rollback target.
fn collect_version_history_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let library = state_directory(game_root).join("library");
    let Ok(entries) = fs::read_dir(&library)
    else
    {
        return;
    };
    let mut damaged = Vec::new();
    for entry in entries.flatten()
    {
        let versions = entry.path().join("versions");
        let index_path = versions.join("index.json");
        let Ok(text) = read_capped(&index_path, MAX_CONTROL_FILE_BYTES)
        else
        {
            continue;
        };
        let Ok(index) = serde_json::from_str::<serde_json::Value>(&text)
        else
        {
            continue;
        };
        let Some(items) = index.get("entries").and_then(serde_json::Value::as_array)
        else
        {
            continue;
        };
        let mod_id = entry.file_name().to_string_lossy().to_string();
        for item in items
        {
            let Some(key) = item.get("key").and_then(serde_json::Value::as_str) else {
                continue;
            };
            if !versions.join(key).join("source").is_dir()
            {
                damaged.push(format!("{mod_id}: {key}"));
            }
        }
    }
    if damaged.is_empty()
    {
        return;
    }
    findings.push(Finding {
        id: "updates.version-history-damaged".to_string(),
        severity: Severity::Warning,
        category: "updates".to_string(),
        title: "Captured versions are missing their snapshots".to_string(),
        detail: format!(
            "{} version history entr(ies) name a snapshot directory that is gone; rolling back to \
             them would fail. `update gc` reconciles the index",
            damaged.len()
        ),
        evidence: damaged,
        suppressed: false,
        suggested_fix: Some("update gc".to_string()),
    });
}

/// An interrupted managed save session is never left silent: recovery captures
/// the progress made in the game before restoring the pre-session live set.
fn collect_save_session_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(session) = super::save_session::active_session(game_root) else {
        return;
    };
    findings.push(Finding {
        id: "saves.interrupted".to_string(),
        severity: Severity::Warning,
        category: "saves".to_string(),
        title: "An interrupted managed save session was found".to_string(),
        detail: format!(
            "session {} (set {}, state {}) did not finish; run `saves session recover` to capture the progress made in the game and restore the previous live saves",
            session.session_id, session.save_set, session.state
        ),
        evidence: session
            .roots
            .iter()
            .map(|root| root.path.clone())
            .collect(),
        suppressed: false,
        suggested_fix: Some("saves session recover".to_string()),
    });
}

/// The installed game version and any enabled mod that explicitly declares it
/// unsupported. A heuristic/unconfirmed range warns; an explicit `block` range
/// is an error, matching preflight.
fn collect_game_compat_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(refresh) = super::game_compat::refresh_game_version(game_root) else {
        return;
    };
    let mut detail = format!("{} ({})", refresh.info.display, refresh.info.variant);
    if let Some(build) = refresh.info.build_id
    {
        detail.push_str(&format!("; steam build {build}"));
    }
    findings.push(Finding {
        id: "game-version".to_string(),
        severity: Severity::Info,
        category: "runtime".to_string(),
        title: "Installed game version".to_string(),
        detail,
        evidence: refresh.info.evidence.clone(),
        suppressed: false,
        suggested_fix: None,
    });
    if refresh.changed
    {
        findings.push(Finding {
            id: "game-version-changed".to_string(),
            severity: Severity::Warning,
            category: "compatibility".to_string(),
            title: "The game version changed since it was last recorded".to_string(),
            detail: format!(
                "{} -> {}; re-check mod compatibility",
                refresh
                    .previous_display
                    .clone()
                    .unwrap_or_else(|| "(unknown)".to_string()),
                refresh.info.display
            ),
            evidence: refresh.info.evidence.clone(),
            suppressed: false,
            suggested_fix: Some(
                "run `game version` and review `mod compat <id> --check`".to_string(),
            ),
        });
    }
    let profile_name = read_active_profile(game_root);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&profile_path) else {
        return;
    };
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        let evaluation =
            super::game_compat::evaluate_mod_game_compat(&config, &refresh.info);
        if evaluation.status
            != super::game_compat::GameCompatStatus::ExplicitIncompatible
        {
            continue;
        }
        let block =
            evaluation.policy.eq_ignore_ascii_case("block") && evaluation.explicit;
        findings.push(Finding {
            id: "mod-game-compat".to_string(),
            severity: if block
            {
                Severity::Error
            }
            else
            {
                Severity::Warning
            },
            category: "compatibility".to_string(),
            title: format!(
                "{} is incompatible with the installed game",
                config.id
            ),
            detail: evaluation.reason.clone(),
            evidence: evaluation
                .evidence
                .clone()
                .map(|evidence| vec![evidence])
                .unwrap_or_default(),
            suppressed: false,
            suggested_fix: Some(format!(
                "run `mod compat {} --check`, then override or disable the mod",
                config.id
            )),
        });
    }
}

/// Recorded bootstrap installs whose files changed or vanished. Uninstall
/// refuses in that state, so the user needs to know before they try.
fn collect_bootstrap_install_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    for install in collect_bootstrap_installs(game_root)
    {
        if install.in_progress
        {
            findings.push(Finding {
                id: "bootstrap-install-incomplete".to_string(),
                severity: Severity::Warning,
                category: "runtime".to_string(),
                title: "Bootstrap operation was interrupted".to_string(),
                detail: format!(
                    "bootstrap install `{}` never finished installing or uninstalling; the files it records are still recoverable.",
                    install.mod_id
                ),
                evidence: install
                    .files
                    .iter()
                    .filter(|file| file.state != "unchanged")
                    .take(EVIDENCE_LIMIT)
                    .map(|file| format!("{}: {}", file.state, file.destination))
                    .collect(),
                suppressed: false,
                suggested_fix: Some(format!(
                    "Run `bootstrap-uninstall {}` to restore the originals it recorded, then install again",
                    install.mod_id
                )),
            });
            continue;
        }
        let drifted = install.changed + install.missing;
        if drifted == 0
        {
            continue;
        }
        findings.push(Finding {
            id: "bootstrap-install-drift".to_string(),
            severity: Severity::Warning,
            category: "runtime".to_string(),
            title: "Bootstrap-installed files changed or missing".to_string(),
            detail: format!(
                "bootstrap install `{}` has {drifted} file(s) changed or missing since it was installed; uninstall will refuse until they are addressed.",
                install.mod_id
            ),
            evidence: install
                .files
                .iter()
                .filter(|file| file.state != "unchanged")
                .take(EVIDENCE_LIMIT)
                .map(|file| format!("{}: {}", file.state, file.destination))
                .collect(),
            suppressed: false,
            suggested_fix: Some(format!(
                "Reinstall with `bootstrap-install {}` or restore the files and run `bootstrap-uninstall {}`",
                install.mod_id, install.mod_id
            )),
        });
    }
}

/// A trash batch left mid-move holds the only copy of the paths it moved.
/// Emptying the trash skips it, so the user needs to know to restore it.
fn collect_trash_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(batches) = super::trash::list_trash(game_root) else
    {
        return;
    };
    for batch in batches.iter().filter(|batch| batch.in_progress)
    {
        findings.push(Finding {
            id: "trash-batch-incomplete".to_string(),
            severity: Severity::Warning,
            category: "trash".to_string(),
            title: "A trash batch was interrupted".to_string(),
            detail: format!(
                "trash batch `{}` records {} path(s) whose move or restore did not finish; emptying the trash will not touch it.",
                batch.name,
                batch.entries.len()
            ),
            evidence: batch
                .entries
                .iter()
                .take(EVIDENCE_LIMIT)
                .map(|entry| entry.original.clone())
                .collect(),
            suppressed: false,
            suggested_fix: Some(format!(
                "Run `trash restore {}` to move the recorded paths back",
                batch.name
            )),
        });
    }
}
