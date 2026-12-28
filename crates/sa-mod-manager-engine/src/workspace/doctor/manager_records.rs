//! Findings about records the manager keeps: version history, bootstrap installs, trash batches, state backups and in-place packages.

use super::{Path, Finding, state_directory, fs, read_capped, MAX_CONTROL_FILE_BYTES, Severity, collect_bootstrap_installs, EVIDENCE_LIMIT, read_active_profile, collect_local_packages, FindingDraft};
use super::in_words::counted;
use super::super::state_backup::StateBackupEntry;
use crate::prelude::unix_now;
use crate::reporting::local_datetime;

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
        title: "Earlier versions of mods are missing".to_string(),
        detail: format!(
            "The files of {} are gone, so you cannot go back to {}.",
            counted(damaged.len(), "earlier version", "earlier versions"),
            if damaged.len() == 1 { "it" } else { "them" }
        ),
        evidence: damaged,
        suppressed: false,
        put_aside: false,
        fact: None,
        install_from: None,
        suggested_fix: Some("Take them off the list with `update gc`.".to_string()),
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
                title: format!("The loader files of {} are only partly in place", install.mod_id),
                detail: "Putting them into the game folder, or taking them out again, was interrupted. What was there before is kept.".to_string(),
                evidence: install
                    .files
                    .iter()
                    .filter(|file| file.state != "unchanged")
                    .take(EVIDENCE_LIMIT)
                    .map(|file| format!("{}: {}", file.state, file.destination))
                    .collect(),
                suppressed: false,
                put_aside: false,
                fact: None,
                install_from: None,
                suggested_fix: Some(format!(
                    "Bring back what was there before, and then install them again: \"Loader files in the game folder\" on the Health page, or `bootstrap-uninstall {}`.",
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
            title: format!("{} changed or missing", counted(drifted, &format!("loader file of {} is", install.mod_id), &format!("loader files of {} are", install.mod_id))),
            detail: "They were put into the game folder and are no longer as they were then. Until that is put right they cannot be taken out again.".to_string(),
            evidence: install
                .files
                .iter()
                .filter(|file| file.state != "unchanged")
                .take(EVIDENCE_LIMIT)
                .map(|file| format!("{}: {}", file.state, file.destination))
                .collect(),
            suppressed: false,
            put_aside: false,
            fact: None,
            install_from: None,
            suggested_fix: Some(format!(
                "Install them again with `bootstrap-install {}`, or put the files back as they were and take them out with `bootstrap-uninstall {}`.",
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
            title: "Moving files to the trash was interrupted".to_string(),
            detail: format!(
                "{}, and the trash may have the only copy. Emptying the trash leaves that alone.",
                counted(batch.entries.len(), "file or folder may not be where it belongs", "files or folders may not be where they belong")
            ),
            evidence: batch
                .entries
                .iter()
                .take(EVIDENCE_LIMIT)
                .map(|entry| entry.original.clone())
                .collect(),
            suppressed: false,
            put_aside: false,
            fact: None,
            install_from: None,
            suggested_fix: Some(format!(
                "Bring them back: \"Trash\" on the Health page, or `trash restore {}`.",
                batch.name
            )),
        });
    }
}

/// Incomplete or unreadable control-state snapshots that no whole one follows:
/// what they were to keep is kept nowhere. An older one says nothing about the
/// state now, and one made in the last minute may still be being written.
pub(super) fn collect_state_backup_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(backups) = super::super::state_backup::list_state_backups(
        super::super::state_backup::StateBackupTarget::Game(game_root),
    ) else {
        return;
    };
    for backup in unusable_since_the_last_whole_one(backups, unix_now())
        .into_iter()
        .take(EVIDENCE_LIMIT)
    {
        let which = if backup.created_unix == 0 { "It".to_string() } else { format!("The one of {}", local_datetime(backup.created_unix)) };
        let problem = match &backup.error
        {
            Some(error) => format!("cannot be read ({error})"),
            None => "was not finished".to_string(),
        };
        findings.push(Finding {
            id: "state-backup-incomplete".to_string(),
            severity: Severity::Warning,
            category: "backup".to_string(),
            title: "A backup of the manager's records cannot be used".to_string(),
            detail: format!("{which} {problem}. Your mods and profiles are as they were, and other backups are not affected."),
            evidence: vec![backup.id.clone()],
            suppressed: false,
            put_aside: false,
            fact: None,
            install_from: None,
            suggested_fix: Some(
                "Make a new one: \"State backups\" on the Health page, or `backup create`."
                    .to_string(),
            ),
        });
    }
}

/// The snapshots of `backups`, newest first, that cannot be used and were made
/// after every one that can.
pub(super) fn unusable_since_the_last_whole_one(backups: Vec<StateBackupEntry>, now: u64) -> Vec<StateBackupEntry>
{
    return backups
        .into_iter()
        .take_while(|backup| return backup.in_progress || backup.error.is_some())
        .filter(|backup| return backup.error.is_some() || backup.created_unix.saturating_add(STILL_WRITTEN_SECONDS) < now)
        .collect();
}

/// How long a snapshot may take before an unfinished one was cut off.
const STILL_WRITTEN_SECONDS: u64 = 60;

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
