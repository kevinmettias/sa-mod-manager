//! Findings about records the manager keeps: version history, bootstrap installs, trash batches, state backups and in-place packages.

use super::{Path, Finding, state_directory, fs, read_capped, MAX_CONTROL_FILE_BYTES, Severity, collect_bootstrap_installs, EVIDENCE_LIMIT, read_active_profile, collect_local_packages, FindingDraft};

/// A version-history index entry whose snapshot directory is gone cannot be
/// rolled back to. Pruning reconciles these, but doctor should say so before a
/// user relies on the rollback target.
pub(super) fn collect_version_history_findings(game_root: &Path, findings: &mut Vec<Finding>)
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
        install_from: None,
        suggested_fix: Some("update gc".to_string()),
    });
}

/// Recorded bootstrap installs whose files changed or vanished. Uninstall
/// refuses in that state, so the user needs to know before they try.
pub(super) fn collect_bootstrap_install_findings(game_root: &Path, findings: &mut Vec<Finding>)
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
                install_from: None,
                suggested_fix: Some(format!(
                    "Run `bootstrap-uninstall {}` to restore the originals it recorded, then install again",
                    install.mod_id
                )),
            });
            continue;
        }
        let drifted = install.changed.saturating_add(install.missing);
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
            install_from: None,
            suggested_fix: Some(format!(
                "Reinstall with `bootstrap-install {}` or restore the files and run `bootstrap-uninstall {}`",
                install.mod_id, install.mod_id
            )),
        });
    }
}

/// A trash batch left mid-move holds the only copy of the paths it moved.
/// Emptying the trash skips it, so the user needs to know to restore it.
pub(super) fn collect_trash_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(batches) = super::super::trash::list_trash(game_root) else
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
            install_from: None,
            suggested_fix: Some(format!(
                "Run `trash restore {}` to move the recorded paths back",
                batch.name
            )),
        });
    }
}

/// Incomplete or unreadable control-state snapshots. A corrupt snapshot is not
/// automatically deleted; the finding names the id so the user can inspect the
/// evidence or choose another snapshot.
pub(super) fn collect_state_backup_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(backups) = super::super::state_backup::list_state_backups(
        super::super::state_backup::StateBackupTarget::Game(game_root),
    ) else {
        return;
    };
    for backup in backups
        .into_iter()
        .filter(|backup| backup.in_progress || backup.error.is_some())
        .take(EVIDENCE_LIMIT)
    {
        let detail = backup
            .error
            .clone()
            .unwrap_or_else(|| "the snapshot did not finish writing".to_string());
        findings.push(Finding {
            id: "state-backup-incomplete".to_string(),
            severity: Severity::Warning,
            category: "backup".to_string(),
            title: "A control-state snapshot is incomplete".to_string(),
            detail: format!(
                "state backup `{}` is not restorable: {detail}",
                backup.id
            ),
            evidence: vec![backup.id.clone()],
            suppressed: false,
            install_from: None,
            suggested_fix: Some(
                "Choose another snapshot with `backup list`, or create a fresh one with `backup create`"
                    .to_string(),
            ),
        });
    }
}

/// Warning for an in-place package whose recorded source folder has vanished:
/// the plan cannot read it, so the run would silently miss that content.
pub(super) fn collect_local_package_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let Ok(packages) = collect_local_packages(game_root, &profile) else {
        return;
    };
    for package in packages.iter().filter(|package| !package.source_exists)
    {
        FindingDraft::new(
            "local-packages",
            &format!("local-packages.{}.source-missing", package.id),
            if package.enabled { Severity::Warning } else { Severity::Info },
            &format!("The folder of {} is gone", package.id),
        )
        .detail(if package.enabled
        {
            "This mod is used where it lies, and its folder no longer exists: a run of this profile goes without it."
        }
        else
        {
            "This mod is used where it lies, and its folder no longer exists. It is off in this profile, so a run does not miss it."
        })
        .evidence(vec![package.source.clone()])
        .fix("Link or import it again, or take it out of the library with `mod remove`.")
        .push(findings);
    }
}
