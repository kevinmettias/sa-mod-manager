
fn collect_cleo_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let runtime = detect_cleo_runtime(game_root);
    if runtime == CleoRuntime::Absent
    {
        FindingDraft::new(
            "cleo",
            "cleo.runtime_missing",
            Severity::Warning,
            "CLEO runtime is not installed",
        )
        .detail("CLEO.asi/CLEO are required by many installed mods.")
        .push(findings);
        return;
    }
    let diagnostics = collect_cleo_diagnostics(game_root);
    // The default blacklist names CLEO5-superseded legacy modules; CLEO4 installs
    // legitimately keep those plugins (e.g. CLEO+ dependencies), so only apply it
    // when the detected runtime is CLEO5.
    if runtime == CleoRuntime::Cleo5
    {
        for plugin in &diagnostics.blacklisted_plugins
        {
            FindingDraft::new(
                "cleo",
                "cleo.blacklisted_plugin",
                Severity::Warning,
                &format!("CLEO plugin is blacklisted: {plugin}"),
            )
            .detail("The plugin is present but CLEO will not load it.")
            .push(findings);
        }
    }
    for conflict in &diagnostics.fxt_conflicts
    {
        FindingDraft::new(
            "cleo",
            "cleo.fxt_conflict",
            Severity::Warning,
            &format!("CLEO text key is defined more than once: {}", conflict.key),
        )
        .detail(format!("Files: {}", conflict.files.join(", ")))
        .push(findings);
    }
    for issue in &diagnostics.script_issues
    {
        let severity = if issue.missing_plugins.is_empty()
        {
            Severity::Info
        }
        else
        {
            Severity::Warning
        };
        FindingDraft::new(
            "cleo",
            "cleo.script_issue",
            severity,
            &format!("CLEO script issue: {}", issue.script),
        )
        .detail(format!(
            "missing plugins: {}; capabilities: {}",
            issue.missing_plugins.join(", "),
            issue.capabilities.join(", ")
        ))
        .push(findings);
    }
}

fn collect_modloader_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(summary) = read_modloader_log(game_root) else {
        return;
    };
    if let Some(version) = &summary.version
    {
        FindingDraft::new(
            "modloader",
            "modloader.version",
            Severity::Info,
            &format!("ModLoader version: {version}"),
        )
        .detail("Read from the current modloader.log banner.")
        .push(findings);
    }
    for line in summary
        .errors
        .iter()
        .chain(summary.warnings.iter())
        .take(LOG_FINDING_LIMIT)
    {
        let classification = classify_log_line(
            line,
            if summary.errors.contains(line)
            {
                LogLineRole::Error
            }
            else
            {
                LogLineRole::Warning
            },
        );
        FindingDraft::new(
            "modloader",
            "modloader.log",
            classification.severity,
            classification.title,
        )
        .detail(line.clone())
        .suppressed(classification.suppressed)
        .push(findings);
    }
    if summary.truncated
    {
        FindingDraft::new(
            "modloader",
            "modloader.log_truncated",
            Severity::Info,
            "ModLoader log has more warnings/errors than shown",
        )
        .detail("The doctor caps retained log lines; inspect modloader.log for the rest.")
        .push(findings);
    }
}

struct LogClassification
{
    severity: Severity,
    suppressed: bool,
    title: &'static str,
}

/// Whether a ModLoader log line came from the error channel.
#[derive(Clone, Copy)]
enum LogLineRole
{
    Error,
    Warning,
}

impl LogLineRole
{
    fn is_error(self) -> bool
    {
        return matches!(self, LogLineRole::Error);
    }
}

fn classify_log_line(line: &str, role: LogLineRole) -> LogClassification
{
    let is_error = role.is_error();
    let lower = line.to_ascii_lowercase();
    if lower.contains("gta3.std.dmaudio")
    {
        return LogClassification {
            severity: Severity::Info,
            suppressed: true,
            title: "ModLoader DMAudio plugin is for GTA III/Vice City",
        };
    }
    if lower.contains("no handler or callme for file")
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        && [".wav", ".earshot", ".txt", ".ini", ".png", ".url"]
            .iter()
            .any(|extension| lower.contains(extension))
    {
        return LogClassification {
            severity: Severity::Info,
            suppressed: true,
            title: "ModLoader does not handle this asset type",
        };
    }
    if lower.contains("handler \"<none>\"")
    {
        return LogClassification {
            severity: Severity::Info,
            suppressed: true,
            title: "ModLoader found an asset with no handler",
        };
    }
    if lower.contains("simplelimitadjuster_imgfiles")
    {
        return LogClassification {
            severity: Severity::Warning,
            suppressed: false,
            title: "RoSA image-limit ASI failed to load",
        };
    }
    return LogClassification {
        severity: if is_error { Severity::Error } else { Severity::Warning },
        suppressed: false,
        title: if is_error {
            "ModLoader reported an error"
        } else {
            "ModLoader reported a warning"
        },
    };
}

