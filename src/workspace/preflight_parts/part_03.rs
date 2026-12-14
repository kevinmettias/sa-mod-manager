
/// Dispatch catalog and content-hazard checks for one adapter strategy.
fn push_content_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
    kind: ContentHazardKind,
) -> Result<(), AppError>
{
    return match kind
    {
        ContentHazardKind::SaCatalog => push_sa_catalog_hazards(outcome, game_root, profile_name),
        ContentHazardKind::GtaIv => push_gta_iv_hazards(outcome, game_root, profile_name),
        ContentHazardKind::GtaV => push_gta_v_hazards(outcome, game_root, profile_name),
        ContentHazardKind::SaintsRow => push_saints_row_hazards(outcome, game_root, profile_name),
    };
}

/// Semantic SA rules are advisory data; error-level findings block a run so a
/// known-bad combination cannot be materialized silently.
fn push_sa_catalog_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    for finding in check_profile_compat(game_root, profile_name)?
    {
        let line = compat_finding_line(&finding, profile_name);
        match finding.severity.as_str()
        {
            "error" => outcome.blockers.push(line),
            "warning" => outcome.warnings.push(line),
            _ => {}
        }
    }
    push_missing_runtime_warnings(outcome, game_root, profile_name)?;
    push_duplicate_plugin_warnings(outcome, game_root, profile_name);
    push_applied_run_warning(outcome, game_root);
    push_disabled_in_place_warning(outcome, game_root, profile_name);
    return Ok(());
}

/// A semantic blocker that only says what is wrong leaves the owner to guess
/// the command. Carry the matched mod ids and, where the rule declares one, the
/// profile fix that clears it.
fn compat_finding_line(finding: &super::compat::CompatFinding, profile_name: &str) -> String
{
    let mut line = format!("{}: {}", finding.rule, finding.message);
    if !finding.evidence.is_empty()
    {
        line.push_str(&format!(" ({})", finding.evidence.join("; ")));
    }
    match finding.kind.as_str()
    {
        "ignore_file" => {
            if let Some(file) = finding.fix.as_ref().and_then(|fix| fix.file.as_deref())
            {
                line.push_str(&format!(
                    " — fix: `profile-ignore {profile_name} {file}` (or `doctor --fix`)"
                ));
            }
        }
        // A conflict rule has no single safe automatic fix: the owner picks
        // which side to keep, and the evidence above names both mod ids.
        "conflict" => {
            line.push_str(&format!(
                " — fix: disable one of them with `profile-disable {profile_name} <id>`"
            ));
        }
        _ => {}
    }
    return line;
}

/// GTA IV content hazards that need no compatibility catalog: replaced
/// executables/archives and a mod-provided commandline.txt.
fn push_gta_iv_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    match super::compat::collect_gta_iv_warnings(game_root, profile_name)
    {
        Ok(warnings) => outcome.warnings.extend(warnings),
        Err(err) => outcome.warnings.push(format!(
            "GTA IV content hazards could not be checked against profile content: {err}"
        )),
    }
    return Ok(());
}

/// GTA V content hazards: replaced executables/archive and missing
/// ScriptHookV/dotnet loaders.
fn push_gta_v_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    match super::compat::collect_gta_v_warnings(game_root, profile_name)
    {
        Ok(warnings) => outcome.warnings.extend(warnings),
        Err(err) => outcome.warnings.push(format!(
            "GTA V content hazards could not be checked against profile content: {err}"
        )),
    }
    return Ok(());
}

/// Saints Row: Mods/ content without Juiced (SR2), and wholesale vpp
/// replacements (all Saints Row games).
fn push_saints_row_hazards(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
) -> Result<(), AppError>
{
    match super::compat::collect_saints_row_warnings(game_root, profile_name)
    {
        Ok(warnings) => outcome.warnings.extend(warnings),
        Err(err) => outcome.warnings.push(format!(
            "Saints Row content hazards could not be checked against profile content: {err}"
        )),
    }
    return Ok(());
}

