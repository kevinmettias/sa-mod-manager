//! Where a readme says a shipped file goes inside a game archive (`update.rpf`, `gta3.img`).

use super::{PackageReport, BTreeSet, normalize_path, readme_line_contexts, is_documentation_path, is_uninstall_path, ManualPayload, name_words, has_line_token, LineNeedle, file_stem, ReadmeLineContext};

/// A readme that states where a shipped file goes inside a game archive
/// ("Gameconfig Installation path : Mods/Update/update.rpf/common/data/") tells
/// the user what to do, but the manager cannot edit archives. Turn the
/// statement into a manual step for each named file, with the tool the game's
/// package names for such an archive, instead of leaving its folder as one
/// opaque manual placement.
pub(in crate::planning::analysis) fn attach_readme_archive_destinations(
    report: &mut PackageReport,
    context: &crate::game::GameContext,
)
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
        for line_context in readme_line_contexts(&document.text)
        {
            let line = line_context.original.as_str();
            let lower = line.to_ascii_lowercase();
            if !has_archive_content_claim(&lower)
            {
                continue;
            }
            let Some(destination) = archive_claim_destination(&line_context, &lower) else {
                continue;
            };
            let tool = archive_tool(&destination, context);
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
                    tool: tool.map(str::to_string),
                    document: document.path.clone(),
                    line_number: line_context.line_number,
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

pub(in crate::planning::analysis) struct ArchiveDestinationClaim
{
    pub(in crate::planning::analysis) entry_path: String,
    pub(in crate::planning::analysis) line: String,
    pub(in crate::planning::analysis) destination: String,
    /// The tool the game's package names for this kind of archive.
    pub(in crate::planning::analysis) tool: Option<String>,
    pub(in crate::planning::analysis) document: String,
    pub(in crate::planning::analysis) line_number: usize,
}

/// What a step calls its tool when no package names one for the archive.
const UNNAMED_ARCHIVE_TOOL: &str = "archive editor";

/// The tool the game's package names for putting files into the archive a
/// destination names.
fn archive_tool<'a>(destination: &str, context: &'a crate::game::GameContext) -> Option<&'a str>
{
    let lower = destination.to_ascii_lowercase();
    return crate::settings::archive_extensions()
        .iter()
        .filter(|extension| return lower.contains(&format!(".{extension}")))
        .find_map(|extension| return context.manual_payload_rule(extension))
        .map(|(tool, _)| return tool);
}

/// Record one file's archive insertion. A generic payload from the adapter's
/// extension rule is upgraded with the readme's specific evidence; a payload
/// that already names a readme line keeps the stronger evidence.
pub(in crate::planning::analysis) fn attach_archive_claim(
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
    let how = match &claim.tool
    {
        Some(tool) => tool.clone(),
        None => "a tool that edits this kind of archive".to_string(),
    };
    let tool = claim.tool.unwrap_or_else(|| return UNNAMED_ARCHIVE_TOOL.to_string());
    let reason = format!(
        "readme states this file goes inside `{}`; apply it with {how} - the manager does not edit archives",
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
        let generic = payload.readme_evidence.is_none() && payload.tool == tool;
        if generic
        {
            payload.reason = reason;
            payload.readme_evidence = Some(evidence);
        }
        return;
    }
    report.manual_payloads.push(ManualPayload {
        path,
        tool,
        reason,
        readme_evidence: Some(evidence),
        choice_group: None,
    });
}

/// Whether the line names a folder that contains this file: a sentence that
/// says "transfer files from the anims folder … anim.img" claims every file
/// under `anims/`, not only the ones it names one by one.
pub(in crate::planning::analysis) fn has_folder_containing_name(line_lower: &str, path: &str) -> bool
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
pub(in crate::planning::analysis) fn archive_target_path(path: &str) -> Option<String>
{
    let mut prefix: Vec<&str> = Vec::new();
    for segment in path.split('/')
    {
        prefix.push(segment);
        let lower = segment.trim().to_ascii_lowercase();
        if has_archive_extension(&lower)
        {
            return Some(prefix.join("/"));
        }
    }
    return None;
}

fn has_archive_extension(lower: &str) -> bool
{
    return crate::settings::archive_extensions().iter().any(|extension| {
        let extension = extension.trim_start_matches('.').to_ascii_lowercase();
        return !extension.is_empty() && lower.ends_with(&format!(".{extension}"));
    });
}

/// The readme token naming an archive destination (`update.rpf`,
/// `models/gta3.img`), with sentence punctuation trimmed. Matching is
/// case-insensitive; the token is returned as the author wrote it.
pub(in crate::planning::analysis) fn archive_destination_token(line: &str) -> Option<String>
{
    let token = line.split_whitespace().find(|token| {
        let lower = token.to_ascii_lowercase();
        return crate::settings::archive_extensions().iter().any(|extension| {
            let extension = extension.trim_start_matches('.').to_ascii_lowercase();
            return !extension.is_empty() && lower.contains(&format!(".{extension}"));
        });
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

/// Whether the line names this entry: `Some(true)` when it names the file
/// itself, `Some(false)` when it names only a folder containing it. An
/// extensionless file's name is an ordinary word in the line ("WEAPONS" in
/// "weapons.img"), so only a folder name may claim it.
pub(in crate::planning::analysis) fn archive_entry_names(line_lower: &str, path_lower: &str) -> Option<bool>
{
    let has_extension = path_lower
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(stem, extension)| !stem.is_empty() && !extension.is_empty());
    let names_file = has_extension && has_file_stem_mention(line_lower, &file_stem(path_lower));
    let names_folder = has_folder_containing_name(line_lower, path_lower);
    if !names_file && !names_folder
    {
        return None;
    }
    return Some(names_file);
}

pub(in crate::planning::analysis) const MIN_EVIDENCE_STEM_CHARS: usize = 5;

/// Whether the line names the stem as a whole word. Short stems are ordinary
/// words (`wad`, `hud`) and match prose too readily.
pub(in crate::planning::analysis) fn has_file_stem_mention(line_lower: &str, stem: &str) -> bool
{
    if stem.len() < MIN_EVIDENCE_STEM_CHARS
    {
        return false;
    }
    let is_boundary = |character: Option<char>| {
        character.is_none_or(|character| !character.is_ascii_alphanumeric())
    };
    for (index, matched) in line_lower.match_indices(stem)
    {
        let Some((head, rest)) = line_lower.split_at_checked(index) else {
            continue;
        };
        let Some(tail) = rest.strip_prefix(matched) else {
            continue;
        };
        if is_boundary(head.chars().next_back()) && is_boundary(tail.chars().next())
        {
            return true;
        }
    }
    return false;
}

/// Whether the line actually moves content into an archive. A step header
/// ("Open weapons.img located in …") names one but does not copy into it; only
/// a transfer verb makes a claim.
pub(in crate::planning::analysis) fn has_archive_content_claim(line_lower: &str) -> bool
{
    let verbs = [
        "drag", "drop", "copy", "install", "put", "place", "move", "transfer", "import",
    ];
    return verbs.iter().any(|verb| line_lower.contains(verb));
}

/// The destination archive of a claim: the archive a step header opened, when
/// the line says "into the archive"; otherwise the archive token named on the
/// line itself.
pub(in crate::planning::analysis) fn archive_claim_destination(context: &ReadmeLineContext, line_lower: &str) -> Option<String>
{
    let names_the_archive = line_lower.contains("into the archive");
    if names_the_archive
    {
        if let Some(step) = &context.step_archive
        {
            return Some(step.clone());
        }
    }
    return archive_destination_token(&context.original);
}