fn collect_modloader_ini_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
) -> Option<String>
{
    let ini_path = runtime_root.join("modloader").join("modloader.ini");
    let text = read_text_any_encoding_capped(&ini_path, MAX_CONTROL_FILE_BYTES)
        .ok()
        .map(|(text, _encoding)| text);
    let Some(text) = text else {
        if runtime_root.join("modloader.asi").exists()
        {
            FindingDraft::new(
                "modloader",
                "modloader.ini_missing",
                Severity::Warning,
                "modloader.ini is missing",
            )
            .detail("ModLoader is installed but has no configuration file.")
            .push(findings);
        }
        return None;
    };
    let active = modloader_active_profile(&text);
    let manager_profile = read_active_profile(game_root);
    let managed = modloader_managed_profile_name(&manager_profile);
    let has_managed_section = text.contains(&format!("[Profiles.{managed}.Priority]"));
    // Any profile this manager owns (`SAMM_*`) left active is a mismatch worth
    // reporting, even when the intended profile was never materialized: the
    // game would load a managed tree the manager is not driving.
    let foreign_managed = active.starts_with("SAMM_");
    let differs = !active.eq_ignore_ascii_case(&managed);
    let manager_tree_involved = has_managed_section || foreign_managed;
    if differs && manager_tree_involved
    {
        let pending = if has_managed_section
        {
            ""
        }
        else
        {
            " The managed profile has not been materialized yet."
        };
        let title = if has_managed_section
        {
            "Managed ModLoader profile is present but not active"
        }
        else
        {
            "Another managed ModLoader profile is active"
        };
        FindingDraft::new(
            "activation",
            "activation.managed_profile_inactive",
            Severity::Warning,
            title,
        )
        .detail(format!(
            "modloader.ini activates `{active}`, while the manager profile is `{managed}`.{pending}"
        ))
        .evidence(vec![ini_path.display().to_string()])
        .fix("Launch with `-modprof SAMM_<profile>` or run `prepare-run --activate`.")
        .push(findings);
    }
    // The game runs the manager profile's ModLoader profile (`-modprof`). Read
    // the ini the profile actually launches (the environment's copy when one is
    // active), not the untouched install's.
    let priorities = crate::planning::parse_modloader_priorities_for(
        &text,
        if has_managed_section
        {
            &managed
        }
        else
        {
            &active
        },
    );
    let proper = priorities.by_folder.get("proper fixes");
    let rosa = priorities.by_folder.get("rosa project evolved");
    if let (Some(proper), Some(rosa)) = (proper, rosa)
        && proper <= rosa
    {
        FindingDraft::new(
            "compatibility",
            "compatibility.proper_fixes_priority",
            Severity::Error,
            "Proper Fixes priority is not above RoSA",
        )
        .detail(format!(
            "Proper Fixes = {proper}, RoSA Project Evolved = {rosa}; the RoSA-adapted Proper Fixes must load after RoSA."
        ))
        .evidence(vec![ini_path.display().to_string()])
        .fix("Raise the Proper Fixes folder priority above RoSA Project Evolved.")
        .push(findings);
    }
    // A priority entry can outlive a disabled mod's folder; only a deployed
    // folder means ModLoader may actually load Storyline Improvement.
    let storyline_present = fs::read_dir(runtime_root.join("modloader"))
        .ok()
        .is_some_and(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with("100_storyline_improvement")
            })
        });
    if storyline_present
    {
        FindingDraft::new(
            "modloader",
            "modloader.storyline_present",
            Severity::Info,
            "Storyline Improvement folder is present",
        )
        .detail("Confirm it is intentional for this profile; it is ignored when listed under IgnoreMods.")
        .push(findings);
    }
    return Some(active);
}

struct RunFindings
{
    latest_journal: Option<String>,
    last_run: Option<RunOutcome>,
}