/// Warn about shared external-tool targets that still have no recorded choice;
/// a target resolved with `step-choice` is the user's decision and stays quiet.
fn push_shared_step_warning(outcome: &mut PreflightOutcome, report: &ManualStepTargetReport)
{
    let undecided: Vec<&ManualStepTarget> = report
        .targets
        .iter()
        .filter(|target| target.chosen.is_none())
        .collect();
    if !undecided.is_empty()
    {
        let sample: Vec<String> = undecided
            .iter()
            .take(EVIDENCE_LIMIT)
            .map(|target| format!("{} ({})", target.target, target.providers.join(", ")))
            .collect();
        outcome.warnings.push(format!(
            "{} external-tool target(s) are written by more than one mod and no choice is recorded; apply one per target or record it with `step-choice`, or record every undecided target with `step-suggest --apply` (see `conflicts`). Examples: {}",
            undecided.len(),
            sample.join("; ")
        ));
    }
    if !report.unreadable.is_empty()
    {
        outcome.warnings.push(format!(
            "{} external-tool manifest(s) could not be read; their targets are not in the conflict check",
            report.unreadable.len()
        ));
    }
}

/// A single-player profile's isolation only holds for a managed launch: the
/// manager can add the adapter's verified offline arguments there, but a
/// manual launch is outside its control. Surface both cases before a run.
fn push_online_policy_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile: &ProfileJson,
)
{
    let Some(name) = profile
        .extra
        .get("online_policy")
        .and_then(serde_json::Value::as_str)
    else
    {
        return;
    };
    let Some(policy) = OnlinePolicy::from_name(name) else
    {
        return;
    };
    if policy != OnlinePolicy::SinglePlayer
    {
        return;
    }
    let Some(install) = discover_install_at(game_root) else
    {
        return;
    };
    let adapter = install.adapter;
    if !adapter.has_online_services()
    {
        return;
    }
    let arguments = adapter.verified_offline_launch_arguments();
    if arguments.is_empty()
    {
        outcome.warnings.push(format!(
            "profile `{}` is marked single-player, but {} has online services and no verified offline launch; managed launches are refused. Do not launch this profile manually while online.",
            profile.name,
            adapter.display_name()
        ));
        return;
    }
    outcome.warnings.push(format!(
        "profile `{}` is marked single-player; managed launches add `{}`. A manual launch must add the same argument yourself (for example in Steam launch options).",
        profile.name,
        arguments.join(" ")
    ));
}

/// Recorded `step_choices` that no longer match profile content do nothing;
/// preflight names them so a decision is re-recorded before a run.
fn push_stale_step_choice_warning(
    outcome: &mut PreflightOutcome,
    game_root: &Path,
    profile_name: &str,
)
{
    let Ok(problems) = super::compat::stale_step_choices(game_root, profile_name)
    else
    {
        return;
    };
    if problems.is_empty()
    {
        return;
    }
    let sample: Vec<String> = problems.iter().take(PROBLEM_SAMPLE_LIMIT).cloned().collect();
    outcome.warnings.push(format!(
        "{} recorded step choice(s) no longer match profile content; re-record with `step-choice` or clear with `step-unchoice`. Examples: {}",
        problems.len(),
        sample.join("; ")
    ));
}

/// Words too generic to identify a mod in an author's incompatibility line;
/// matching them would warn about unrelated mods.
const GENERIC_README_CONFLICT_WORDS: [&str; 21] = [
    "with", "from", "version", "latest", "other", "files", "file", "folder", "mods", "mod",
    "the", "and", "enb", "reshade", "preset", "presets", "shader", "shaders", "settings",
    "first", "main",
];

struct EnabledModFacts
{
    id: String,
    name: Option<String>,
    conflicts: Vec<ReadmeConflictEntry>,
}

