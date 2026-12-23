//! Install-option folders a readme names in prose and confirms as siblings, and sources that belong to another option.

use super::{PackageReport, BTreeSet, normalize_path, PackageEntry, BTreeMap, package_folder_paths, is_documentation_path, is_uninstall_path, is_path_under_folder};

/// Matching heuristics shared by the analysis parts.
pub(in crate::planning::analysis) const MATCH_MIN_WORD_CHARS: usize = 2;

pub(in crate::planning::analysis) const MATCH_MIN_WORDS: usize = 2;

/// A readme often names install choices in prose ("two main different install
/// options, HPS … and LED …", "you have the option to choose …"). When such a
/// line names sibling folders by a distinctive word, those folders are
/// alternatives; record them so the option machinery sees the same choice the
/// readme states.
pub(in crate::planning::analysis) fn add_readme_install_options(report: &mut PackageReport)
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
pub(in crate::planning::analysis) fn readme_install_option_paths(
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

pub(in crate::planning::analysis) fn has_install_choices_mention(line: &str) -> bool
{
    return has_explicit_choice_mention(line)
        || (line.contains("option") && (line.contains(" or ") || line.contains("choose")));
}

/// Cues that say "pick one" without relying on the word options alone.
pub(in crate::planning::analysis) fn has_explicit_choice_mention(line: &str) -> bool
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
pub(in crate::planning::analysis) fn readme_matched_option_folders(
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

/// Whether a folder is already an option, documentation, or an uninstall
/// artifact — never a new readme-named choice.
pub(in crate::planning::analysis) fn is_folder_not_a_choice(path: &str, known: &BTreeSet<String>) -> bool
{
    return known.contains(path)
        || is_documentation_path(path)
        || is_uninstall_path(path);
}

pub(in crate::planning::analysis) const MIN_OPTION_LABEL_CHARS: usize = 3;

/// Words that appear in every install readme and therefore identify nothing.
pub(in crate::planning::analysis) fn is_distinctive_option_label(token: &str) -> bool
{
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
pub(in crate::planning::analysis) fn is_candidate_ancestor(option: &str, candidate_sources: &[String]) -> bool
{
    let option_lower = normalize_path(option).to_ascii_lowercase();
    let prefix = format!("{option_lower}/");
    return candidate_sources.iter().any(|source| source.starts_with(&prefix));
}

/// Whether a readme under one install option inferred a source inside a
/// different option of the same package: the readme describes its own variant,
/// so the sibling's files are not its payload.
pub(in crate::planning::analysis) fn is_source_of_another_option(
    source: &str,
    document_path: &str,
    option_groups: &[String],
) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    let document = normalize_path(document_path).to_ascii_lowercase();
    let options: Vec<String> = option_groups
        .iter()
        .map(|option| normalize_path(option).to_ascii_lowercase())
        .collect();
    let Some(owner) = options
        .iter()
        .filter(|option| return is_path_under_folder(&document, option))
        .max_by_key(|option| return option.len())
    else
    {
        return false;
    };
    if is_path_under_folder(&source, owner)
    {
        return false;
    }
    return options
        .iter()
        .any(|option| option != owner && is_path_under_folder(&source, option));
}
