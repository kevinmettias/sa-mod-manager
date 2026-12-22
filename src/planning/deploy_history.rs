// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
/// Fixture values: the deploy history under judgment is what these name.
#[cfg(test)]
const FIRST_STAMP: u64 = 2;
#[cfg(test)]
const SECOND_STAMP: u64 = 3;
#[cfg(test)]
const MINUTE_SECONDS: u64 = 60;
use crate::model::DeployEventKind;
use crate::prelude::{
    AppError, BTreeMap, Deserialize, Path, PathBuf, Serialize, fs, state_directory, unix_now,
    write_text_atomic,
};

/// One deploy/restore event. The journal remains authoritative for rollback,
/// and a missing history file never blocks an operation; but the history is
/// how gc and the install, adopt, baseline and state-restore guards know a run
/// is still applied, so a run is recorded before it copies anything, and a
/// run it cannot record is never started.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct DeployEvent
{
    /// Whether the run was prepared or rolled back.
    // typed-selection: kind
    pub(crate) kind: DeployEventKind,
    /// Profile name for a prepare; empty for a rollback (the journal owns it).
    pub(crate) profile: String,
    /// Case-folded journal path; the pairing identity for prepare/rollback.
    pub(crate) journal: String,
    /// The profile's manifest hash at prepare time, so evidence can be tied to
    /// the exact revision that was deployed. Absent on older records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) manifest_hash: Option<String>,
    /// `profile_inputs_revision` at prepare time: every profile, mod config
    /// and ModLoader priority edit a run honours changes it. Absent on older
    /// records, which are judged by `manifest_hash`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) inputs_revision: Option<String>,
    pub(crate) unix: u64,
}

const DEPLOY_HISTORY_VERSION: usize = 500;
/// A journal's header records come before its first file record.
const JOURNAL_HEADER_LINES: usize = 16;

/// Normalize the journal identity so a forward-slash invocation and a
/// backslash invocation pair as one transaction.
pub(crate) fn journal_identity(journal: &Path) -> String
{
    return journal
        .display()
        .to_string()
        .replace('\\', "/")
        .to_ascii_lowercase();
}

/// Append one event, compacting the file when it grows past the retention cap.
pub(crate) fn record_deploy_event(
    game_root: &Path,
    kind: DeployEventKind,
    profile: &str,
    journal: &Path,
) -> Result<(), AppError>
{
    let path = history_path(game_root);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let prepared = kind == DeployEventKind::Prepared && !profile.is_empty();
    let manifest_hash = prepared
        .then(|| crate::workspace::profile_manifest_hash(game_root, profile).ok())
        .flatten();
    let inputs_revision = prepared
        .then(|| crate::workspace::profile_inputs_revision(game_root, profile).ok())
        .flatten();
    let mut lines = read_lines(&path);
    lines.push(serde_json::to_string(&DeployEvent {
        kind,
        profile: profile.to_string(),
        journal: journal_identity(journal),
        manifest_hash,
        inputs_revision,
        unix: unix_now(),
    })
    .map_err(|err| AppError::Tool(format!("serialize deploy event: {err}")))?);
    let lines = compacted_lines(lines, DEPLOY_HISTORY_VERSION);
    let mut text = lines.join("\n");
    text.push('\n');
    return write_text_atomic(&path, &text);
}

/// The history trimmed to its newest `cap` events, except that the `prepared`
/// event of a run not rolled back yet is kept however old: it is how gc (and a
/// baseline) know that run's files are still in the game folder, and without
/// it gc prunes the journal and backups its cleanup needs.
fn compacted_lines(lines: Vec<String>, cap: usize) -> Vec<String>
{
    let excess = lines.len().saturating_sub(cap);
    if excess == 0
    {
        return lines;
    }
    let events: Vec<Option<DeployEvent>> = lines
        .iter()
        .map(|line| serde_json::from_str::<DeployEvent>(line).ok())
        .collect();
    let mut last_kind: BTreeMap<&str, DeployEventKind> = BTreeMap::new();
    for event in events.iter().flatten()
    {
        last_kind.insert(transaction_id(&event.journal), event.kind);
    }
    let still_applied = |event: &Option<DeployEvent>| {
        return event.as_ref().is_some_and(|event| {
            event.kind == DeployEventKind::Prepared && last_kind.get(transaction_id(&event.journal)) == Some(&DeployEventKind::Prepared)
        });
    };
    let mut dropped = 0usize;
    let mut kept = Vec::with_capacity(cap);
    for (line, event) in lines.iter().zip(&events)
    {
        if dropped < excess && !still_applied(event)
        {
            dropped = dropped.saturating_add(1);
            continue;
        }
        kept.push(line.clone());
    }
    return kept;
}