/// The package's own readme can name mods it considers incompatible. Compare
/// each author line with the other enabled mods and warn on a plausible name
/// match, carrying the author's line as evidence; the manager cannot know
/// whether every variant/version mentioned is present, so this is a warning.
fn push_readme_conflict_warnings(outcome: &mut PreflightOutcome, profile: &ProfileJson)
{
    let mut mods = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        mods.push(EnabledModFacts {
            id: config.id,
            name: config.name,
            conflicts: config.readme_conflicts,
        });
    }
    for owner in &mods
    {
        push_owner_readme_conflicts(outcome, owner, &mods);
    }
}

fn push_owner_readme_conflicts(
    outcome: &mut PreflightOutcome,
    owner: &EnabledModFacts,
    mods: &[EnabledModFacts],
)
{
    for conflict in &owner.conflicts
    {
        let text = conflict_match_text(&conflict.text);
        let line = text.to_ascii_lowercase();
        // A config imported before the classifier learned this distinction may
        // still carry generic advice; never accuse a mod named by coincidence.
        if is_conditional_conflict_advice(&line)
        {
            continue;
        }
        for other in mods.iter().filter(|other| other.id != owner.id)
        {
            if !has_readme_conflict_name(&line, other, owner)
            {
                continue;
            }
            outcome.warnings.push(format!(
                "`{}` readme lists `{}` as incompatible: {} ({}); disable one or review the mod's instructions",
                owner.id, other.id, conflict.text, conflict.evidence
            ));
        }
    }
}

/// The part of a stored conflict entry that can name another mod. Entries
/// combine the bullet with the rule that declared it (`* Nude Mod — ## WARNING
/// Incompatible with German version!`). A warning/note rule describes the
/// bullet's own property, so only the rule's object names a mod; matching the
/// bullet too would accuse every mod that shares its words. List-shaped rules
/// ("These mods are NOT compatible with this preset:") keep the whole entry,
/// because there the bullet is the named target.
fn conflict_match_text(text: &str) -> &str
{
    let Some((_label, rule)) = text.split_once(" — ") else {
        return text;
    };
    let rule_head = rule
        .trim_start()
        .trim_start_matches(['#', '!'])
        .trim_start()
        .to_ascii_lowercase();
    let warning_rule = rule_head.starts_with("warning")
        || rule_head.starts_with("note")
        || rule_head.starts_with("caution");
    return if warning_rule { rule } else { text };
}

fn has_readme_conflict_name(
    line: &str,
    other: &EnabledModFacts,
    owner: &EnabledModFacts,
) -> bool
{
    // A token the author uses to name their own mod is the sentence's subject,
    // not a named target: "RoSA is not compatible with servers that modify the
    // map" must not accuse every mod whose name also contains RoSA.
    let subject_tokens = distinctive_tokens(owner);
    if has_tokens_mentioned_in_line(line, &other.id, &subject_tokens)
    {
        return true;
    }
    return other
        .name
        .as_deref()
        .is_some_and(|name| has_tokens_mentioned_in_line(line, name, &subject_tokens));
}

/// The tokens of a mod's id and name that can meaningfully name a mod: long
/// enough to be distinctive, not numeric, not generic mod vocabulary.
fn distinctive_tokens(facts: &EnabledModFacts) -> BTreeSet<String>
{
    let sources = std::iter::once(&facts.id).chain(facts.name.as_ref());
    let mut tokens = BTreeSet::new();
    for source in sources
    {
        for token in source
            .to_ascii_lowercase()
            .split(|character: char| !character.is_ascii_alphanumeric())
        {
            let distinctive = token.len() >= MIN_TOKEN_CHARS
                && !token.chars().all(|character| character.is_ascii_digit())
                && !GENERIC_README_CONFLICT_WORDS.contains(&token);
            if distinctive
            {
                tokens.insert(token.to_string());
            }
        }
    }
    return tokens;
}

