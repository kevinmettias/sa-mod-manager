
/// A readme often names install choices in prose ("two main different install
/// options, HPS … and LED …", "you have the option to choose …"). When such a
/// line names sibling folders by a distinctive word, those folders are
/// alternatives; record them so the option machinery sees the same choice the
/// readme states.
fn add_readme_install_options(report: &mut PackageReport)
{
    let known: BTreeSet<String> = report.option_groups.iter().cloned().collect();
    let mut options: BTreeSet<String> = BTreeSet::new();
    for document in &report.readme_documents
    {
        for raw in document.text.lines()
        {
            let readme_install_option_paths_value = readme_install_option_paths(raw, &report.entries, &known);
            options.extend(readme_install_option_paths_value);
        }
    }
    // A readme "choice" that names a parent of the package's own install
    // candidates would mark the main payload optional and leave the plan with
    // nothing when no option is included (iCEnhancer imported with zero roots
    // once enough option readmes were parsed to name "Main Files").
    let candidate_sources: Vec<String> = report
        .install_candidates
        .iter()
        .map(|candidate| normalize_path(&candidate.source_root).to_ascii_lowercase())
        .collect();
    options.retain(|option| !is_candidate_ancestor(option, &candidate_sources));
    if options.is_empty()
    {
        return;
    }
    report.context_hints.insert(
        "readme names install choices; those folders are options — include one".to_string(),
    );
    report.option_groups.extend(options);
}

/// Option folders named by one readme line and confirmed as siblings; empty
/// unless the line names at least two folders under one parent.
fn readme_install_option_paths(
    raw: &str,
    entries: &[PackageEntry],
    known: &BTreeSet<String>,
) -> Vec<String>
{
    let line = raw.trim().to_ascii_lowercase();
    if !has_install_choices_mention(&line)
    {
        return Vec::new();
    }
    let words: BTreeSet<&str> = line
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| word.len() >= MATCH_MIN_WORD_CHARS)
        .collect();
    let mut paths = Vec::new();
    for (_, matched) in readme_matched_option_folders(entries, &words, known)
    {
        if matched.len() >= MATCH_MIN_WORDS
        {
            paths.extend(matched);
        }
    }
    return paths;
}

fn has_install_choices_mention(line: &str) -> bool
{
    return has_explicit_choice_mention(line)
        || (line.contains("option") && (line.contains(" or ") || line.contains("choose")));
}

/// Cues that say "pick one" without relying on the word options alone.
fn has_explicit_choice_mention(line: &str) -> bool
{
    return line.contains("install option")
        || line.contains("installation option")
        || line.contains("option to choose")
        || line.contains("options to choose")
        || line.contains("choose one of")
        || line.contains("choose between");
}

/// Sibling folders whose distinctive name words the line names, keyed by
/// parent so a choice only forms among siblings.
fn readme_matched_option_folders(
    entries: &[PackageEntry],
    words: &BTreeSet<&str>,
    known: &BTreeSet<String>,
) -> BTreeMap<String, Vec<String>>
{
    let mut by_parent: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for path in package_folder_paths(entries)
    {
        if is_folder_not_a_choice(&path, known)
        {
            continue;
        }
        let name = path
            .rsplit('/')
            .next()
            .unwrap_or(&path)
            .to_ascii_lowercase();
        let matched = name
            .split(|character: char| !character.is_ascii_alphanumeric())
            .any(|token| is_distinctive_option_label(token) && words.contains(token));
        if !matched
        {
            continue;
        }
        let parent = path
            .rsplit_once('/')
            .map(|(parent, _)| parent.to_string())
            .unwrap_or_default();
        by_parent.entry(parent).or_default().push(path);
    }
    return by_parent;
}