fn collect_run_findings(
    game_root: &Path,
    findings: &mut Vec<Finding>,
) -> RunFindings
{
    let state = state_directory(game_root);
    if let Ok(Some(lock)) = interrupted_install(game_root)
    {
        FindingDraft::new(
            "install",
            "install.interrupted",
            Severity::Error,
            "An install was interrupted",
        )
        .detail(format!("Transaction {} left an install lock.", lock.txid))
        .evidence(vec![lock.journal.display().to_string()])
        .fix("Run `recover` to roll it back.")
        .push(findings);
    }
    let journal = latest_journal(&state.join("journals"));
    let Some(journal) = journal else {
        return RunFindings { latest_journal: None, last_run: None };
    };
    let journal_text = journal.display().to_string();
    let outcome = read_run_outcome_for_journal(&state, &journal);
    // Rollback marks a journal it finished: that run is out of the game folder,
    // whether or not it was ever launched.
    let cleaned_up = read_capped(&journal, MAX_CONTROL_FILE_BYTES)
        .is_ok_and(|content| crate::planning::is_journal_already_rolled_back(&content));
    match &outcome
    {
        Some(outcome) if outcome.result == RUN_RESULT_SUCCESS =>
        {
            FindingDraft::new(
                "run",
                "run.last_success",
                Severity::Info,
                "Last run exited successfully",
            )
            .detail(format!("{} ({} ms)", outcome.txid, outcome.duration_ms.unwrap_or(0)))
            .push(findings);
        }
        Some(outcome) =>
        {
            let severity = if outcome.result == RUN_RESULT_LAUNCH_FAILED
            {
                Severity::Error
            }
            else
            {
                Severity::Warning
            };
            FindingDraft::new("run", "run.last_failed", severity, "Last run failed")
                .detail(format!(
                    "{} result={} exit={:?}",
                    outcome.txid, outcome.result, outcome.exit_code
                ))
                .evidence(vec![journal_text.clone()])
                .fix(if cleaned_up
                {
                    "Run `last-run` for log tails; the run is already cleaned up."
                }
                else
                {
                    "Run `last-run` for log tails, then `cleanup-run` to restore the pre-run state."
                })
                .push(findings);
        }
        None if cleaned_up => {}
        None =>
        {
            let prepared = read_capped(&journal, MAX_CONTROL_FILE_BYTES)
                .ok()
                .and_then(|text| {
                    text.lines().find_map(|line| {
                        line.strip_prefix("created_unix=")
                            .and_then(|value| value.trim().parse::<u64>().ok())
                    })
                })
                .map(|created| format!(" (prepared {})", human_datetime(created)))
                .unwrap_or_default();
            FindingDraft::new(
                "run",
                "run.pending_cleanup",
                Severity::Info,
                "A materialized run is pending cleanup",
            )
            .detail(format!(
                "The journal has no recorded launch outcome{prepared}."
            ))
            .evidence(vec![journal_text.clone()])
            .fix("Clean up with `cleanup-run <journal>` when finished playing.")
            .push(findings);
        }
    }
    return RunFindings { latest_journal: Some(journal_text), last_run: outcome };
}

/// The newest journal of a run. Manual edits (a ModLoader prune, a priority
/// apply) and other journaled changes write journals too; none of them is a
/// run to clean up, and taking one for the last run would hide the real one.
fn latest_journal(directory: &Path) -> Option<PathBuf>
{
    let entries = fs::read_dir(directory).ok()?;
    return entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(OsStr::to_str) == Some("journal"))
        .filter(|path| is_run_journal(path))
        .max_by_key(|path| fs::metadata(path).and_then(|meta| meta.modified()).ok());
}

/// Whether a journal records a run: its header says `mode=ephemeral-run`.
/// Only the header is read, since a run's journal can be large.
fn is_run_journal(path: &Path) -> bool
{
    use std::io::BufRead;
    /// The header lines a journal writes before its first record.
    const HEADER_LINES: usize = 16;
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    return std::io::BufReader::new(file)
        .lines()
        .take(HEADER_LINES)
        .map_while(Result::ok)
        .any(|line| line.trim() == "mode=ephemeral-run");
}

/// ModLoader caps its log at 5 MiB; read above that so the tail is never cut
/// simply because the file is larger than a control manifest.
const MAX_LOG_TAIL_BYTES: u64 = 8 * 1024 * 1024;

fn print_tail(path: &Path, label: &str, count: usize)
{
    // ModLoader writes folder names in the system code page, so a log that is
    // valid on disk can still fail a strict UTF-8 read.
    let Ok((text, _encoding)) = read_text_any_encoding_capped(path, MAX_LOG_TAIL_BYTES) else {
        println!("{label}: (missing or unreadable)");
        return;
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    println!("--- {label} tail ---");
    for line in &lines[start..]
    {
        println!("{line}");
    }
}

struct FindingDraft
{
    category: String,
    id: String,
    severity: Severity,
    title: String,
    detail: String,
    evidence: Vec<String>,
    suppressed: bool,
    suggested_fix: Option<String>,
}