/// Whether any distinctive token of `haystack` appears as a whole word in the
/// lowercased line. Numeric fragments, short words and generic mod vocabulary
/// are ignored, so "other ENB preset" cannot accuse every ENB mod.
fn has_tokens_mentioned_in_line(line: &str, haystack: &str, subject_tokens: &BTreeSet<String>) -> bool
{
    let words: BTreeSet<&str> = line
        .split(|character: char| !character.is_alphanumeric())
        .collect();
    let lower = haystack.to_ascii_lowercase();
    return lower
        .split(|character: char| !character.is_alphanumeric())
        .any(|token| {
            token.len() >= MIN_TOKEN_CHARS
                && !token.chars().all(|character| character.is_ascii_digit())
                && !GENERIC_README_CONFLICT_WORDS.contains(&token)
                && !subject_tokens.contains(token)
                && words.contains(token)
        });
}

/// An enabled mod with nothing a run can deploy is invisible: no roots and no
/// manual step. When its content sits under option folders, the missing
/// selection is the fix, so name the choices and the re-import command.
fn push_no_content_warning(outcome: &mut PreflightOutcome, config: &ModConfigJson)
{
    if config.available_options.is_empty()
    {
        outcome.warnings.push(format!(
            "{} is enabled but has no install roots or manual steps; a run would copy nothing (see `mod info {}`)",
            config.id, config.id
        ));
        return;
    }
    let listed: Vec<String> = config
        .available_options
        .iter()
        .take(EVIDENCE_LIMIT)
        .map(|option| format!("\"{option}\""))
        .collect();
    let hidden = config.available_options.len().saturating_sub(listed.len());
    let suffix = if hidden > 0
    {
        format!(", … {hidden} more")
    }
    else
    {
        String::new()
    };
    let sample = format!("{}{suffix}", listed.join(", "));
    outcome.warnings.push(format!(
        "{} is enabled but installs nothing: all of its content is under option folders and none is selected. Select one with `option {} <option> on` (choices: {}), or re-import {} with --include <option> (or --all-options)",
        config.id, config.id, sample, config.package.display()
    ));
}

/// A mod whose whole payload is manual steps copies nothing in a run. The
/// "needs N manual step(s)" note reads as a side task; for this mod it is
/// everything, so an enabled profile entry is otherwise a silent no-op. An
/// approval recorded before approvals required a root does not change that,
/// so the warning says so when one is present.
fn push_manual_only_warning(outcome: &mut PreflightOutcome, config: &ModConfigJson, steps: usize)
{
    let approval = if config.review.as_deref() == Some("approved")
    {
        " Its approval does not make it install anything."
    }
    else
    {
        ""
    };
    outcome.warnings.push(format!(
        "{} is enabled but installs nothing: it has no install roots, and its {steps} manual step(s) are all of its content, done outside the manager or not at all.{approval} (see `mod info {}`)",
        config.id, config.id
    ));
}

/// A qualifier for the manual-step warning: the number includes steps that are
/// alternatives (one installer per choice, F56 groups) or that live inside
/// option folders and apply only when that option is included.
fn manual_step_alternative_note(config: &ModConfigJson) -> String
{
    let has_choice_groups = config
        .manual_payloads
        .iter()
        .any(|payload| payload.choice_group.is_some());
    let inside_options = config.manual_payloads.iter().any(|payload| {
        let path = normalize_path(&payload.path).to_ascii_lowercase();
        config.available_options.iter().any(|option| {
            let option = normalize_path(option).to_ascii_lowercase();
            !option.is_empty() && is_path_option_match(&path, &option)
        })
    });
    return match (has_choice_groups, inside_options)
    {
        (true, true) => {
            "; alternative installers (apply one per choice) and option-folder steps (apply only when included)"
                .to_string()
        }
        (true, false) => "; alternative installers — apply one per choice".to_string(),
        (false, true) => {
            "; option-folder steps apply only when that option is included".to_string()
        }
        (false, false) => String::new(),
    };
}

fn is_path_option_match(path: &str, option: &str) -> bool
{
    return path == option || path.starts_with(&format!("{option}/"));
}