/// Every folder in the package, including folders implied only by a file's
/// path (a zip need not store directory entries).
fn package_folder_paths(entries: &[PackageEntry]) -> BTreeSet<String>
{
    let mut folders = BTreeSet::new();
    for entry in entries
    {
        let path = normalize_path(&entry.path);
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let folder_count = if entry.is_dir
        {
            parts.len()
        }
        else
        {
            parts.len().saturating_sub(1)
        };
        for index in 1..=folder_count
        {
            folders.insert(parts[..index].join("/"));
        }
    }
    return folders;
}

/// Whether a folder is already an option, documentation, or an uninstall
/// artifact — never a new readme-named choice.
fn is_folder_not_a_choice(path: &str, known: &BTreeSet<String>) -> bool
{
    return known.contains(path)
        || is_documentation_path(path)
        || is_uninstall_path(path);
}

/// Words that appear in every install readme and therefore identify nothing.
fn is_distinctive_option_label(token: &str) -> bool
{
    const MIN_OPTION_LABEL_CHARS: usize = 3;
    if token.len() < MIN_OPTION_LABEL_CHARS
    {
        return false;
    }
    return !matches!(
        token,
        "the" | "and"
            | "for"
            | "with"
            | "you"
            | "your"
            | "use"
            | "uses"
            | "using"
            | "also"
            | "file"
            | "files"
            | "folder"
            | "folders"
            | "game"
            | "gta"
            | "mod"
            | "mods"
            | "option"
            | "options"
            | "install"
            | "installation"
            | "installer"
            | "manual"
            | "choose"
            | "select"
            | "selection"
            | "version"
            | "versions"
            | "main"
            | "two"
            | "three"
            | "different"
            | "contains"
            | "have"
            | "this"
            | "that"
            | "from"
            | "into"
            | "put"
            | "copy"
            | "drag"
            | "drop"
            | "readme"
            | "txt"
            | "text"
    );
}

/// Whether an option path strictly contains one of the package's candidate
/// sources, which would make the main payload optional.
fn is_candidate_ancestor(option: &str, candidate_sources: &[String]) -> bool
{
    let option_lower = normalize_path(option).to_ascii_lowercase();
    let prefix = format!("{option_lower}/");
    return candidate_sources.iter().any(|source| source.starts_with(&prefix));
}

/// A readme that states where a shipped file goes inside a game archive
/// ("Gameconfig Installation path : Mods/Update/update.rpf/common/data/") tells
/// the user what to do, but the manager cannot edit archives. Turn the
/// statement into an actionable OpenIV manual step for each named file instead
/// of leaving its folder as one opaque manual placement.
fn attach_readme_archive_destinations(report: &mut PackageReport)
{
    // A path an install candidate already owns is a real install operation;
    // an archive note for it would describe a second, conflicting placement.
    let covered: BTreeSet<String> = report
        .install_candidates
        .iter()
        .flat_map(|candidate| candidate.file_paths.iter())
        .map(|path| normalize_path(path).to_ascii_lowercase())
        .collect();
    let mut claims: Vec<(bool, ArchiveDestinationClaim)> = Vec::new();
    for document in &report.readme_documents
    {
        for context in readme_line_contexts(&document.text)
        {
            let line = context.original.as_str();
            let lower = line.to_ascii_lowercase();
            if !has_archive_content_claim(&lower)
            {
                continue;
            }
            let Some(destination) = archive_claim_destination(&context, &lower) else {
                continue;
            };
            for entry in report.entries.iter().filter(|entry| !entry.is_dir)
            {
                let path = normalize_path(&entry.path).to_ascii_lowercase();
                let Some(names_file) = archive_entry_names(&lower, &path) else {
                    continue;
                };
                let claim = ArchiveDestinationClaim {
                    entry_path: normalize_path(&entry.path),
                    line: line.to_string(),
                    destination: destination.clone(),
                    document: document.path.clone(),
                    line_number: context.line_number,
                };
                // A line naming the file itself is stronger evidence than one
                // naming the folder that contains it; apply those first.
                claims.push((!names_file, claim));
            }
        }
    }
    claims.sort_by_key(|(folder_only, _)| *folder_only);
    for (_, claim) in claims
    {
        attach_archive_claim(report, &covered, claim);
    }
}