/// Read the recorded events; malformed lines are skipped rather than failing a
/// diagnostic report.
pub(crate) fn read_deploy_history(game_root: &Path) -> Vec<DeployEvent>
{
    return read_lines(&history_path(game_root))
        .iter()
        .filter_map(|line| serde_json::from_str::<DeployEvent>(line).ok())
        .collect();
}

pub(crate) fn latest_deploy_evidence(
    history: &[DeployEvent],
    profile: &str,
) -> Option<DeployEvidence>
{
    let prepared = history
        .iter()
        .rev()
        .find(|event| event.kind == DeployEventKind::Prepared && event.profile == profile)?;
    let rolled_back = history.iter().any(|event| {
        event.kind == DeployEventKind::RolledBack
            && transaction_id(&event.journal) == transaction_id(&prepared.journal)
            && event.unix >= prepared.unix
    });
    return Some(DeployEvidence {
        journal: prepared.journal.clone(),
        manifest_hash: prepared.manifest_hash.clone(),
        inputs_revision: prepared.inputs_revision.clone(),
        rolled_back,
    });
}

/// Runs whose files are still in the game folder: prepared, never rolled back,
/// with their journal in place. Paired by transaction id, the journal's file
/// name. The workspace's gc and its baseline, adopt and state-restore guards
/// apply the same rule (`gc::applied_runs`).
pub(crate) fn applied_runs(game_root: &Path) -> Vec<String>
{
    let mut last_event: BTreeMap<String, DeployEventKind> = BTreeMap::new();
    for event in read_deploy_history(game_root)
    {
        last_event.insert(transaction_id(&event.journal).to_string(), event.kind);
    }
    let journals = state_directory(game_root).join("journals");
    return last_event
        .into_iter()
        .filter(|(txid, kind)| *kind == DeployEventKind::Prepared && journals.join(format!("{txid}.journal")).is_file())
        .map(|(txid, _)| txid)
        .collect();
}

/// Whether the history's last word on `journal`'s run is that it was prepared:
/// it holds the run as still applied, whatever the journal itself says.
pub(crate) fn is_recorded_as_applied(game_root: &Path, journal: &Path) -> bool
{
    let identity = journal_identity(journal);
    let txid = transaction_id(&identity);
    return read_deploy_history(game_root)
        .iter()
        .rev()
        .find(|event| transaction_id(&event.journal) == txid)
        .is_some_and(|event| event.kind == DeployEventKind::Prepared);
}

/// Runs still applied that were prepared after `journal`'s transaction,
/// oldest first. One stacked on it may have replaced its files, so it is
/// cleaned up first. A run starts from its prepare; a permanent install or a
/// manual edit is never prepared, and starts from when its journal was made.
pub(crate) fn applied_runs_after(game_root: &Path, journal: &Path) -> Vec<String>
{
    let identity = journal_identity(journal);
    let txid = transaction_id(&identity);
    let history = read_deploy_history(game_root);
    let after: &[DeployEvent] = match history
        .iter()
        .rposition(|event| event.kind == DeployEventKind::Prepared && transaction_id(&event.journal) == txid)
    {
        Some(prepared_at) => history
            .get(prepared_at.saturating_add(1)..)
            .unwrap_or_default(),
        None => {
            let Some(created) = journal_created_unix(journal) else {
                return Vec::new();
            };
            let first_later = history.iter().position(|event| event.unix >= created).unwrap_or(history.len());
            history.get(first_later..).unwrap_or_default()
        }
    };
    let still_applied = applied_runs(game_root);
    let mut later = Vec::new();
    for event in after
    {
        let txid = transaction_id(&event.journal).to_string();
        // condition-shape: allow: the operands enumerate the ways this wait or claim ends; that enumeration is the definition of the case, and a predicate name would restate it
        if event.kind == DeployEventKind::Prepared && still_applied.contains(&txid) && !later.contains(&txid)
        {
            later.push(txid);
        }
    }
    return later;
}

/// When a journal's transaction began: its `created_unix=` header record.
/// Only the header is read; a journal holds a line per file it wrote.
fn journal_created_unix(journal: &Path) -> Option<u64>
{
    use std::io::BufRead;
    let file = fs::File::open(journal).ok()?;
    return std::io::BufReader::new(file)
        .lines()
        .take(JOURNAL_HEADER_LINES)
        .map_while(Result::ok)
        .find_map(|line| line.strip_prefix("created_unix=").and_then(|value| value.trim().parse().ok()));
}

