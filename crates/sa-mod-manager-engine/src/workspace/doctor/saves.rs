//! Findings about save data: save sets and their revisions, bound sets, interrupted save sessions and the save folder.

use super::in_words::counted;
use super::{Path, Finding, load_profile_for_edit, Severity, fs, read_capped, MAX_CONTROL_FILE_BYTES, safe_name, read_active_profile, resolve_save_policy, SavePolicyOverrides, FindingDraft, scan_saves_for_rules};

/// A profile bound to a set whose active revision is machine state would fail
/// at the next materialize. New bindings are refused; this catches bindings
/// made before that rule, or a set whose active revision was imported later.
pub(super) fn collect_bound_save_set_findings(
    game_root: &Path,
    profile_name: &str,
    findings: &mut Vec<Finding>,
)
{
    let Ok(profile) = load_profile_for_edit(game_root, profile_name)
    else
    {
        return;
    };
    let Some(set) = super::super::save_sets::profile_save_set(&profile)
    else
    {
        return;
    };
    let Ok(index) = super::super::save_sets::read_save_set_index(game_root, &set)
    else
    {
        return;
    };
    let Some(active) = index.active.as_deref()
    else
    {
        return;
    };
    let Some(revision) = index
        .revisions
        .iter()
        .find(|revision| revision.id == active)
    else
    {
        return;
    };
    let provider = revision
        .capture_provider
        .as_deref()
        .unwrap_or("save-file");
    let Some(descriptor) =
        super::super::capture_bridge::capture_provider_descriptor(provider)
    else
    {
        return;
    };
    if descriptor.file_state
    {
        return;
    }
    findings.push(Finding {
        id: "saves.bound-machine-state".to_string(),
        severity: Severity::Warning,
        category: "saves".to_string(),
        title: "The save set of this profile has no saves to play with".to_string(),
        detail: format!(
            "The profile {profile_name} is played with the save set {set}. Its active revision {active} was \
             captured by {}, which keeps no save files.",
            descriptor.kind
        ),
        evidence: vec![set, active.to_string()],
        suppressed: false,
        put_aside: false,
        fact: None,
        install_from: None,
        suggested_fix: Some("Make another revision active, or bind another set: \"Save sets and sessions\" on the Health page, or `saves set bind`.".to_string()),
    });
}

/// Save revisions whose files exist in neither the shared object store nor
/// their legacy `roots/` copies cannot be restored. Materialize refuses them
/// up front; doctor names the damage before a user discovers it during a play
/// session.
/// One save revision's manifest, checked for missing artifacts and objects.
pub(super) struct RevisionScan<'a>
{
    pub(super) revision: &'a serde_json::Value,
    pub(super) set_name: &'a str,
    pub(super) set_path: &'a Path,
    pub(super) objects: &'a Path,
}

pub(super) fn collect_save_set_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let sets_root = super::super::save_sets::save_sets_root(game_root);
    let objects = super::super::save_sets::save_objects_root(game_root);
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
            title: "Files linked to an earlier save are missing".to_string(),
            detail: format!(
                "{} gone from the recorded place, so nobody can check where those saves came from.",
                counted(missing_artifacts.len(), "linked file is", "linked files are")
            ),
            evidence: missing_artifacts,
            suppressed: false,
            put_aside: false,
            fact: None,
            install_from: None,
            suggested_fix: Some("Put the file back, or link it again with `saves set link`.".to_string()),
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
        title: "Some earlier saves cannot be brought back".to_string(),
        detail: format!(
            "{} gone from where the earlier saves are kept.",
            counted(damaged.len(), "save file is", "save files are")
        ),
        evidence: damaged,
        suppressed: false,
        put_aside: false,
        fact: None,
        install_from: None,
        suggested_fix: Some("Keep the saves you have now: \"Save sets and sessions\" on the Health page, or `saves set capture`.".to_string()),
    });
}

/// Record missing linked artifacts and damaged object references for a revision.
pub(super) fn scan_save_revision(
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

/// An interrupted managed save session is never left silent: recovery captures
/// the progress made in the game before restoring the pre-session live set. One
/// that is played at this moment is not interrupted.
pub(super) fn collect_save_session_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(session) = super::super::save_session::cut_off_session(game_root) else {
        return;
    };
    findings.push(Finding {
        id: "saves.interrupted".to_string(),
        severity: Severity::Warning,
        category: "saves".to_string(),
        title: "A play session was cut off before its saves were kept".to_string(),
        detail: format!(
            "It was played with the save set {}. What you did in the game is still in its save folder, and the saves that were there before are kept aside.",
            session.save_set
        ),
        evidence: std::iter::once(format!("session {} ({})", session.session_id, session.state))
            .chain(session.roots.iter().map(|root| root.path.clone()))
            .collect(),
        suppressed: false,
        put_aside: false,
        fact: None,
        install_from: None,
        suggested_fix: Some("\"Recover interrupted session\" under \"Save sets and sessions\" on the Health page, or `saves session recover`, keeps that progress and puts the earlier saves back.".to_string()),
    });
}

/// Report the resolved save folder and how many saves it holds. A supported
/// game with no resolvable folder is a warning: snapshots cannot be taken. So
/// is a save strategy that cannot name the folder or the saves in it: until it
/// can, a launch that protects the saves is refused.
pub(super) fn collect_save_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let policy = resolve_save_policy(game_root, &profile, &SavePolicyOverrides::default());
    if let Some(reason) = policy.save_root.failure()
    {
        FindingDraft::new(
            "saves",
            "saves.lookup-failed",
            Severity::Warning,
            "The save folder could not be looked up",
        )
        .detail(format!("{reason}. Until this is put right, a launch that protects the saves is refused."))
        .fix("Name the folder yourself with `save_root` in the config.")
        .push(findings);
        return;
    }
    let Some(root) = policy.save_root.as_ref() else
    {
        if crate::game::GameContext::resolve(game_root).has_resolved_game()
        {
            FindingDraft::new(
                "saves",
                "saves.unresolved",
                Severity::Warning,
                "The save folder could not be found",
            )
            .detail("Without it no copies of your saves can be kept.")
            .fix("Name the folder yourself with `save_root` in the config, or with `--save-root`.")
            .push(findings);
        }
        return;
    };
    let rules = policy.save_rules();
    let saves = match scan_saves_for_rules(root, rules.as_ref())
    {
        Ok(saves) => saves,
        Err(error) =>
        {
            FindingDraft::new(
                "saves",
                "saves.unreadable",
                Severity::Warning,
                "The saves could not be listed",
            )
            .detail(format!("{}: {error}", root.display()))
            .push(findings);
            return;
        }
    };
    if saves.is_empty()
    {
        FindingDraft::new(
            "saves",
            "saves.empty",
            Severity::Info,
            "There are no saves yet",
        )
        .fact("Saves", "none yet")
        .detail(root.display().to_string())
        .push(findings);
        return;
    }
    FindingDraft::new(
        "saves",
        "saves.found",
        Severity::Info,
        &if saves.len() == 1 { "1 save found".to_string() } else { format!("{} saves found", saves.len()) },
    )
    .fact("Saves", saves.len().to_string())
    .detail(root.display().to_string())
    .push(findings);
}