struct ArchiveDestinationClaim
{
    entry_path: String,
    line: String,
    destination: String,
    document: String,
    line_number: usize,
}

/// Record one file's archive insertion. A generic payload from the adapter's
/// extension rule is upgraded with the readme's specific evidence; a payload
/// that already names a readme line keeps the stronger evidence.
fn attach_archive_claim(
    report: &mut PackageReport,
    covered: &BTreeSet<String>,
    claim: ArchiveDestinationClaim,
)
{
    let path = claim.entry_path;
    if covered.contains(&path.to_ascii_lowercase())
    {
        return;
    }
    if is_documentation_path(&path) || is_uninstall_path(&path)
    {
        return;
    }
    let reason = format!(
        "readme states this file goes inside `{}`; apply it with OpenIV - the manager does not edit archives",
        claim.destination
    );
    let evidence = format!(
        "{} line {}: {}",
        claim.document, claim.line_number, claim.line
    );
    let existing = report
        .manual_payloads
        .iter_mut()
        .find(|payload| normalize_path(&payload.path).eq_ignore_ascii_case(&path));
    if let Some(payload) = existing
    {
        let generic = payload.readme_evidence.is_none() && payload.tool == "OpenIV";
        if generic
        {
            payload.reason = reason;
            payload.readme_evidence = Some(evidence);
        }
        return;
    }
    report.manual_payloads.push(ManualPayload {
        path,
        tool: "OpenIV".to_string(),
        reason,
        readme_evidence: Some(evidence),
        choice_group: None,
    });
}

/// Whether the line names a folder that contains this file: a sentence that
/// says "transfer files from the anims folder … anim.img" claims every file
/// under `anims/`, not only the ones it names one by one.
fn has_folder_containing_name(line_lower: &str, path: &str) -> bool
{
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    return parts.iter().any(|folder| {
        let words = name_words(&folder.to_ascii_lowercase());
        return !words.is_empty()
            && has_line_token(LineNeedle { line: line_lower, needle: &words });
    });
}

/// The container archive a game-relative destination names, or lies inside.
/// Content placed "inside" it is an archive insertion, never a copy.
fn archive_target_path(path: &str) -> Option<String>
{
    let mut prefix: Vec<&str> = Vec::new();
    for segment in path.split('/')
    {
        prefix.push(segment);
        let lower = segment.trim().to_ascii_lowercase();
        if lower.ends_with(".img") || lower.ends_with(".rpf")
        {
            return Some(prefix.join("/"));
        }
    }
    return None;
}

/// The readme token naming an archive destination (`update.rpf`,
/// `models/gta3.img`), with sentence punctuation trimmed. Matching is
/// case-insensitive; the token is returned as the author wrote it.
fn archive_destination_token(line: &str) -> Option<String>
{
    let token = line.split_whitespace().find(|token| {
        let lower = token.to_ascii_lowercase();
        lower.contains(".rpf") || lower.contains(".img")
    })?;
    let token = token.trim_matches(|character: char| {
        matches!(
            character,
            '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | ',' | ';' | ':' | '!' | '?'
        )
    });
    if token.is_empty()
    {
        return None;
    }
    return Some(token.to_string());
}


/// A readme often describes what each shipped file is (`RSE5.3_StandardFull.oiv
/// => Full Mod`, `Fivem Files Folder => server files`). That prose was only
/// used for install instructions, so a manual step lost the author's own
/// description. Attach the first readme line naming the payload's file (or its
/// parent folder) as evidence.
fn attach_readme_payload_evidence(report: &mut PackageReport)
{
    for payload in &mut report.manual_payloads
    {
        // A step built from a readme statement already carries that line, which
        // is more specific than a later name match.
        if payload.readme_evidence.is_some()
        {
            continue;
        }
        let keys = payload_evidence_keys(&payload.path);
        payload.readme_evidence = find_readme_line(&report.readme_documents, &keys);
    }
}