/// The transaction a recorded journal identity names: the journal's file name
/// without `.journal`. Events are paired by it, never by the whole path: a
/// rollback names its journal as the cleanup was given it (relative to the
/// game folder, through another spelling of it), which the prepare's absolute
/// path does not match.
fn transaction_id(journal: &str) -> &str
{
    let name = journal.rsplit('/').next().unwrap_or(journal);
    return name.strip_suffix(".journal").unwrap_or(name);
}

fn history_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root)
        .join("deploy-history.jsonl");
}

/// The most recent prepared event for `profile` and whether its journal was
/// rolled back. Evidence is profile-scoped: another profile's deploy must not
/// make this one look validated.
pub(crate) struct DeployEvidence
{
    pub(crate) journal: String,
    /// The profile revision recorded with the prepare, when the record has one.
    pub(crate) manifest_hash: Option<String>,
    /// The fuller revision of everything the run read, when recorded.
    pub(crate) inputs_revision: Option<String>,
    pub(crate) rolled_back: bool,
}

fn read_lines(path: &Path) -> Vec<String>
{
    let Ok(text) = fs::read_to_string(path) else
    {
        return Vec::new();
    };
    return text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect();
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use std::env;

    #[test]
    fn a_run_stacked_on_a_permanent_install_is_named_as_applied_after_it()
    {
        // A permanent install or a manual edit is never recorded as prepared,
        // so nothing counted as applied after it: rolling one back under a run
        // that replaced its files was refused as a bare conflict, as if the
        // file had been edited by hand, without the run to clean up first.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-deploy-history-install-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let journals = state_directory(&root).join("journals");
        fs::create_dir_all(&journals).fixture("create journals");
        let install = journals.join("moda-1.journal");
        let created = unix_now().saturating_sub(MINUTE_SECONDS);
        fs::write(&install, format!("version=1\ntxid=moda-1\npackage_id=moda\ncreated_unix={created}\n"))
            .fixture("write install journal");
        let run = journals.join("run-p-2.journal");
        fs::write(&run, "version=1\nmode=ephemeral-run\n").fixture("write run journal");
        record_deploy_event(&root, crate::model::DeployEventKind::Prepared, "p", &run).fixture("record the run");

        assert_eq!(applied_runs_after(&root, &install), vec!["run-p-2".to_string()]);

        let later_install = journals.join("modb-3.journal");
        let created = unix_now() + MINUTE_SECONDS;
        fs::write(&later_install, format!("version=1\ntxid=modb-3\npackage_id=modb\ncreated_unix={created}\n"))
            .fixture("write later install journal");
        assert!(
            applied_runs_after(&root, &later_install).is_empty(),
            "a run prepared before the install is not after it"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn deploy_events_pair_prepare_with_its_rollback()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-deploy-history-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        assert!(read_deploy_history(&root).is_empty());
        assert!(latest_deploy_evidence(&read_deploy_history(&root), "p").is_none());

        record_deploy_event(&root, crate::model::DeployEventKind::Prepared, "p", Path::new("C:\\State\\A.JOURNAL"))
            .fixture("record prepared");
        let history = read_deploy_history(&root);
        let evidence = latest_deploy_evidence(&history, "p").fixture("evidence");
        assert!(!evidence.rolled_back);
        assert_eq!(evidence.journal, "c:/state/a.journal");

        record_deploy_event(&root, crate::model::DeployEventKind::RolledBack, "", Path::new("C:/State/a.journal"))
            .fixture("record rollback");
        let evidence = latest_deploy_evidence(&read_deploy_history(&root), "p")
            .fixture("evidence");
        assert!(
            evidence.rolled_back,
            "a slash-variant journal path pairs with the prepared event"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    const COMPACTED_CAP: usize = 2;



    #[test]
    fn a_rollback_naming_its_journal_another_way_still_pairs_with_the_prepare()
    {
        // `cleanup-run` takes the journal as typed, so from the game folder a
        // rollback is recorded as `.sa-mod-manager/journals/run-p-1.journal`.
        // Paired by the whole path, it never matched its prepare: the
        // completion gate went on reporting the deployment as materialized and
        // compaction kept the prepare forever. `applied_runs` pairs runs by
        // transaction id, the journal's file name; so does everything here.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-deploy-history-paths-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let journal = state_directory(&root).join("journals").join("run-p-1.journal");
        record_deploy_event(&root, crate::model::DeployEventKind::Prepared, "p", &journal).fixture("record prepared");
        record_deploy_event(&root, crate::model::DeployEventKind::RolledBack, "", Path::new(".sa-mod-manager\\journals\\run-p-1.journal"))
            .fixture("record rollback");

        let evidence = latest_deploy_evidence(&read_deploy_history(&root), "p").fixture("evidence");
        assert!(evidence.rolled_back, "the rollback pairs with its prepare");

        let mut lines = read_lines(&history_path(&root));
        let prepared = lines.first().fixture("the recorded prepare line").clone();
        for later in a_rollback_naming_its_journal_another_way_still_pairs_with_the_prepare_cases()
        {
            for kind in a_rollback_naming_its_journal_another_way_still_pairs_with_the_prepare_cases_2()
            {
                lines.push(
                    serde_json::to_string(&DeployEvent {
                        kind,
                        profile: "p".to_string(),
                        journal: format!("{later}.journal"),
                        manifest_hash: None,
                        inputs_revision: None,
                        unix: 1,
                    })
                    .fixture("serialize event"),
                );
            }
        }
        let kept = compacted_lines(lines, COMPACTED_CAP);
        assert!(!kept.contains(&prepared), "a run cleaned up is compacted away: {kept:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }



    /// Cases for `a_rollback_naming_its_journal_another_way_still_pairs_with_the_prepare`, declared apart from the logic that reads them.
    fn a_rollback_naming_its_journal_another_way_still_pairs_with_the_prepare_cases() -> Vec<&'static str>
    {
        return vec!["run-p-2", "run-p-3"];
    }

    /// Cases for `a_rollback_naming_its_journal_another_way_still_pairs_with_the_prepare`, declared apart from the logic that reads them.
    fn a_rollback_naming_its_journal_another_way_still_pairs_with_the_prepare_cases_2() -> Vec<DeployEventKind>
    {
        return vec![DeployEventKind::Prepared, DeployEventKind::RolledBack];
    }
    #[test]
    fn a_run_still_applied_keeps_its_record_through_compaction()
    {
        // gc keeps a run's journal and backups while the history says it was
        // prepared and never rolled back. The history keeps only its newest
        // events, so a run prepared from the command line and left in place
        // lost its record after enough later runs, and gc then pruned the
        // only way to clean it up.
        let event = |kind: DeployEventKind, journal: &str| {
            return serde_json::to_string(&DeployEvent {
                kind,
                profile: "p".to_string(),
                journal: journal.to_string(),
                manifest_hash: None,
                inputs_revision: None,
                unix: 1,
            })
            .fixture("serialize event");
        };
        let mut lines = vec![event(DeployEventKind::Prepared, "kept"), event(DeployEventKind::Prepared, "done"), event(DeployEventKind::RolledBack, "done")];
        // literal: allow: the fixture value is the specimen under judgment
        for index in 0..4
        {
            let prepared = event(DeployEventKind::Prepared, &format!("later-{index}"));
            lines.push(prepared);
            let rolled_back = event(DeployEventKind::RolledBack, &format!("later-{index}"));
            lines.push(rolled_back);
        }

        // literal: allow: the fixture value is the specimen under judgment
        let kept = compacted_lines(lines, 4);

        assert!(kept.contains(&event(DeployEventKind::Prepared, "kept")), "the run still applied keeps its record: {kept:?}");
        assert!(!kept.contains(&event(DeployEventKind::Prepared, "done")), "a finished run's events still go");
        // literal: allow: the fixture value is the specimen under judgment
        assert!(kept.len() <= 5, "the history stays bounded: {kept:?}");
        assert_eq!(kept.last(), Some(&event(DeployEventKind::RolledBack, "later-3")), "the newest events stay");
    }

    #[test]
    fn deploy_evidence_is_scoped_to_the_profile()
    {
        let history = vec![
            DeployEvent {
                kind: DeployEventKind::Prepared,
                profile: "a".to_string(),
                journal: "j/a".to_string(),
                manifest_hash: Some("sha256:aaa".to_string()),
                inputs_revision: None,
                unix: 1,
            },
            DeployEvent {
                kind: DeployEventKind::Prepared,
                profile: "b".to_string(),
                journal: "j/b".to_string(),
                manifest_hash: Some("sha256:bbb".to_string()),
                inputs_revision: None,
                unix: FIRST_STAMP,
            },
            DeployEvent {
                kind: DeployEventKind::RolledBack,
                profile: String::new(),
                journal: "j/b".to_string(),
                manifest_hash: None,
                inputs_revision: None,
                unix: SECOND_STAMP,
            },
        ];
        let a = latest_deploy_evidence(&history, "a").fixture("a evidence");
        assert_eq!(a.journal, "j/a");
        assert_eq!(a.manifest_hash.as_deref(), Some("sha256:aaa"));
        assert!(!a.rolled_back, "b's rollback does not apply to a");
        let b = latest_deploy_evidence(&history, "b").fixture("b evidence");
        assert!(b.rolled_back);
        assert!(latest_deploy_evidence(&history, "c").is_none());
    }
}
