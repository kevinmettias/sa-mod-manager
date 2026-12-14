/// Matching heuristics shared by the analysis parts.
const MATCH_MIN_WORD_CHARS: usize = 2;
const MATCH_MIN_WORDS: usize = 2;
const MATCH_MIN_MEMBERS: usize = 2;
const MATCH_MIN_PATH_PARTS: usize = 2;
const MATCH_MIN_EVIDENCE_CHARS: usize = 5;
// the macro expands to one typed call or expression, so the type checker still checks the arguments at the call site
macro_rules! readme_insight {
    ($kind:expr, $title:expr, $detail:expr, $meta:expr $(,)?) => {
        build_readme_insight(
            $kind,
            ReadmeInsightText {
                title: $title,
                detail: $detail,
            },
            $meta,
        )
    };
}

use crate::prelude::*;

/// Analysis switches. `deep` inspects archives nested inside the package
/// (bounded by depth and the shared extraction budget) so their shapes are
/// reported before import.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AnalyzeOptions
{
    pub(crate) deep: bool,
}

/// Option-group source roots detected in a package, normalized for `--include`.
/// Used by `--all-options` so optional folders are a deliberate choice rather
/// than silently skipped.
pub(crate) fn detected_option_sources(report: &PackageReport) -> BTreeSet<String>
{
    return report
        .option_groups
        .iter()
        .map(|option| normalize_path(option))
        .filter(|option| !option.is_empty() && option != ".")
        .collect();
}

pub(crate) fn analyze_package(package: &Path, game_root: &Path) -> Result<PackageReport, AppError>
{
    return analyze_package_with_options(package, game_root, AnalyzeOptions::default());
}

pub(crate) fn analyze_package_with_options(
    package: &Path,
    game_root: &Path,
    options: AnalyzeOptions,
) -> Result<PackageReport, AppError>
{
    let kind = package_kind_or_error(package)?;
    let entries = package_entries(package)?;
    let mut report = empty_package_report(package, game_root, kind, entries);
    collect_wrap_manifest_roots(&mut report)?;
    classify_entries(&mut report);
    report.manual_payloads =
        collect_manual_payloads(&report.game_root, &report.entries, &report.install_candidates);
    report.package_metadata = collect_package_metadata(&report.package, &report.entries);
    report.shape = Some(classify_package_shape(&report.entries));
    collect_readme_documents(&mut report)?;
    apply_readme_placement_vetoes(&mut report);
    // Install options are discovered before instructions are parsed so a readme
    // inside one variant can be kept from borrowing its sibling's files.
    add_readme_install_options(&mut report);
    collect_readme_instructions(&mut report);
    apply_readme_placement_instructions(&mut report);
    apply_readme_author_sources(&mut report);
    order_overlay_candidates(&mut report.install_candidates);
    attach_readme_archive_destinations(&mut report);
    let synthesize_unrecognized_payloads_value = synthesize_unrecognized_payloads(
        &report.entries,
        &report.install_candidates,
        &report.manual_payloads,
        &report.option_groups,
    );
    report.manual_payloads.extend(synthesize_unrecognized_payloads_value);
    attach_readme_payload_evidence(&mut report);
    mark_manual_payload_choice_groups(&mut report);
    collect_readme_insights(&mut report);
    if options.deep
    {
        collect_nested_archive_inspections(&mut report)?;
    }
    return Ok(report);
}

/// Depth cap for deep inspection; matches the extractor's nested-archive cap.
const DEEP_INSPECT_MAX_DEPTH: usize = 3;

fn package_kind_or_error(package: &Path) -> Result<PackageKind, AppError>
{
    // A later volume of a split archive cannot be read on its own; point at the
    // first volume rather than failing with the extractor's raw error.
    if let MultiVolumePart::Later(number) = multi_volume_part(package)
    {
        return Err(AppError::Usage(format!(
            "`{}` is volume {number} of a multi-volume archive; import the first volume (…part1) and keep every part beside it",
            package.display()
        )));
    }
    if let Some(kind) = PackageKind::from_path(package)
    {
        return Ok(kind);
    }
    // A known external-tool container is a deliberate hand-off, not an unknown
    // format: name the tool so the refusal is actionable.
    let extension = package
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if let Some(container) = external_container(&extension)
    {
        return Err(AppError::Usage(format!(
            "`{}` is a .{extension} package: {}; import it with {} on the game install instead",
            package.display(),
            container.guidance,
            container.tool
        )));
    }
    return Err(AppError::Usage(format!(
        "unsupported package type; expected folder, .zip, .7z, .rar, or .wrap: {}",
        package.display()
    )));
}

/// A nested package being inspected and the extraction context it runs in.
struct NestedPackage<'a>
{
    package: &'a Path,
    entries: &'a [PackageEntry],
    depth: usize,
}

struct Extraction<'a>
{
    work: &'a Path,
    budget: &'a ExtractBudget,
}

/// The package's entries, without what the operating system added to it
/// (`__MACOSX/` resource forks, Finder and Explorer folder metadata): planned,
/// they became install roots of their own.
fn package_entries(package: &Path) -> Result<Vec<PackageEntry>, AppError>
{
    let entries = if package.is_dir()
    {
        list_folder_entries(package)?
    }
    else
    {
        list_archive_entries(package)?
    };
    return Ok(entries
        .into_iter()
        .filter(|entry| !crate::reporting::is_os_metadata_path(&entry.path))
        .collect());
}

fn list_folder_entries(root: &Path) -> Result<Vec<PackageEntry>, AppError>
{
    let mut entries = Vec::new();
    list_folder_entries_inner(root, root, &mut entries)?;
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(entries);
}

fn empty_package_report(
    package: &Path,
    game_root: &Path,
    kind: PackageKind,
    entries: Vec<PackageEntry>,
) -> PackageReport
{
    return PackageReport {
        package: package.to_path_buf(),
        game_root: game_root.to_path_buf(),
        kind,
        entries,
        readmes: Vec::new(),
        readme_documents: Vec::new(),
        readme_instructions: Vec::new(),
        readme_insights: Vec::new(),
        manifest_roots: Vec::new(),
        component_paths: BTreeSet::new(),
        install_candidates: Vec::new(),
        option_groups: Vec::new(),
        conditional_sources: Vec::new(),
        context_hints: BTreeSet::new(),
        risks: BTreeSet::new(),
        manual_payloads: Vec::new(),
        package_metadata: Vec::new(),
        shape: None,
        nested: Vec::new(),
    };
}

fn collect_nested_archive_inspections(report: &mut PackageReport) -> Result<(), AppError>
{
    let work = state_directory(&report.game_root)
        .join("tmp")
        .join(format!("deep-{}", std::process::id()));
    if work.exists()
    {
        fs::remove_dir_all(&work)?;
    }
    fs::create_dir_all(&work)?;
    let budget = ExtractBudget::new();
    let package = report.package.clone();
    let mut nested = Vec::new();
    let outcome = inspect_nested_entries(
        NestedPackage { package: &package, entries: &report.entries, depth: 1 },
        Extraction { work: &work, budget: &budget },
        &mut nested,
    );
    // The temp tree is scratch: remove it whether or not inspection succeeded.
    if let Err(err) = fs::remove_dir_all(&work)
    {
        log_warn!("could not remove deep-inspection scratch {}: {err}", work.display());
    }
    report.nested = nested;
    return outcome;
}

/// Cap on how many entries we enumerate from one archive listing. Matches the
/// extraction entry cap: a listing bigger than what we would ever extract is
/// hostile, and building the entry vector unbounded would let it dictate memory.
const MAX_LISTED_ENTRIES: usize = 500_000;
/// How many readmes are parsed per package. Documents whose content declares
/// installation come first (see `classify_entries`); the rest is a bounded
/// sample, because parsing every option readme let their "copy Optionals -> ."
/// prose collide with the real plan.
const README_SAMPLE_LIMIT: usize = 12;
const INJECTABLE_TABLE_MIN_NUMBERS: usize = 8;
const LANGUAGE_PACK_MIN_HITS: usize = 2;
const LANGUAGE_PACK_BASE_CONFIDENCE: f32 = 0.62;
const LANGUAGE_PACK_HIT_CONFIDENCE: f32 = 0.06;
const LANGUAGE_PACK_MAX_CONFIDENCE: f32 = 0.86;
const SAVED_OVERRIDE_CONFIDENCE: f32 = 0.80;
const EXPLICIT_CLEO_CONFIDENCE: f32 = 0.88;
const CLEO_TEXT_CONFIDENCE: f32 = 0.74;
const ROOT_HINT_CONFIDENCE: f32 = 0.66;
const WRAP_HINT_CONFIDENCE: f32 = 0.62;
const GTA3_IMG_CONFIDENCE: f32 = 0.82;
const COPY_SCORE_BASE: f32 = 0.35;
const COPY_SCORE_VERB_BONUS: f32 = 0.25;
const COPY_SCORE_TARGET_BONUS: f32 = 0.25;
const COPY_SCORE_SOURCE_BONUS: f32 = 0.12;
const COPY_SCORE_CONTENT_BONUS: f32 = 0.06;
const COPY_SCORE_CONTEXT_BONUS: f32 = 0.06;
const COPY_SCORE_AMBIGUITY_PENALTY: f32 = 0.05;
const COPY_SCORE_MAX: f32 = 0.97;
const CONFIDENCE_PERCENT_SCALE: f32 = 100.0;
const MAX_TARGET_PATH_DEPTH: usize = 3;
const MIN_SOURCE_NAME_LEN: usize = 2;
const SHORT_LINE_WORD_LIMIT: usize = 3;
const MANIFEST_README_MAX_BYTES: usize = 64 * 1024;
#[cfg(test)]
const REVIEW_CONFIDENCE_ASSERTION: f32 = 0.85;
const BASIC_COPY_PROPOSAL_CONFIDENCE: f32 = 0.78;
const STRONG_COPY_PROPOSAL_CONFIDENCE: f32 = 0.90;
fn inspect_nested_entries(
    nested: NestedPackage<'_>,
    extraction: Extraction<'_>,
    out: &mut Vec<NestedArchiveInfo>,
) -> Result<(), AppError>
{
    let NestedPackage {
        package,
        entries,
        depth,
    } = nested;
    let Extraction { work, budget } = extraction;
    if depth > DEEP_INSPECT_MAX_DEPTH
    {
        return Ok(());
    }
    for (index, entry) in entries
        .iter()
        .filter(|entry| !entry.is_dir && is_nested_archive_entry(&entry.path))
        .enumerate()
    {
        let Some(file_name) = Path::new(&entry.path).file_name() else {
            continue;
        };
        let dir = work.join(format!("d{depth}-{index}"));
        if let Err(err) = fs::create_dir_all(&dir)
        {
            log_warn!("could not prepare deep-inspection dir for {}: {err}", entry.path);
            continue;
        }
        let inner_file = dir.join(file_name);
        if let Err(err) = extract_archive_entry_to_file(package, &entry.path, &inner_file, budget)
        {
            log_warn!("deep inspection skipped {}: {err}", entry.path);
            continue;
        }
        let inner_entries = match list_archive_entries(&inner_file)
        {
            Ok(entries) => entries,
            Err(err) => {
                log_warn!("deep inspection could not list {}: {err}", entry.path);
                continue;
            }
        };
        out.push(NestedArchiveInfo {
            path: entry.path.clone(),
            depth,
            shape: classify_package_shape(&inner_entries),
            entry_count: inner_entries.len(),
            bytes: entry.size,
        });
        inspect_nested_entries(
        NestedPackage { package: &inner_file, entries: &inner_entries, depth: depth + 1 },
        Extraction { work: &dir, budget },
        out,
    )?;
    }
    return Ok(());
}

fn list_archive_entries(package: &Path) -> Result<Vec<PackageEntry>, AppError>
{
    if let Some(entries) = list_archive_entries_native(package)?
    {
        return Ok(entries);
    }
    let mut entries = Vec::new();
    let mut fields = ArchiveEntryFields::default();

    // Parse the `7z l -slt` output as it streams, so we never buffer the whole
    // listing (which is O(entries)) — only one line plus the entry list we build,
    // and that list is bounded by MAX_LISTED_ENTRIES.
    stream_archive_listing(package, |line| {
        parse_archive_listing_line(line, &mut fields, &mut entries);
        if entries.len() > MAX_LISTED_ENTRIES
        {
            return Err(list_archive_failed_error_detail(
                package,
                b"archive lists more entries than the manager will enumerate",
            ));
        }
        Ok(())
    })?;

    fields.flush_into(&mut entries);

    entries.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(entries);
}

fn stream_archive_listing(
    package: &Path,
    mut on_line: impl FnMut(&str) -> Result<(), AppError>,
) -> Result<(), AppError>
{
    use std::io::BufRead;

    let seven_zip = find_seven_zip().ok_or_else(|| missing_7zip_error_for_package(package))?;
    let mut child = Tool::new(seven_zip)
        .env("LC_ALL", "C") // prefer stable tool output regardless of system locale
        .arg("l")
        .arg("-slt")
        .arg("-sccUTF-8")
        .arg(format!("-p{}", archive_password().unwrap_or_default()))
        .arg("--")
        .arg(package)
        .spawn()?;
    if let Some(stdout) = child.stdout.take()
    {
        let mut reader = std::io::BufReader::new(stdout);
        // unbounded-loop: allow: read_until returns 0 at EOF
        loop
        {
            let mut raw = Vec::new();
            let read = reader.read_until(b'\n', &mut raw)?;
            if read == 0
            {
                break;
            }
            // 7-Zip prints filenames in the console code page, so a legacy
            // archive can emit non-UTF-8 bytes that `lines()` rejects outright.
            // Decode lossily: a mangled name is still a name we can classify.
            let line = String::from_utf8_lossy(&raw);
            let line = line.strip_prefix('\u{feff}').unwrap_or(&line);
            on_line(line.trim_end_matches(['\r', '\n']))?;
        }
    }
    // `wait_with_output` drains the remaining (small) stderr so a genuine 7-Zip
    // failure reports its own reason instead of a bare generic message.
    let output = child.wait_with_output()?;
    if !output.status.success()
    {
        return Err(list_archive_failed_error_detail(package, &output.stderr));
    }
    return Ok(());
}

fn parse_archive_listing_line(
    line: &str,
    fields: &mut ArchiveEntryFields,
    entries: &mut Vec<PackageEntry>,
)
{
    // `7z l -slt` first describes the archive itself (its `Path =` is the path
    // it was given, relative when the caller passed a relative path); entries
    // follow the `----------` separator. The preflight parser skips the header
    // the same way.
    if line.starts_with("----------")
    {
        fields.past_header = true;
        return;
    }
    if !fields.past_header
    {
        return;
    }
    if let Some(value) = strip_listing_key(line, "Path = ")
    {
        fields.flush_into(entries);
        fields.path = Some(value.trim().replace('\\', "/"));
        fields.size = 0;
        fields.is_dir = false;
    }
    else if let Some(value) = strip_listing_key(line, "Size = ")
    {
        fields.size = value.trim().parse().unwrap_or(0);
    }
    else if let Some(value) = strip_listing_key(line, "Folder = ")
    {
        // 7-Zip marks directory entries with `Folder = +`, independent of the
        // localized attribute string.
        if value.trim() == "+"
        {
            fields.is_dir = true;
        }
    }
    else if let Some(value) = strip_listing_key(line, "Attributes = ")
    {
        if value.contains('D')
        {
            fields.is_dir = true;
        }
    }
}

/// Strip a 7-Zip `-slt` property key case-insensitively, tolerant of encoding
/// quirks, so listing parsing does not depend on the exact key casing.
fn strip_listing_key<'a>(line: &'a str, key: &str) -> Option<&'a str>
{
    let head = line.get(..key.len())?;
    return if head.eq_ignore_ascii_case(key)
    {
        Some(&line[key.len()..])
    }
    else
    {
        None
    };
}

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

const MIN_OPTION_LABEL_CHARS: usize = 3;
/// Words that appear in every install readme and therefore identify nothing.
fn is_distinctive_option_label(token: &str) -> bool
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

/// Sibling installer payloads that are alternatives — one `.oiv` per version
/// (`Realism Version` / `Variety Version`), `StandardFull` / `Only Sound` —
/// share a choice group, so the step list shows one decision instead of two
/// files that look jointly required. Sequential installers (`PART ONE` /
/// `PART TWO`) are cumulative and never grouped.
fn mark_manual_payload_choice_groups(report: &mut PackageReport)
{
    let mut groups: BTreeMap<(String, String, String), Vec<usize>> = BTreeMap::new();
    for (index, payload) in report.manual_payloads.iter().enumerate()
    {
        let lower = payload.path.to_ascii_lowercase();
        let Some((_, extension)) = lower.rsplit_once('.') else {
            continue;
        };
        let name = lower.rsplit('/').next().unwrap_or(&lower);
        if is_sequential_installer_name(name)
        {
            continue;
        }
        if !has_choice_marker_mention(name, "")
        {
            continue;
        }
        let parent = lower
            .rsplit_once('/')
            .map(|(parent, _)| parent)
            .unwrap_or("");
        groups
            .entry((parent.to_string(), extension.to_string(), payload.tool.clone()))
            .or_default()
            .push(index);
    }
    for ((parent, extension, _), members) in groups
    {
        if members.len() < MATCH_MIN_MEMBERS
        {
            continue;
        }
        let count = members.len();
        let label = if parent.is_empty()
        {
            "installer choice".to_string()
        }
        else
        {
            parent.clone()
        };
        for index in members
        {
            report.manual_payloads[index].choice_group = Some(label.clone());
        }
        let location = if parent.is_empty() {
            "at the package root".to_string()
        } else {
            format!("under `{parent}`")
        };
        report.context_hints.insert(format!(
            "{count} alternative `.{extension}` packages {location} — apply one"
        ));
    }
}

/// Installer parts that belong together: `PART ONE`/`PART TWO`, disks and
/// volumes are cumulative, not alternatives.
fn is_sequential_installer_name(name: &str) -> bool
{
    return name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| matches!(token, "part" | "disk" | "disc" | "volume"));
}

fn payload_evidence_keys(path: &str) -> Vec<String>
{
    let lower = path.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('/').filter(|part| !part.is_empty()).collect();
    let mut keys = Vec::new();
    let Some(name) = parts.last() else {
        return keys;
    };
    // An extensionless name (`WEAPONS`, `EXPLOSIONS`) is an ordinary word and
    // matches prose; only names with an extension are strong evidence keys.
    if name.contains('.')
    {
        keys.push((*name).to_string());
    }
    if parts.len() >= MATCH_MIN_PATH_PARTS
    {
        let parent = parts[parts.len() - MATCH_MIN_PATH_PARTS];
        // Generic folder names would match almost any readme sentence. Only a
        // distinctive (multi-word or separated) parent is evidence: `textures`
        // appears in ordinary prose ("HD blood textures"), `Fivem Files` does
        // not.
        let generic = [
            "files", "file", "data", "folder", "mods", "add-on", "addon", "replace",
        ];
        let is_distinctive = parent.contains(' ') || parent.contains('-') || parent.contains('_');
        let is_evidence_folder = parent.len() >= MATCH_MIN_EVIDENCE_CHARS && is_distinctive && !generic.contains(&parent);
        if is_evidence_folder
        {
            keys.push(parent.to_string());
        }
    }
    return keys;
}

fn find_readme_line(documents: &[ReadmeDocument], keys: &[String]) -> Option<String>
{
    for document in documents
    {
        let found = document.text.lines().enumerate().find_map(|(index, raw)| {
            let line = raw.trim();
            if line.is_empty()
            {
                return None;
            }
            let lower = line.to_ascii_lowercase();
            if !keys.iter().any(|key| lower.contains(key))
            {
                return None;
            }
            return Some(format!("{} line {}: {line}", document.path, index + 1));
        });
        if found.is_some()
        {
            return found;
        }
    }
    return None;
}

/// A package whose readme rules out the adapter's loader layout must not get a
/// loader root from the mirror heuristic. GTA SA readmes say "not compatible
/// with ModLoader installation" for packages meant to sit directly in the game
/// tree; without this the detector still routes `data/`/`models/` into
/// `modloader/<mod>` and delivers any root-level ASI a second time.
fn apply_readme_placement_vetoes(report: &mut PackageReport)
{
    let Some(adapter) = discover_install_at(&report.game_root).map(|install| install.adapter)
    else
    {
        return;
    };
    let vetoed = report
        .readme_documents
        .iter()
        .any(|document| is_loader_ruled_out(&document.text.to_lowercase(), adapter));
    if !vetoed
    {
        return;
    }
    let mut kept = Vec::with_capacity(report.install_candidates.len());
    let mut absorbed_components = BTreeSet::new();
    let mut absorbed_notes = BTreeSet::new();
    let candidates = std::mem::take(&mut report.install_candidates);
    let has_whole_package_root = candidates
        .iter()
        .any(|candidate| candidate.source_root == ".");
    for mut candidate in candidates
    {
        if !candidate.target_strategy.contains("modloader")
        {
            kept.push(candidate);
            continue;
        }
        candidate.target_strategy = README_VETO_TARGET_STRATEGY.to_string();
        candidate.component_paths.remove(&Component::ModLoaderContent);
        if has_whole_package_root && candidate.source_root != "."
        {
            // The whole-package root mirrored into the game tree already
            // delivers this candidate's files; merge its evidence instead of
            // planning the same destination twice.
            absorbed_components.extend(candidate.component_paths);
            absorbed_notes.extend(candidate.notes);
            continue;
        }
        kept.push(candidate);
    }
    if let Some(root) = kept.iter_mut().find(|candidate| candidate.source_root == ".")
    {
        root.component_paths.extend(absorbed_components);
        root.notes.extend(absorbed_notes);
    }
    report.install_candidates = kept;
    report.context_hints.insert(
        "readme rules out the loader layout; the payload is planned directly in the game tree"
            .to_string(),
    );
}

/// Target strategy for a package whose readme vetoes the loader: not
/// `game root`, which maps to the bootstrap kind and never runs.
const README_VETO_TARGET_STRATEGY: &str = "game directory (loader layout vetoed)";

const MAX_README_BYTES: usize = 16 * 1024;
fn collect_readme_documents(report: &mut PackageReport) -> Result<(), AppError>
{
    let mut documents = Vec::new();
    let mut injectable = Vec::new();
    for readme in report.readmes.iter().take(README_SAMPLE_LIMIT).filter(|readme| !is_change_log_name(readme))
    {
        if let Some(raw) = read_package_text_file(&report.package, readme, MAX_README_BYTES)?
        {
            // Word/HTML install notes carry the same instructions as .txt; strip
            // the markup before any readme analysis sees them.
            let text = document_text(readme, &raw);
            add_readme_context_hints(&text, &mut report.context_hints);
            // ModLoader's std.data claims `.txt` and scans readmes for pasteable
            // data lines (handling/weapon/carcols/…), so a readme full of data can
            // silently inject it once the mod is under `modloader/`. Flag it.
            if has_readme_injectable_table(&text)
            {
                injectable.push(readme.clone());
            }
            documents.push(ReadmeDocument {
                path: readme.clone(),
                text,
            });
        }
    }
    for readme in injectable
    {
        report.risks.insert(format!(
            "readme `{readme}` contains data-table lines; ModLoader's std.data scans .txt files \
             and may inject them as game data — review before installing as ModLoader content"
        ));
    }
    report.readme_documents = documents;
    return Ok(());
}

/// Whether a readme's text carries lines that look like GTA data-table rows (the
/// kind ModLoader's std.data pastes from `.txt`). Conservative: a non-comment line
/// with many numeric fields is the signature of handling.cfg / weapon.dat rows and
/// almost never appears in prose, keeping false positives low.
fn has_readme_injectable_table(text: &str) -> bool
{
    return text.lines().any(|raw| {
        let line = raw.trim();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if line.is_empty()
            || line.starts_with('#')
            || line.starts_with(';')
            || line.starts_with("//")
        {
            return false;
        }
        let numeric = line
            .split(|character: char| character.is_whitespace() || character == ',')
            .filter(|token| {
                let t = token.trim();
                !t.is_empty() && t.parse::<f64>().is_ok()
            })
            .count();
        numeric >= INJECTABLE_TABLE_MIN_NUMBERS
    });
}

fn collect_readme_instructions(report: &mut PackageReport)
{
    let source_candidates = package_source_candidates(report);
    let install = discover_install_at(&report.game_root);
    let adapter = install.as_ref().map(|install| install.adapter);
    let game_root_aliases = install_root_aliases(install.as_ref());
    let line_inputs = ReadmeLineInputs {
        source_candidates: &source_candidates,
        adapter,
        game_root_aliases: &game_root_aliases,
    };
    let mut instructions = Vec::new();
    for document in &report.readme_documents
    {
        // A changelog describes what once changed, not how to install this
        // package: its "fixed the CLEO copy" lines are not instructions.
        if is_change_log_document(&document.path)
        {
            continue;
        }
        for instruction in readme_document_instructions(document, &line_inputs, report)
        {
            add_readme_instruction_hint(&instruction, &mut report.context_hints);
            instructions.push(instruction);
        }
    }
    report.readme_instructions = instructions;
    report.conditional_sources = report.readme_instructions.iter()
        .filter(|instruction| instruction.action == ReadmeAction::ConditionalCopy)
        .filter_map(|instruction| instruction.source.clone()).collect::<BTreeSet<_>>()
        .into_iter().collect();
    crate::planning::conditional_options::register_conditional_options(report);
}

/// A changelog or release-notes document: history prose, never install steps.
fn is_change_log_document(path: &str) -> bool
{
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = match name.rsplit_once('.')
    {
        Some((stem, _)) => stem,
        None => name,
    };
    let words = stem
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    return matches!(
        words.as_str(),
        "changelog"
            | "change log"
            | "changes"
            | "history"
            | "news"
            | "release notes"
            | "releasenotes"
            | "whats new"
            | "what s new"
    );
}

/// Every instruction one readme document contributes. A line naming several
/// asset folders expands into one instruction per folder; otherwise the line
/// yields at most one.
fn readme_document_instructions(
    document: &ReadmeDocument,
    inputs: &ReadmeLineInputs<'_>,
    report: &PackageReport,
) -> Vec<ReadmeInstruction>
{
    let mut instructions = Vec::new();
    // Lowercased in full: a Cyrillic heading ("Без ModLoader") keeps its
    // capital through ASCII-only lowercasing and misses its phrase.
    let document_lower = document.text.to_lowercase();
    for context in readme_line_contexts(&document.text)
    {
        let multi =
            readme_multi_folder_instructions(document, &context, inputs, &report.entries);
        let mut found: Vec<ReadmeInstruction> = if multi.is_empty()
        {
            readme_instruction_from_line(document, &context, inputs, report)
                .map_or_else(Vec::new, |instruction| with_other_named_files(instruction, &context, &report.entries))
        }
        else
        {
            multi
        };
        if is_loader_free_alternative(&context, &document_lower, inputs.adapter)
        {
            found.iter_mut().for_each(offer_without_applying);
        }
        instructions.extend(found);
    }
    return instructions;
}

/// Whether a line belongs to the method for players without the loader (its
/// heading or paragraph says "without Mod Loader") in a readme that also
/// installs through it: the manager installs through the loader, so that
/// method is the other one, not this install's.
fn is_loader_free_alternative(context: &ReadmeLineContext, document_lower: &str, adapter: Option<GameAdapterId>) -> bool
{
    let Some(adapter) = adapter else {
        return false;
    };
    let scope = format!("{} {}", context.section.as_deref().unwrap_or_default(), context.paragraph).to_lowercase();
    let names_loader_free = adapter.loader_free_phrases().iter().any(|phrase| scope.contains(phrase));
    return names_loader_free && !is_loader_ruled_out(document_lower, adapter);
}

/// Keep a copy step as an offer below the automatic threshold, with the
/// reason it is not applied.
fn offer_without_applying(instruction: &mut ReadmeInstruction)
{
    if !matches!(instruction.action, ReadmeAction::Copy)
    {
        return;
    }
    let below_auto = crate::settings::readme_auto_confidence() - MATCH_CONFIDENCE_STEP;
    instruction.confidence = instruction.confidence.min(below_auto);
    instruction
        .confidence_reasons
        .push("the readme's method for players without the loader; the loader's method installs".to_string());
}

fn collect_readme_insights(report: &mut PackageReport)
{
    let mut insights = Vec::new();
    add_instruction_insights(report, &mut insights);
    add_option_set_insights(report, &mut insights);
    add_readme_choice_insights(report, &mut insights);
    add_layout_insights(report, &mut insights);
    add_rule_pack_insights(report, &mut insights);
    add_dry_run_insights(report, &mut insights);
    add_override_insights(report, &mut insights);
    add_language_insights(report, &mut insights);
    report.readme_insights = insights;
}

fn add_instruction_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for instruction in &report.readme_instructions
    {
        let kind = match instruction.action {
            ReadmeAction::Copy => ReadmeInsightKind::Recipe,
            ReadmeAction::Requires => ReadmeInsightKind::Dependency,
            ReadmeAction::Conflict | ReadmeAction::DoNotInstall => ReadmeInsightKind::Conflict,
            ReadmeAction::Optional | ReadmeAction::ConditionalCopy => ReadmeInsightKind::OptionSet,
            ReadmeAction::LoadAfter | ReadmeAction::LoadBefore => ReadmeInsightKind::Conflict,
        };
        let source = instruction.source.as_deref().unwrap_or("unknown source");
        let target = instruction.target.as_deref().unwrap_or("unknown target");
        let detail = match instruction.action {
            ReadmeAction::Copy => format!("recipe step: copy {source} to {target}"),
            ReadmeAction::Requires => format!("dependency requirement: {target}"),
            ReadmeAction::Optional | ReadmeAction::ConditionalCopy => format!("optional or conditional source: {source} -> {target}"),
            ReadmeAction::Conflict => "compatibility warning from readme".to_string(),
            ReadmeAction::LoadAfter | ReadmeAction::LoadBefore => {
                "load-order or priority warning from readme".to_string()
            }
            ReadmeAction::DoNotInstall => "explicit do-not-install warning".to_string(),
        };
        let insight = readme_insight!(
            kind,
            instruction.action.to_string(),
            detail,
            ReadmeInsightMeta {
                source_readme: &instruction.source_readme,
                line_number: instruction.line_number,
                evidence: &instruction.text,
                confidence: instruction.confidence,
                rule_id: &format!("readme.{}", instruction.action),
            },
        );
        insights.push(insight);
    }
}

fn add_option_set_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for option in &report.option_groups
    {
        let insight = readme_insight!(
            ReadmeInsightKind::OptionSet,
            "package option".to_string(),
            format!("detected optional or mutually exclusive package folder: {option}"),
            ReadmeInsightMeta {
                source_readme: "package layout",
                line_number: 0,
                evidence: option,
                confidence: BASIC_COPY_PROPOSAL_CONFIDENCE,
                rule_id: "layout.option-folder",
            },
        );
        insights.push(insight);
    }
}

/// Whether a lowercased readme rules out the adapter's loader layout: it says
/// so outright, or names an install without the loader and the loader nowhere
/// else. Beside another mention of the loader, "without `ModLoader`" names the
/// second of two methods the readme offers.
fn is_loader_ruled_out(lower: &str, adapter: GameAdapterId) -> bool
{
    if adapter.placement_veto_phrases().iter().any(|phrase| lower.contains(phrase))
    {
        return true;
    }
    let loader_free = adapter.loader_free_phrases();
    if !loader_free.iter().any(|phrase| lower.contains(phrase))
    {
        return false;
    }
    let mut rest = lower.to_string();
    for phrase in loader_free
    {
        rest = rest.replace(phrase, " ");
    }
    return !adapter.loader_readme_names().iter().any(|name| rest.contains(name));
}

/// A readme often lists the package's payloads as a table with a description
/// per file (`A.oiv => Full Mod`, `B.oiv => Only Sound Version`). Two described
/// files of the same kind in one folder, where the descriptions name a choice,
/// are alternatives the readme has already made explicit — surface that as an
/// option-set insight so the user picks one even though no folder rule sees it.
fn add_readme_choice_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    let mut rows: Vec<ReadmeChoiceRow> = Vec::new();
    for document in &report.readme_documents
    {
        for (index, raw) in document.text.lines().enumerate()
        {
            let Some(row) = parse_choice_row(raw) else {
                continue;
            };
            let Some(path) = match_entry_by_name(report, &row.name) else {
                continue;
            };
            rows.push(ReadmeChoiceRow {
                path,
                name: row.name,
                description: row.description,
                readme: document.path.clone(),
                line: index + 1,
                evidence: raw.trim().to_string(),
            });
        }
    }
    let mut groups: BTreeMap<(String, String), Vec<&ReadmeChoiceRow>> = BTreeMap::new();
    for row in &rows
    {
        let parent = row
            .path
            .rsplit_once('/')
            .map(|(parent, _)| parent)
            .unwrap_or("")
            .to_string();
        let extension = row
            .path
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase())
            .unwrap_or_default();
        groups.entry((parent, extension)).or_default().push(row);
    }
    for ((parent, extension), members) in groups
    {
        if members.len() < MATCH_MIN_MEMBERS || extension.is_empty()
        {
            continue;
        }
        let mentions_choice = members
            .iter()
            .any(|row| has_choice_marker_mention(&row.name, &row.description));
        if !mentions_choice
        {
            continue;
        }
        let listing: Vec<String> = members
            .iter()
            .map(|row| format!("`{}` ({})", row.name, row.description))
            .collect();
        let location = if parent.is_empty() {
            String::new()
        } else {
            format!(" under `{parent}`")
        };
        let detail = format!(
            "the readme describes {} alternatives{location}: {}; include only one",
            members.len(),
            listing.join(", ")
        );
        let first = members[0];
        let insight = readme_insight!(
            ReadmeInsightKind::OptionSet,
            "readme choice".to_string(),
            detail,
            ReadmeInsightMeta {
                source_readme: &first.readme,
                line_number: first.line,
                evidence: &first.evidence,
                confidence: BASIC_COPY_PROPOSAL_CONFIDENCE,
                rule_id: "readme.choice-table",
            },
        );
        insights.push(insight);
    }
}

struct ReadmeChoiceRow
{
    path: String,
    name: String,
    description: String,
    readme: String,
    line: usize,
    evidence: String,
}

struct ChoiceRowText
{
    name: String,
    description: String,
}

/// Parse a `name => description` (or `name -> description`) table row.
fn parse_choice_row(raw: &str) -> Option<ChoiceRowText>
{
    let line = raw.trim();
    if line.is_empty()
    {
        return None;
    }
    let (name, description) = line
        .split_once("=>")
        .or_else(|| line.split_once("->"))?;
    let name = name.trim();
    let description = description.trim();
    if name.is_empty() || description.is_empty()
    {
        return None;
    }
    return Some(ChoiceRowText {
        name: name.to_string(),
        description: description.to_string(),
    });
}

fn match_entry_by_name(report: &PackageReport, name: &str) -> Option<String>
{
    let name = name.to_ascii_lowercase();
    return report
        .entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .find(|path| {
            let file_name = path.rsplit('/').next().unwrap_or(path);
            file_name.eq_ignore_ascii_case(&name)
                || path.eq_ignore_ascii_case(&name)
        });
}

fn has_choice_marker_mention(name: &str, description: &str) -> bool
{
    let text = format!("{} {}", name, description).to_ascii_lowercase();
    return [
        "only",
        "full",
        "alternative",
        "choose",
        "version",
        "edition",
        "lite",
        "minimal",
        "standard",
        "replace",
        "add-on",
        "addon",
        "no meta",
    ]
    .iter()
    .any(|marker| text.contains(marker));
}

fn add_layout_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for layout in detected_layout_templates(report)
    {
        let insight = readme_insight!(
            ReadmeInsightKind::Layout,
            "layout template".to_string(),
            layout,
            ReadmeInsightMeta {
                source_readme: "package layout",
                line_number: 0,
                evidence: "",
                confidence: LANGUAGE_PACK_MAX_CONFIDENCE,
                rule_id: "layout.template",
            },
        );
        insights.push(insight);
    }
}

fn add_rule_pack_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    if !report.readme_instructions.is_empty()
    {
        let insight = readme_insight!(
            ReadmeInsightKind::Rule,
            "deterministic parser rules".to_string(),
            "used command verbs, fuzzy GTA SA targets, package contents, and confidence thresholds"
                .to_string(),
            ReadmeInsightMeta {
                source_readme: "parser rules",
                line_number: 0,
                evidence: "rules are local and human-editable in source/config-ready tables",
                confidence: STRONG_COPY_PROPOSAL_CONFIDENCE,
                rule_id: "rules.deterministic-readme-v1",
            },
        );
        insights.push(insight);
    }
}

fn add_dry_run_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for instruction in &report.readme_instructions
    {
        if !matches!(instruction.action, ReadmeAction::Copy)
        {
            continue;
        }
        let source = instruction.source.as_deref().unwrap_or("unknown source");
        let target = instruction.target.as_deref().unwrap_or("unknown target");
        let state = if instruction.confidence >= crate::settings::readme_auto_confidence() {
            "will auto-propose"
        } else if instruction.confidence >= crate::settings::readme_review_confidence() {
            "needs review before use"
        } else {
            "warning only"
        };
        let insight = readme_insight!(
            ReadmeInsightKind::DryRun,
            "install preview".to_string(),
            format!(
                "{state}: {source} -> {target}{}",
                crate::planning::readme_prose::review_reason_note(
                    &instruction.confidence_reasons,
                    if state == "will auto-propose"
                    {
                        crate::planning::readme_prose::ReviewNote::AutoProposed
                    }
                    else
                    {
                        crate::planning::readme_prose::ReviewNote::NeedsReview
                    },
                )
            ),
            ReadmeInsightMeta {
                source_readme: &instruction.source_readme,
                line_number: instruction.line_number,
                evidence: &instruction.text,
                confidence: instruction.confidence,
                rule_id: "dry-run.readme-copy",
            },
        );
        insights.push(insight);
    }
}

fn add_override_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    let needs_override = report.readme_instructions.iter().any(|instruction| {
        matches!(instruction.action, ReadmeAction::Copy)
            && (instruction.confidence < crate::settings::readme_auto_confidence()
                || instruction.source.is_none()
                || instruction.target.is_none())
    });
    if needs_override || !report.option_groups.is_empty()
    {
        let insight = readme_insight!(             ReadmeInsightKind::Override,             "saved override recommended".to_string(),             "user decisions for ambiguous sources, targets, or options should be saved in mod.json install roots/options"                 .to_string(),             ReadmeInsightMeta {                 source_readme: "parser policy",                 line_number: 0,                 evidence: "",                 confidence: SAVED_OVERRIDE_CONFIDENCE,                 rule_id: "override.user-decision",             },         );
        insights.push(insight);
    }
}
/// Matching heuristics shared by the analysis parts.
const MATCH_MIN_ITEMS: usize = 2;
const MATCH_MIN_FOLDERS: usize = 2;
const MATCH_CONFIDENCE_STEP: f32 = 0.01;
const MATCH_LAST_WORDS: usize = 2;

fn add_language_insights(report: &PackageReport, insights: &mut Vec<ReadmeInsight>)
{
    for document in &report.readme_documents
    {
        let normalized = normalize_readme_line(&document.text);
        for (language, confidence) in detected_language_packs(&normalized)
        {
            let insight = readme_insight!(
                ReadmeInsightKind::Language,
                format!("{language} keyword pack"),
                format!(
                    "detected {language} install keywords; deterministic multilingual rules were applied"
                ),
                ReadmeInsightMeta {
                    source_readme: &document.path,
                    line_number: 0,
                    evidence: "",
                    confidence,
                    rule_id: &format!("language.{language}"),
                },
            );
            insights.push(insight);
        }
    }
}

struct ReadmeInsightText
{
    title: String,
    detail: String,
}

struct ReadmeInsightMeta<'a>
{
    source_readme: &'a str,
    line_number: usize,
    evidence: &'a str,
    confidence: f32,
    rule_id: &'a str,
}

fn detected_language_packs(text: &str) -> Vec<(&'static str, f32)>
{
    let packs = [
        (
            "spanish",
            [
                "copiar",
                "copia",
                "carpeta del juego",
                "directorio del juego",
                "instalar",
            ],
        ),
        (
            "portuguese",
            [
                "copie",
                "copiar",
                "pasta do jogo",
                "diretorio do jogo",
                "instalar",
            ],
        ),
        (
            "polish",
            [
                "skopiuj",
                "folderu gry",
                "katalogu gry",
                "instalacja",
                "wymaga",
            ],
        ),
        (
            "russian-translit",
            [
                "skopiruyte",
                "papku s igroy",
                "papka igry",
                "ustanovka",
                "trebuetsya",
            ],
        ),
    ];
    return packs
        .iter()
        .filter_map(|(language, words)| {
            let hits = words.iter().filter(|word| text.contains(**word)).count();
            if hits >= LANGUAGE_PACK_MIN_HITS
            {
                Some((
                    *language,
                    (LANGUAGE_PACK_BASE_CONFIDENCE + (hits as f32 * LANGUAGE_PACK_HIT_CONFIDENCE))
                        .min(LANGUAGE_PACK_MAX_CONFIDENCE),
                ))
            }
            else
            {
                None
            }
        })
        .collect();
}
fn build_readme_insight(
    kind: ReadmeInsightKind,
    text: ReadmeInsightText,
    meta: ReadmeInsightMeta<'_>,
) -> ReadmeInsight
{
    return ReadmeInsight {
        kind,
        title: text.title,
        detail: text.detail,
        source_readme: meta.source_readme.to_string(),
        line_number: meta.line_number,
        evidence: meta.evidence.to_string(),
        confidence: meta.confidence,
        rule_id: meta.rule_id.to_string(),
    };
}

fn detected_layout_templates(report: &PackageReport) -> Vec<String>
{
    let mut layouts = Vec::new();
    let has = |component| report.component_paths.contains(&component);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if has(Component::ModLoaderContent)
        && (has(Component::Data)
            || has(Component::Models)
            || has(Component::Text)
            || has(Component::Anim)
            || has(Component::Audio))
    {
        layouts.push(
            "modloader mirror: package has game-folder structure suitable for modloader"
                .to_string(),
        );
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if has(Component::Cleo) || has(Component::CleoText) || has(Component::CleoPlugin)
    {
        layouts.push("CLEO package: .cs/.cs4/.cs3 → CLEO/, .cleo plugins → CLEO/cleo_plugins/, .fxt → CLEO/cleo_text/".to_string());
    }
    if has(Component::Asi)
    {
        layouts.push("ASI root package: .asi/.dll/.ini payload likely belongs in the game root or ASI-supported modloader folder".to_string());
    }
    if has(Component::ImgReplacement)
    {
        layouts.push("gta3.img payload: loose .dff/.txd/.col files should be isolated under modloader/<mod>/gta3.img".to_string());
    }
    if has(Component::Text)
    {
        layouts
            .push("language/text package: .gxt or text assets map to the text folder".to_string());
    }
    if report.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        path.contains("/data/")
            || path.contains("/models/")
            || path.contains("/text/")
            || path.contains("/anim/")
            || path.contains("/audio/")
    })
    {
        layouts.push("root mirror: archive contains direct game-folder names".to_string());
    }
    // std.stream layout requirements ModLoader enforces by folder name.
    if report
        .entries
        .iter()
        .any(|entry| is_streaming_nodes(&normalize_path(&entry.path)))
    {
        layouts.push("streaming nodes: nodesN.dat load only inside an *.img folder — place under modloader/<mod>/gta3.img/".to_string());
    }
    if report.entries.iter().any(|entry| {
        let lower = normalize_path(&entry.path).to_ascii_lowercase();
        lower
            .split('/')
            .any(|seg| seg == "player.img" || seg == "player_img")
    })
    {
        layouts.push("clothing: new clothes must sit in a folder named player.img — modloader/<mod>/player.img/".to_string());
    }
    layouts.sort();
    layouts.dedup();
    return layouts;
}

/// A `nodes<N>.dat` path-streaming file (nodes0.dat … nodes63.dat), which
/// ModLoader's std.stream only loads from inside an `*.img` folder.
fn is_streaming_nodes(path: &str) -> bool
{
    let name = file_name(&path.to_ascii_lowercase()).to_string();
    let Some(stem) = name.strip_suffix(".dat") else {
        return false;
    };
    let Some(digits) = stem.strip_prefix("nodes") else {
        return false;
    };
    return !digits.is_empty() && digits.chars().all(|character| character.is_ascii_digit());
}

struct ReadmeLineContext
{
    line_number: usize,
    original: String,
    normalized: String,
    paragraph: String,
    paragraph_original: String,
    section: Option<String>,
    /// The next non-empty line when this one trails off with a connector
    /// ("copy the folder to", "go to :"), so a path on the following line
    /// still completes the instruction.
    continuation: Option<String>,
    /// The game-relative folder a step header above navigated to ("Navigate to
    /// \common\data"), so a following line that says only "into the folder"
    /// still has a destination.
    step_folder: Option<String>,
    /// The game-relative archive a step header above opened ("Open
    /// resident.rpf located in \pc\audio\Sfx"), so a following "drag & drop …
    /// into the archive" line has a destination.
    step_archive: Option<String>,
}

struct ConfidenceScore
{
    value: f32,
    reasons: Vec<String>,
}

struct ReadmeInstructionContext<'a>
{
    document: &'a ReadmeDocument,
    line_number: usize,
    text: &'a str,
    normalized_text: &'a str,
}

struct ReadmeInstructionDraft
{
    action: ReadmeAction,
    source: Option<String>,
    target: Option<String>,
    confidence: ConfidenceScore,
}

struct CopyInstructionScoreInput<'a>
{
    source: &'a Option<String>,
    target: &'a Option<String>,
    line: &'a str,
    install_verb: bool,
    install_section: bool,
}

fn readme_line_contexts(text: &str) -> Vec<ReadmeLineContext>
{
    let mut section = None;
    let mut step_folder = None;
    let mut step_archive = None;
    let mut contexts = Vec::new();
    let lines = text.lines().collect::<Vec<_>>();
    for (idx, line) in lines.iter().enumerate()
    {
        let trimmed = line.trim();
        if trimmed.is_empty()
        {
            continue;
        }
        let normalized = normalize_readme_line(trimmed);
        if is_readme_section_heading(&normalized)
        {
            section = Some(normalized.clone());
            continue;
        }
        if let Some(archive) = opened_archive_destination(trimmed)
        {
            step_archive = Some(archive);
            step_folder = None;
        }
        else if let Some(folder) = navigated_folder_destination(trimmed)
        {
            step_folder = Some(folder);
            step_archive = None;
        }
        contexts.push(ReadmeLineContext {
            line_number: idx + 1,
            original: trimmed.to_string(),
            normalized,
            paragraph: readme_paragraph_context(&lines, idx),
            paragraph_original: readme_paragraph_context_original(&lines, idx),
            section: section.clone(),
            continuation: readme_line_continuation(&lines, idx),
            step_folder: step_folder.clone(),
            step_archive: step_archive.clone(),
        });
    }
    return contexts;
}

fn readme_paragraph_context(lines: &[&str], index: usize) -> String
{
    let mut start = index;
    while start > 0 && has_readme_line_paragraph_text(lines[start - 1])
    {
        start -= 1;
    }
    let mut end = index;
    while end + 1 < lines.len() && has_readme_line_paragraph_text(lines[end + 1])
    {
        end += 1;
    }
    return lines[start..=end]
        .iter()
        .map(|line| normalize_readme_line(line.trim()))
        .filter(|line| !line.is_empty() && !is_readme_section_heading(line))
        .collect::<Vec<_>>()
        .join(" ");
}

/// The paragraph as the author wrote it (case and punctuation preserved), for
/// evidence that will be shown back to the user.
fn readme_paragraph_context_original(lines: &[&str], index: usize) -> String
{
    let mut start = index;
    while start > 0 && has_readme_line_paragraph_text(lines[start - 1])
    {
        start -= 1;
    }
    let mut end = index;
    while end + 1 < lines.len() && has_readme_line_paragraph_text(lines[end + 1])
    {
        end += 1;
    }
    return lines[start..=end]
        .iter()
        .map(|line| line.trim())
        .filter(|line| {
            !line.is_empty() && !is_readme_section_heading(&normalize_readme_line(line))
        })
        .collect::<Vec<_>>()
        .join("\n");
}

/// The next non-empty line when this line ends in a connector, so a readme that
/// wraps a path onto the following line ("copy the miura folder to" /
/// "x:\Grand Theft Auto V\update\x64\dlcpacks") still yields one instruction.
/// An unfinished sentence wrapped just before its destination ("Copy the files
/// from the data folder" / "to your modloader folder.") continues the same
/// way; a finished one followed by "To uninstall, …" does not.
fn readme_line_continuation(lines: &[&str], index: usize) -> Option<String>
{
    let original = lines.get(index)?.trim();
    let current = normalize_readme_line(original);
    let connector = current.ends_with(" to")
        || current.ends_with(" into")
        || current.ends_with(" in")
        || current.ends_with(" at")
        || current.ends_with(':');
    let unfinished = !original.ends_with(['.', '!', '?', ';', ')']);
    for line in lines.iter().skip(index + 1)
    {
        let trimmed = line.trim();
        if trimmed.is_empty()
        {
            continue;
        }
        let normalized = normalize_readme_line(trimmed);
        if is_readme_section_heading(&normalized)
        {
            return None;
        }
        let leads_with_destination = normalized
            .split_whitespace()
            .next()
            .is_some_and(|word| DESTINATION_MARKERS.contains(&word));
        let wrapped_destination = unfinished && leads_with_destination;
        // A bare download link on the next line belongs to this instruction
        // ("FIRST, use this mod and install it." / "https://…").
        let download_link = crate::planning::readme_prose::is_download_link_line(trimmed);
        let continues_instruction = connector || wrapped_destination || download_link;
        if continues_instruction
        {
            return Some(trimmed.to_string());
        }
        return None;
    }
    return None;
}

/// "Put bmyst.dff and bmyst.txd in gta3.img" names two package files, but a
/// step whose target the list reader cannot place falls back to one
/// instruction for its first file, and the plan narrowed the install to that
/// file: the model went in without its texture. Every other file the line
/// names gets the same placement.
fn with_other_named_files(
    instruction: ReadmeInstruction,
    context: &ReadmeLineContext,
    entries: &[PackageEntry],
) -> Vec<ReadmeInstruction>
{
    let source = instruction.source.clone().unwrap_or_default();
    let is_file_copy = matches!(instruction.action, ReadmeAction::Copy)
        && instruction.target.is_some()
        && entries
            .iter()
            .any(|entry| !entry.is_dir && normalize_path(&entry.path).eq_ignore_ascii_case(&source));
    if !is_file_copy
    {
        return vec![instruction];
    }
    let others: Vec<String> = package_sources_named_in_line(entries, &context.normalized)
        .into_iter()
        .filter_map(|named| match named
        {
            MultiSource::File(path) => Some(path),
            MultiSource::Folder(_) => None,
        })
        .filter(|path| !path.eq_ignore_ascii_case(&source))
        .collect();
    let mut instructions = Vec::with_capacity(others.len().saturating_add(1));
    for path in others
    {
        instructions.push(ReadmeInstruction {
            source_readme: instruction.source_readme.clone(),
            line_number: instruction.line_number,
            action: instruction.action,
            source: Some(path),
            target: instruction.target.clone(),
            confidence: instruction.confidence,
            text: instruction.text.clone(),
            normalized_text: instruction.normalized_text.clone(),
            confidence_reasons: instruction.confidence_reasons.clone(),
        });
    }
    instructions.insert(0, instruction);
    return instructions;
}

fn has_readme_line_paragraph_text(line: &str) -> bool
{
    return !line.trim().is_empty();
}

struct ReadmeLineInputs<'a>
{
    source_candidates: &'a [String],
    adapter: Option<GameAdapterId>,
    /// Readme-usable names for the game's install folder ("gta san andreas").
    game_root_aliases: &'a [String],
}

enum MultiFolderTarget
{
    /// The sentence names one destination for every folder (`modloader`).
    Named(String),
    /// The sentence says the game folder: each source keeps its own name.
    KeepFolderName,
    /// No destination could be read from the sentence.
    Unknown,
}

/// Expand a sentence that names several asset folders ("Drag and drop
/// models,anim,data folders into your GTA SA directory") into one copy
/// instruction per folder. All named folders must resolve to package sources;
/// otherwise the caller keeps a single review-only instruction rather than
/// applying a partial plan.
/// One item a multi-source sentence names. Asset/loader folders keep the name
/// the author gave them; a named file goes to the destination root itself.
enum MultiSource
{
    Folder(String),
    File(String),
}

fn readme_multi_folder_instructions(
    document: &ReadmeDocument,
    context: &ReadmeLineContext,
    inputs: &ReadmeLineInputs<'_>,
    entries: &[PackageEntry],
) -> Vec<ReadmeInstruction>
{
    let lower = context.normalized.as_str();
    if !has_install_verb(lower) || has_alternative_list_instruction(context.original.trim())
    {
        return Vec::new();
    }
    let document_folder = readme_folder(&document.path);
    // A named source resolves against the package tree, not only against the
    // detector's candidates: a folder the detector leaves alone (a menu's data
    // folder) is still a real source the sentence can place.
    let mut candidates = inputs.source_candidates.to_vec();
    push_package_folders(&mut candidates, entries);
    let mut items: Vec<MultiSource> = Vec::new();
    for folder in asset_folders_named_in_line(lower)
    {
        push_named_folder(&mut items, folder.to_string());
    }
    // A cumulative "and" list can also name arbitrary paths: "Place Menyoo.asi
    // and menyooStuff (and any other important-looking files) in the GTA V
    // directory." A quoted name is a file when the package stores that path,
    // otherwise a folder when the package has one with that name.
    for quoted in quoted_source_names_in_text(context.original.trim())
    {
        if let Some(file) = package_file_for_name(entries, &quoted)
        {
            push_named_file(&mut items, file);
            continue;
        }
        let words = name_words(&quoted.to_ascii_lowercase());
        if words == "cleo" || words == "modloader"
        {
            push_named_folder(&mut items, words);
            continue;
        }
        if listed_folder_source(&words, &candidates, &document_folder).is_some()
        {
            push_named_folder(&mut items, quoted);
        }
    }
    for source in package_sources_named_in_line(entries, lower)
    {
        match source
        {
            MultiSource::Folder(name) => push_named_folder(&mut items, name),
            MultiSource::File(path) => push_named_file(&mut items, path),
        }
    }
    // "Copy the models folder from Main": the folder another named one comes
    // from is where that source is, not a second source.
    let origins: Vec<String> = items
        .iter()
        .filter_map(|item| match item
        {
            MultiSource::Folder(name) if is_origin_of_named_folder(lower, name, &items, entries) => Some(name.clone()),
            _ => None,
        })
        .collect();
    items.retain(|item| !matches!(item, MultiSource::Folder(name) if origins.contains(name)));
    if items.len() < MATCH_MIN_ITEMS
    {
        return Vec::new();
    }
    let local_context = readme_local_context(context, lower);
    let inherited = multi_folder_target(&local_context, inputs.game_root_aliases, inputs.adapter);
    if matches!(inherited, MultiFolderTarget::Unknown)
    {
        return Vec::new();
    }
    if let MultiFolderTarget::Named(destination) = &inherited
    {
        // The destination word is not content ("...to your modloader folder").
        let destination = name_words(&destination.to_ascii_lowercase());
        items.retain(|item| match item
        {
            MultiSource::Folder(name) =>
                name_words(&name.to_ascii_lowercase()) != destination,
            MultiSource::File(_) => true,
        });
    }
    let instruction_context = ReadmeInstructionContext {
        document,
        line_number: context.line_number,
        text: context.original.trim(),
        normalized_text: &local_context,
    };
    let mut instructions = Vec::new();
    for item in &items
    {
        let Some((source, target)) =
            multi_source_placement(item, &inherited, &candidates, &document_folder)
        else
        {
            return Vec::new();
        };
        let source_option = Some(source.clone());
        let confidence = copy_instruction_score(CopyInstructionScoreInput {
            source: &source_option,
            target: &Some(target.clone()),
            line: &local_context,
            install_verb: true,
            install_section: false,
        });
        let readme_instruction_value = readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Copy,
                source: Some(source),
                target: Some(target),
                confidence,
            },
        );
        instructions.push(readme_instruction_value);
    }
    return instructions;
}

/// Add every folder path the package stores to the source candidates. A named
/// folder can be a real source even when the detector makes no candidate for it
/// (a menu's data folder is not installable content by itself).
fn push_package_folders(candidates: &mut Vec<String>, entries: &[PackageEntry])
{
    for entry in entries
    {
        let path = normalize_path(&entry.path);
        let Some((parent, _name)) = path.rsplit_once('/') else
        {
            continue;
        };
        if candidates
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(parent))
        {
            continue;
        }
        candidates.push(parent.to_string());
    }
}

/// The package file a quoted name refers to: the full path or its file name
/// matches, case-insensitively.
fn package_file_for_name(entries: &[PackageEntry], name: &str) -> Option<String>
{
    let wanted = name_words(&name.to_ascii_lowercase());
    let mut matches = entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .filter(|path| {
            let full = name_words(&path.to_ascii_lowercase());
            let file = name_words(file_name(&path.to_ascii_lowercase()));
            return full == wanted || file == wanted;
        })
        .collect::<Vec<_>>();
    matches.sort();
    return matches.into_iter().next();
}

/// Package sources a cumulative install sentence names without quotes: a
/// root-level file, or the folder an entry lives in. Documentation is never an
/// install source. A folder named only as the prefix of a mentioned file
/// ("skygfx.asi" mentions the SkyGfx folder's words) was not named separately.
fn package_sources_named_in_line(entries: &[PackageEntry], line: &str) -> Vec<MultiSource>
{
    let files = package_files_named_in_line(entries, line);
    let mut named: Vec<MultiSource> = Vec::new();
    for entry in entries
    {
        let path = normalize_path(&entry.path);
        if is_documentation_path(&path)
        {
            continue;
        }
        match path.split_once('/')
        {
            Some((folder, _rest)) =>
            {
                if !has_name_mention(line, folder) || has_named_file_in_folder(folder, &files)
                {
                    continue;
                }
                push_named_folder(&mut named, folder.to_string());
            }
            None =>
            {
                if !entry.is_dir && has_name_mention(line, &path)
                {
                    push_named_file(&mut named, path);
                }
            }
        }
    }
    // Files the line lists inside a folder ("copy X.asi and X.ini" in a `X/`
    // folder) only kept the folder from being named; the files themselves
    // were left out, so the sentence fell back to its first file and the
    // plugin's .ini was never installed. A list names two or more, each by a
    // name unique in the package; one file mentioned in passing ("drop the
    // dlc.rpf into the folder") stays part of the sentence it is in.
    let listed: Vec<&String> = files
        .iter()
        .filter(|path| path.contains('/'))
        .filter(|path| {
            let name = file_name(path);
            return files.iter().filter(|other| file_name(other).eq_ignore_ascii_case(name)).count() == 1;
        })
        .collect();
    if listed.len() >= MATCH_MIN_ITEMS
    {
        for path in listed
        {
            push_named_file(&mut named, path.clone());
        }
    }
    return named;
}

/// Whether a line names `folder` only as where another named folder comes
/// from ("copy the models folder from Main"): the package keeps that other
/// folder inside it, so it is the container of a source, not one itself.
fn is_origin_of_named_folder(line: &str, folder: &str, items: &[MultiSource], entries: &[PackageEntry]) -> bool
{
    let words = name_words(&folder.to_ascii_lowercase());
    let names_origin = ORIGIN_LEADS.iter().any(|lead| {
        let phrase = format!("{lead}{words}");
        return line.match_indices(&phrase).any(|(start, _)| {
            let after = line.get(start.saturating_add(phrase.len())..).and_then(|rest| rest.chars().next());
            return after.is_none_or(|character| character == ' ');
        });
    });
    if !names_origin
    {
        return false;
    }
    let container = format!("{}/", folder.to_ascii_lowercase());
    return items.iter().any(|item| {
        let MultiSource::Folder(other) = item else {
            return false;
        };
        let inner = format!("/{}/", other.to_ascii_lowercase());
        return other != folder
            && entries.iter().any(|entry| {
                let path = normalize_path(&entry.path).to_ascii_lowercase();
                return path.starts_with(&container) && path.contains(&inner);
            });
    });
}

/// The words a line uses to say where named content comes from.
const ORIGIN_LEADS: [&str; 4] = ["from ", "from the ", "out of ", "out of the "];

/// Package files the line names by file name, at any depth.
fn multi_folder_target(line: &str, aliases: &[String], adapter: Option<GameAdapterId>) -> MultiFolderTarget
{
    // "Extract the CLEO and modloader folders to your GTA SA folder": both
    // loader words are sources, and the sentence states the game folder. The
    // explicit destination wins over a loader word that merely names a source.
    if has_install_folder_name(line, aliases)
    {
        return MultiFolderTarget::KeepFolderName;
    }
    if has_sa_modloader_name(line, adapter)
    {
        return MultiFolderTarget::Named("modloader".to_string());
    }
    if has_cleo_mention(line)
    {
        return MultiFolderTarget::Named("CLEO".to_string());
    }
    if has_scripts_folder_mention(line)
    {
        return MultiFolderTarget::Named("scripts".to_string());
    }
    return MultiFolderTarget::Unknown;
}

/// Where one named source goes: a folder keeps its authored name under the
/// destination root, a file goes to the destination root itself. A source that
/// does not resolve aborts the whole sentence rather than applying a partial
/// plan.
fn multi_source_placement(
    item: &MultiSource,
    inherited: &MultiFolderTarget,
    candidates: &[String],
    document_folder: &str,
) -> Option<(String, String)>
{
    return match item
    {
        MultiSource::Folder(name) =>
        {
            multi_folder_placement(name, inherited, candidates, document_folder)
        }
        MultiSource::File(path) => multi_file_placement(path, inherited),
    };
}

fn multi_folder_placement(
    name: &str,
    inherited: &MultiFolderTarget,
    candidates: &[String],
    document_folder: &str,
) -> Option<(String, String)>
{
    let words = name_words(&name.to_ascii_lowercase());
    let source = listed_folder_source(&words, candidates, document_folder)?;
    let target = multi_placement_target(inherited, name)?;
    return Some((source, target));
}

fn multi_file_placement(path: &str, inherited: &MultiFolderTarget) -> Option<(String, String)>
{
    let target = multi_placement_target(inherited, ".")?;
    return Some((path.to_string(), target));
}

/// An instruction kept for human review: it names something the parser cannot
/// place safely, so no source or destination is claimed.
fn review_only_instruction(
    context: &ReadmeInstructionContext<'_>,
    reason: String,
) -> ReadmeInstruction
{
    return readme_instruction(
        context,
        ReadmeInstructionDraft {
            action: ReadmeAction::Copy,
            source: None,
            target: None,
            confidence: ConfidenceScore {
                value: crate::settings::readme_review_confidence(),
                reasons: vec![reason],
            },
        },
    );
}

/// The folder inside `source` that mirrors `target`, when the line names a
/// package file there: a wrapper whose `common/data/handling.dat` the line
/// sends to `common/data` is copied from its own `common/data`.
fn mirrored_destination_source(
    entries: &[PackageEntry],
    line: &str,
    source: Option<&str>,
    target: Option<&str>,
) -> Option<String>
{
    let (source, target) = (source?, target?);
    let prefix = format!("{}/", normalize_path(source).to_ascii_lowercase());
    let target = normalize_path(target).to_ascii_lowercase();
    return package_files_named_in_line(entries, line).iter().find_map(|file| {
        let lower = file.to_ascii_lowercase();
        let relative = lower.strip_prefix(&prefix)?;
        let (folder, _) = relative.rsplit_once('/')?;
        let mirrors = target == folder || target.ends_with(&format!("/{folder}"));
        return mirrors.then(|| file[..prefix.len() + folder.len()].to_string());
    });
}

fn package_files_named_in_line(entries: &[PackageEntry], line: &str) -> Vec<String>
{
    return entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .filter(|path| !is_documentation_path(path))
        .filter(|path| has_name_mention(line, file_name(path)))
        .collect();
}

fn multi_placement_target(inherited: &MultiFolderTarget, keep_name: &str) -> Option<String>
{
    return match inherited
    {
        MultiFolderTarget::Named(target) => Some(target.clone()),
        MultiFolderTarget::KeepFolderName => Some(keep_name.to_string()),
        MultiFolderTarget::Unknown => None,
    };
}

fn push_named_folder(items: &mut Vec<MultiSource>, name: String)
{
    let duplicate = items.iter().any(|item| match item
    {
        MultiSource::Folder(existing) => existing.eq_ignore_ascii_case(&name),
        MultiSource::File(_) => false,
    });
    if !duplicate
    {
        items.push(MultiSource::Folder(name));
    }
}

fn push_named_file(items: &mut Vec<MultiSource>, path: String)
{
    let duplicate = items.iter().any(|item| match item
    {
        MultiSource::File(existing) => existing.eq_ignore_ascii_case(&path),
        MultiSource::Folder(_) => false,
    });
    if !duplicate
    {
        items.push(MultiSource::File(path));
    }
}

/// The package folder a listed asset name refers to, preferring the folder
/// beside the readme and then the shallowest match.
fn listed_folder_source(
    folder: &str,
    candidates: &[String],
    document_folder: &str,
) -> Option<String>
{
    let mut matches = candidates
        .iter()
        .filter(|candidate| {
            let lower = candidate.to_ascii_lowercase().replace('\\', "/");
            return name_words(file_name(&lower)) == folder;
        })
        .map(|candidate| {
            return (
                source_parent(candidate) != document_folder,
                candidate.len(),
                candidate.clone(),
            );
        })
        .collect::<Vec<_>>();
    matches.sort_by(|(left_group, left_len, left_path), (right_group, right_len, right_path)| {
        left_group
            .cmp(right_group)
            .then_with(|| left_len.cmp(right_len))
            .then_with(|| left_path.cmp(right_path))
    });
    return matches.into_iter().next().map(|(_, _, candidate)| candidate);
}

fn readme_instruction_from_line(
    document: &ReadmeDocument,
    context: &ReadmeLineContext,
    inputs: &ReadmeLineInputs<'_>,
    report: &PackageReport,
) -> Option<ReadmeInstruction>
{
    let trimmed = context.original.trim();
    if trimmed.is_empty()
    {
        return None;
    }
    let lower = context.normalized.as_str();
    // A short block is one installation thought ("Copy the files." /
    // "Destination: CLEO folder."). A long unbroken block is a notes
    // document: a path from thirty lines away is not this sentence's
    // destination, so only the line and a wrapped continuation are read.
    let evidence_context = if context.paragraph.len() <= MAX_INSTRUCTION_PARAGRAPH_CHARS
    {
        combined_readme_context(ReadmeContextParts {
            line: lower,
            paragraph: &context.paragraph,
            section: &context.section,
        })
    }
    else
    {
        let local_context = readme_local_context(context, lower);
        local_context.clone()
    };
    // Absolute-path targets come from the instruction line itself plus a
    // wrapped following line, never the whole paragraph: a path mention in
    // nearby prose is not this instruction's destination. The text is the
    // author's, not the normalized prose, so a file extension survives; links
    // are still stripped so a URL never becomes a target.
    let mut target_context = strip_url_words(trimmed);
    if let Some(continuation) = &context.continuation
    {
        target_context.push(' ');
        target_context.push_str(&strip_url_words(continuation));
    }
    let instruction_context = ReadmeInstructionContext {
        document,
        line_number: context.line_number,
        text: trimmed,
        normalized_text: &evidence_context,
    };
    let document_folder = readme_folder(&document.path);
    if has_generic_install_guidance(lower) || has_runnable_installer_name(trimmed, lower)
    {
        return None;
    }
    // A readme that names an installer package (`Tunnel Light Fix.oiv`) is
    // giving an OpenIV step. Copying the folder that holds the package would
    // install nothing the game reads and pollute the target.
    let adapter = inputs.adapter.unwrap_or(GameAdapterId::GtaSa);
    if let Some(package) = installer_package_named_in_text(trimmed, adapter)
    {
        return Some(review_only_instruction(
            &instruction_context,
            format!(
                "the readme names the installer package `{package}`; apply it with its tool, not as loose files"
            ),
        ));
    }
    if has_skip_install_marker(lower)
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::DoNotInstall,
                source: None,
                target: None,
                confidence: ConfidenceScore {
                    value: EXPLICIT_CLEO_CONFIDENCE,
                    reasons: vec!["explicit do-not-install wording".to_string()],
                },
            },
        ));
    }
    let list_item = trimmed.starts_with(['-', '*', '•', '–', '—']);
    let inherited_incompatibility =
        list_item && has_incompatibility_declaration(&context.paragraph);
    if has_conflict_marker(lower)
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Conflict,
                source: None,
                target: None,
                confidence: ConfidenceScore {
                    value: CLEO_TEXT_CONFIDENCE,
                    reasons: vec!["compatibility/conflict wording".to_string()],
                },
            },
        ));
    }
    if inherited_incompatibility
    {
        let clause = paragraph_incompatibility_clause(&context.paragraph_original);
        return Some(inherited_conflict_instruction(&instruction_context, clause.as_deref()));
    }
    if has_load_after_marker(lower)
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::LoadAfter,
                source: None,
                target: load_after_target_from_contexts(lower, &evidence_context),
                confidence: ConfidenceScore {
                    value: ROOT_HINT_CONFIDENCE,
                    reasons: vec!["load-order wording".to_string()],
                },
            },
        ));
    }
    if has_load_before_marker(lower)
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::LoadBefore,
                source: None,
                target: load_before_target_from_contexts(lower, &evidence_context),
                confidence: ConfidenceScore {
                    value: ROOT_HINT_CONFIDENCE,
                    reasons: vec!["load-order wording".to_string()],
                },
            },
        ));
    }
    // "if you need a trainer then copy NativeTrainer.asi as well" offers
    // optional content; "if you need help" is prose. A conditional copy keeps
    // its destination but is never installed unless explicitly included.
    let phrases = ["if you need ", "if you want ", "if you'd like", "if needed",
        "if you are having this problem", "if you have this problem", "if you are experiencing"];
    let conditional = has_install_verb(lower)
        && (phrases.iter().any(|phrase| lower.contains(phrase)) || has_localized_conditional_offer(lower));
    // "Optionally, copy the Night folder" and "(Optional) Copy the Night
    // folder" offer what follows the word; "copy the Main folder; optionally
    // edit the ini" still installs the Main folder.
    let optional_clause = ["optionally ", "optional "]
        .iter()
        .filter_map(|word| lower.find(word))
        .chain(localized_optional_start(lower))
        .min()
        .filter(|_| has_install_verb(lower))
        .map(|start| &lower[start..]);
    let conditional_source = conditional
        .then(|| infer_source_from_line(lower, inputs.source_candidates, &document_folder))
        .flatten()
        .or_else(|| optional_clause.and_then(|clause| line_named_source(clause, inputs.source_candidates, &document_folder)));
    // A choice the line offers is a conditional copy, not a note about
    // optional content: noted, it was neither installed nor offered.
    if has_optional_marker(lower) && conditional_source.is_none()
    {
        let optional_source = infer_source_from_line(&evidence_context, inputs.source_candidates, &document_folder);
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Optional,
                source: optional_source,
                target: None,
                confidence: ConfidenceScore {
                    value: WRAP_HINT_CONFIDENCE,
                    reasons: vec!["optional/bonus wording".to_string()],
                },
            },
        ));
    }
    let requirement = has_requirement(lower) && !has_negated_requirement(lower) && conditional_source.is_none() && !crate::planning::readme_prose::is_requirement_advice(lower) && !crate::planning::readme_prose::is_provenance_credit_line(lower);
    if requirement
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Requires,
                source: None,
                target: requirement_target_from_line(&evidence_context, trimmed),
                confidence: ConfidenceScore {
                    value: GTA3_IMG_CONFIDENCE,
                    reasons: vec!["requirement wording".to_string()],
                },
            },
        ));
    }
    let install_verb = has_install_verb(lower);
    let install_section = context
        .section
        .as_deref()
        .map(is_install_section_heading)
        .unwrap_or(false);
    if !install_verb || crate::planning::readme_prose::is_requirement_advice(lower)
    {
        return None;
    }
    // A sentence naming several asset folders ("models,anim,data folders") is
    // expanded by `readme_multi_folder_instructions` before this function is
    // called. If that expansion could not resolve every named folder, keep the
    // line for review with no source or target rather than guessing one.
    let listed_folders = asset_folders_named_in_line(lower);
    if listed_folders.len() >= MATCH_MIN_FOLDERS
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Copy,
                source: None,
                target: None,
                confidence: ConfidenceScore {
                    value: crate::settings::readme_review_confidence(),
                    reasons: vec![format!(
                        "the sentence names {} asset folders; map each folder explicitly",
                        listed_folders.len()
                    )],
                },
            },
        ));
    }
    // A readme that names a quoted folder ("the 'GTA San Andreas' folder")
    // describes a layout this package must contain. A superseded readme can
    // name a folder from an older version; borrowing an unrelated folder for
    // it would install the wrong tree, so such a sentence stays for review.
    let quoted_sources = quoted_folder_names_in_text(trimmed);
    let mut resolved_quotes = Vec::new();
    for name in &quoted_sources
    {
        let Some(source) = quoted_folder_source(name, inputs.source_candidates, &document_folder)
        else
        {
            return Some(review_only_instruction(
                &instruction_context,
                format!("the readme names the folder `{name}`, which this package does not contain"),
            ));
        };
        resolved_quotes.push(source);
    }
    if resolved_quotes.len() > 1
    {
        return Some(review_only_instruction(
            &instruction_context,
            "the sentence quotes several folders; map each explicitly".to_string(),
        ));
    }
    let quoted_source = resolved_quotes.into_iter().next();
    // What the instruction's own line names outranks what another step of
    // the paragraph names: "2. Copy the modloader folder to your GTA SA
    // directory." copies the modloader folder, though "1. Copy the CLEO
    // folder …" names a folder earlier in the paragraph.
    let line_context = readme_local_context(context, lower);
    let candidates = inputs.source_candidates;
    let named_source = quoted_source.or_else(|| line_named_source(&line_context, candidates, &document_folder));
    // A source read from the rest of the paragraph is another step's object,
    // not this line's.
    let names_own_source = named_source.is_some();
    let mut source = named_source.or_else(|| infer_source_from_line(&evidence_context, candidates, &document_folder));
    let absolute_target = inputs.adapter
        .and_then(|adapter| adapter.readme_path_target(&report.game_root, &target_context))
        .and_then(|path| relative_game_target(&report.game_root, &path));
    // A quoted file name is the source of the copy when the folder the parser
    // matched is really a destination segment: "Drag and drop \"handling.dat\"
    // to GTA IV \ TBoGT \ common \ data" must copy the file, not the TBoGT
    // folder into its own subtree.
    if let Some(file) = quoted_file_source(report, trimmed, absolute_target.as_deref())
    {
        let folder_is_destination = source.as_deref().is_some_and(|folder| {
            absolute_target
                .as_deref()
                .is_some_and(|target| is_target_naming_folder(target, folder))
        });
        if folder_is_destination
        {
            source = Some(file);
        }
    }
    source = conditional_source.clone().or(source);
    let source_named_on_line = source.is_some();
    if !source_named_on_line
        && let Some(url) = crate::planning::readme_prose::external_download_url(
            trimmed,
            context.continuation.as_deref(),
        )
    {
        // The line says to install something the package does not ship and
        // points at a download: a requirement, not a copy of package content.
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Requires,
                source: None,
                target: Some(url),
                confidence: ConfidenceScore {
                    value: GTA3_IMG_CONFIDENCE,
                    reasons: vec!["external download link".to_string()],
                },
            },
        ));
    }
    if let Some(archive) = absolute_target.as_deref().and_then(archive_target_path)
    {
        // A destination inside a container archive (`pc/anim/anim.img`) is an
        // archive insertion, not a folder to copy loose files into. The files
        // become OpenIV manual payloads with this line as their evidence.
        return Some(review_only_instruction(
            &instruction_context,
            format!(
                "the readme places this content inside the archive `{archive}`; apply it with the game's archive tool, not as loose files"
            ),
        ));
    }
    if let Some(archive) = &context.step_archive
        && lower.contains("archive")
    {
        return Some(review_only_instruction(&instruction_context, format!("the readme places this content inside the archive `{archive}`; apply it with the game's archive tool, not as loose files")));
    }
    let target = absolute_target
        .map(|target| crate::planning::readme_prose::target_with_named_folder(trimmed, source.as_deref(), target))
        .or_else(|| {
            // Likewise its destination: beside "Requires CLEO 4." or a "Copy
            // the CLEO folder" step, "Copy the data folder to your GTA SA
            // directory" still goes to the game folder.
            let aliases = inputs.game_root_aliases;
            line_stated_target(&line_context, source.as_deref(), aliases, inputs.adapter)
                .or_else(|| infer_target_from_line(&evidence_context, source.as_deref(), aliases, inputs.adapter))
                .map(|target| {
                    let keep_name = target == "."
                        && !crate::planning::readme_prose::is_game_root_folder_name(
                            source.as_deref(),
                            inputs.game_root_aliases,
                        );
                    if keep_name
                    {
                        crate::planning::readme_prose::target_with_named_folder(trimmed, source.as_deref(), target)
                    }
                    else
                    {
                        target
                    }
                })
        })
        .or_else(|| step_folder_target(trimmed, context.step_folder.as_deref()))
        .map(|target| crate::planning::readme_prose::target_with_created_folder(trimmed, target));
    // "Copy handling.dat to GTAIV/common/data": the file's words also spell
    // the package's wrapper (`Handling/`), whose own common/data mirrors the
    // destination. Copied whole, the wrapper nests common/data twice; the
    // payload is the mirrored folder that holds the named file.
    if let Some(mirrored) = mirrored_destination_source(&report.entries, lower, source.as_deref(), target.as_deref())
    {
        source = Some(mirrored);
    }
    // "Install Ultimate ASI Loader into your game folder" installs a runtime
    // the package does not ship. Taken for a copy (of the package, or of what
    // the next step names), it planned that content where the runtime goes
    // and outranked the step that places it.
    let names_no_payload = !names_own_source && conditional_source.is_none();
    let mut runtime = None;
    if names_no_payload
    {
        runtime = runtime_step_requirement(lower, target.as_deref(), &report.entries);
    }
    if let Some(runtime) = runtime
    {
        return Some(readme_instruction(
            &instruction_context,
            ReadmeInstructionDraft {
                action: ReadmeAction::Requires,
                source: None,
                target: Some(runtime.to_string()),
                confidence: ConfidenceScore {
                    value: GTA3_IMG_CONFIDENCE,
                    reasons: vec!["installs a runtime the package does not ship".to_string()],
                },
            },
        ));
    }
    if source.is_none()
    {
        // A line that quotes a specific file ("move \"d3d9.dll\" …") must only
        // map to a package folder that actually contains that file; otherwise
        // the instruction refers to a download and must stay source-less
        // rather than borrowing an unrelated folder that happens to exist.
        let named_files = quoted_file_names_in_text(trimmed);
        source = if named_files.is_empty()
        {
            infer_source_from_target_and_contents(target.as_deref(), report)
        }
        else
        {
            source_containing_named_file(report, &named_files)
        };
    }
    // A readme inside one option variant describes that variant. A source
    // inferred into a sibling choice folder belongs to the other variant, so
    // the instruction must not claim it.
    if source.as_deref().is_some_and(|source| {
        is_source_of_another_option(source, &document.path, &report.option_groups)
    })
    {
        source = None;
    }
    let mut confidence = copy_instruction_score(CopyInstructionScoreInput {
        source: &source,
        target: &target,
        line: &evidence_context,
        install_verb,
        install_section,
    });
    // Deletion guidance is not a copy destination; keep it out of auto.
    if ["delete", "remove", "apagar", "borrar", "eliminar"].iter().any(|word| lower.contains(word))
    {
        confidence.value = confidence.value.min(crate::settings::readme_auto_confidence() - MATCH_CONFIDENCE_STEP);
        confidence.reasons.push("deletion guidance".to_string());
    }
    let action = if conditional_source.is_some()
    {
        // Offered, not applied: the condition is the author's, and only the
        // profile can decide whether it holds.
        confidence.value = confidence
            .value
            .min(crate::settings::readme_auto_confidence() - MATCH_CONFIDENCE_STEP);
        confidence
            .reasons
            .push("conditional install: include the source explicitly".to_string());
        ReadmeAction::ConditionalCopy
    }
    else
    {
        ReadmeAction::Copy
    };
    return Some(readme_instruction(
        &instruction_context,
        ReadmeInstructionDraft {
            action,
            source,
            target,
            confidence,
        },
    ));
}

/// The instruction line plus a wrapped following line (when the line trails
/// off with a connector), normalized for matching.
fn readme_local_context(context: &ReadmeLineContext, line: &str) -> String
{
    return match &context.continuation
    {
        Some(continuation) => format!("{line} {}", normalize_readme_line(continuation)),
        None => line.to_string(),
    };
}

struct ReadmeContextParts<'a>
{
    line: &'a str,
    paragraph: &'a str,
    section: &'a Option<String>,
}

/// A normalized paragraph longer than this is a notes document, not one
/// installation thought; its distant paths must not become this line's source
/// or destination.
const MAX_INSTRUCTION_PARAGRAPH_CHARS: usize = 400;

/// Whether a readme under one install option inferred a source inside a
/// different option of the same package: the readme describes its own variant,
/// so the sibling's files are not its payload.
fn is_source_of_another_option(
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
        .find(|option| is_path_under_folder(&document, option))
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

fn combined_readme_context(context: ReadmeContextParts<'_>) -> String
{
    let line = context.line;
    let paragraph = context.paragraph;
    let section = context.section;
    let mut parts = Vec::new();
    if let Some(section) = section
    {
        parts.push(section.as_str());
    }
    if !paragraph.is_empty()
    {
        parts.push(paragraph);
    }
    if !parts.contains(&line)
    {
        parts.push(line);
    }
    return parts.join(" ");
}

fn readme_instruction(
    context: &ReadmeInstructionContext<'_>,
    draft: ReadmeInstructionDraft,
) -> ReadmeInstruction
{
    return ReadmeInstruction {
        source_readme: context.document.path.clone(),
        line_number: context.line_number,
        action: draft.action,
        source: draft.source,
        target: draft.target,
        confidence: draft.confidence.value,
        text: context.text.to_string(),
        normalized_text: context.normalized_text.to_string(),
        confidence_reasons: draft.confidence.reasons,
    };
}

/// A list item under a paragraph that declares incompatibilities. The item
/// names the thing, the paragraph states the rule, so the evidence carries
/// both: `* Nude Mod` alone reads as an accusation the author never wrote.
fn inherited_conflict_instruction(
    context: &ReadmeInstructionContext<'_>,
    clause: Option<&str>,
) -> ReadmeInstruction
{
    let item = context.text.trim();
    let text = match clause
    {
        Some(clause) if !clause.is_empty() => format!("{item} — {clause}"),
        _ => item.to_string(),
    };
    return ReadmeInstruction {
        source_readme: context.document.path.clone(),
        line_number: context.line_number,
        action: ReadmeAction::Conflict,
        source: None,
        target: None,
        confidence: CLEO_TEXT_CONFIDENCE,
        normalized_text: text.to_ascii_lowercase(),
        text,
        confidence_reasons: vec!["incompatibility inherited from the paragraph".to_string()],
    };
}

/// The plugin stem a config belongs to. Exact stems win; otherwise a plugin
/// whose stem extends the config stem at a word boundary counts, so
/// `Enhance ParticleTXD.ini` follows
/// `Enhance ParticleTXD (Junior_Djjr).cs`.
fn matching_plugin_stem(plugin_stems: &BTreeSet<String>, stem: &str) -> Option<String>
{
    if plugin_stems.contains(stem)
    {
        return Some(stem.to_string());
    }
    for plugin in plugin_stems
    {
        let Some(rest) = plugin.strip_prefix(stem) else {
            continue;
        };
        if rest.starts_with([' ', '(', '-', '_'])
        {
            return Some(plugin.clone());
        }
    }
    return None;
}

/// Config extensions a plugin may ship beside it. What binds a config to its
/// plugin is the shared stem; the container format is incidental (a patch may
/// use `.ini`, `.toml`, `.json`, `.yaml` or `.xml`), so any known config
/// format counts.
const PLUGIN_CONFIG_EXTENSIONS: [&str; 7] = ["ini", "cfg", "toml", "json", "yaml", "yml", "xml"];

pub(crate) fn plugin_config_stem(name: &str) -> Option<&str>
{
    let (stem, extension) = name.rsplit_once('.')?;
    if !PLUGIN_CONFIG_EXTENSIONS.contains(&extension)
    {
        return None;
    }
    return Some(stem);
}

pub(crate) fn plugin_stem(name: &str) -> Option<&str>
{
    let (stem, extension) = name.rsplit_once('.')?;
    return if matches!(extension, "asi" | "dll" | "cs" | "cleo")
    {
        Some(stem)
    }
    else
    {
        None
    };
}

/// The package file a quoted file name refers to, preferring a file that
/// already sits under the instruction's target (the same file name can exist
/// in TBoGT/ and TLAD/), then the shallowest match.
fn quoted_file_source(report: &PackageReport, line: &str, target: Option<&str>) -> Option<String>
{
    let names = quoted_file_names_in_text(line);
    if names.is_empty()
    {
        return None;
    }
    let target = target.map(|target| normalize_path(target).to_ascii_lowercase());
    let under_target = |path: &str| {
        let Some(target) = target.as_deref() else
        {
            return false;
        };
        return path
            .to_ascii_lowercase()
            .contains(&format!("/{target}/"));
    };
    let mut matches = report
        .entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| normalize_path(&entry.path))
        .filter(|path| names.contains(&file_name(&path.to_ascii_lowercase()).to_string()))
        .collect::<Vec<_>>();
    matches.sort_by(|left, right| {
        under_target(right)
            .cmp(&under_target(left))
            .then_with(|| left.len().cmp(&right.len()))
            .then_with(|| left.cmp(right))
    });
    return matches.into_iter().next();
}

/// The first quoted installer-package file the line names. Package names can
/// contain spaces ("Tunnel Light Fix for patch 7,8 and EFLC.oiv"), so this
/// reads whole quoted spans rather than the bare-file scanner.
fn installer_package_named_in_text(line: &str, adapter: GameAdapterId) -> Option<String>
{
    return quoted_spans_in_text(line)
        .into_iter()
        .chain(line.split_whitespace().map(str::to_string))
        .find(|span| crate::planning::readme_prose::is_installer_name(span, adapter));
}

fn quoted_spans_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    return quoted_span_ranges(text)
        .into_iter()
        .map(|range| span_text(&characters, range))
        .filter(|name| !name.is_empty())
        .collect();
}

/// Every quoted name the sentence presents as a source: quoted spans whose
/// preceding words are not a destination preposition ("to \"modloader\" folder"
/// is a destination).
fn quoted_source_names_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    let mut names = Vec::new();
    for (open, close) in quoted_span_ranges(text)
    {
        let before = characters[..open.saturating_sub(1)]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        if is_after_destination_preposition(&before)
        {
            continue;
        }
        let name = span_text(&characters, (open, close));
        if !name.is_empty()
        {
            names.push(name);
        }
    }
    return names;
}

/// Quoted names that the sentence presents as folders ("the 'X' folder"),
/// skipping a name right after a destination preposition ("to \"modloader\"
/// folder").
fn quoted_folder_names_in_text(text: &str) -> Vec<String>
{
    let characters = text.chars().collect::<Vec<_>>();
    let mut names = Vec::new();
    for (open, close) in quoted_span_ranges(text)
    {
        let following = characters[(close + 1).min(characters.len())..]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        let following = following.trim_start();
        let names_a_folder = following.starts_with("folder") || following.starts_with("directory");
        let before = characters[..open.saturating_sub(1)]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        if !names_a_folder || is_after_destination_preposition(&before)
        {
            continue;
        }
        let name = span_text(&characters, (open, close));
        if !name.is_empty()
        {
            names.push(name);
        }
    }
    return names;
}

/// The package folder a quoted name refers to. A quoted path
/// ("Speedo/Extras") names the folder its last component names, inside
/// folders its other components name, wherever the package wraps it.
fn quoted_folder_source(name: &str, candidates: &[String], document_folder: &str) -> Option<String>
{
    let components = path_component_words(name);
    let (folder, parents) = components.split_last()?;
    let inside_parents = candidates
        .iter()
        .filter(|candidate| {
            let candidate_components = path_component_words(candidate);
            return candidate_components
                .split_last()
                .is_some_and(|(_, candidate_parents)| candidate_parents.ends_with(parents));
        })
        .cloned()
        .collect::<Vec<_>>();
    return listed_folder_source(folder, &inside_parents, document_folder);
}

/// Each component of a path, reduced to its words; empty components dropped.
fn path_component_words(path: &str) -> Vec<String>
{
    return path
        .to_ascii_lowercase()
        .replace('\\', "/")
        .split('/')
        .map(name_words)
        .filter(|words| !words.is_empty())
        .collect();
}

/// Words that introduce where an instruction's content goes, in English and
/// in the Portuguese and Spanish whose install verbs the parser also reads
/// ("para a pasta do jogo", "en la carpeta del juego"). Narrower than
/// [`DESTINATION`]: "in" and "at" as often say where it comes from, and the
/// short words that are also English ("a", "no", "do") are left out.
const DESTINATION_MARKERS: [&str; 7] = ["to", "into", "para", "na", "em", "dentro", "en"];

/// The package folder an instruction's own line names as its payload, read
/// before the line says where the content goes ("copy the modloader folder |
/// to your GTA SA directory"), so a destination the package also ships ("to
/// the CLEO folder") is not taken for the payload.
fn line_named_source(line: &str, candidates: &[String], document_folder: &str) -> Option<String>
{
    let payload = line_payload(line);
    return infer_source_from_line(payload, candidates, document_folder);
}

/// The runtime a step into the game folder installs, when the step names one
/// as its object ("install Ultimate ASI Loader | into your game folder") and
/// the package does not ship it: a prerequisite, not a copy of the package.
fn runtime_step_requirement(line: &str, target: Option<&str>, entries: &[PackageEntry]) -> Option<&'static str>
{
    if target != Some(".")
    {
        return None;
    }
    let object = line_payload(line);
    let runtime = RUNTIME_STEPS
        .iter()
        .find(|runtime| runtime.names.iter().any(|name| object.contains(name)))?;
    let shipped = entries.iter().any(|entry| {
        let name = file_name(&entry.path);
        return !entry.is_dir && runtime.files.iter().any(|file| name.eq_ignore_ascii_case(file));
    });
    if shipped
    {
        return None;
    }
    return Some(runtime.label);
}

/// A runtime a readme may tell the user to install first: how a step names
/// it, and the files that ship it.
struct RuntimeStep
{
    label: &'static str,
    names: &'static [&'static str],
    files: &'static [&'static str],
}

const RUNTIME_STEPS: [RuntimeStep; 5] = [
    RuntimeStep {
        label: "ASI Loader",
        names: &["asi loader", "asiloader"],
        files: &["dinput8.dll", "vorbisFile.dll", "vorbisHooked.dll", "version.dll", "winmm.dll", "dsound.dll"],
    },
    RuntimeStep { label: "CLEO", names: &["cleo"], files: &["CLEO.asi"] },
    RuntimeStep { label: "Mod Loader", names: &["modloader", "mod loader"], files: &["modloader.asi"] },
    RuntimeStep { label: "SilentPatch", names: &["silentpatch", "silent patch"], files: &["SilentPatchSA.asi"] },
    RuntimeStep { label: "ScriptHook", names: &["scripthook", "script hook"], files: &["ScriptHookV.dll", "ScriptHook.dll"] },
];


/// The destination an instruction's own line states ("… to your GTA SA
/// directory"), when it states one. A line naming only where its content
/// comes from ("Copy the files from the data folder") states none, and its
/// destination is read from the lines around it.
fn line_stated_target(
    line: &str,
    source: Option<&str>,
    aliases: &[String],
    adapter: Option<GameAdapterId>,
) -> Option<String>
{
    let names_destination = DESTINATION_MARKERS.iter().any(|needle| has_line_token(LineNeedle { line, needle }));
    if !names_destination
    {
        return None;
    }
    return infer_target_from_line(line, source, aliases, adapter);
}

/// The words of an instruction before it says where its content goes: the
/// whole line when it names no destination.
fn line_payload(line: &str) -> &str
{
    let destination = DESTINATION_MARKERS
        .iter()
        .filter_map(|word| {
            let needle = format!(" {word} ");
            return line.find(&needle);
        })
        .min();
    return destination.map_or(line, |position| &line[..position]);
}

fn is_quote_character(character: char) -> bool
{
    return matches!(
        character,
        '"' | '\'' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}'
    );
}

const DESTINATION: [&str; 6] = ["to", "into", "in", "at", "inside", "within"];
fn is_after_destination_preposition(before: &str) -> bool
{
    // "to \"modloader\"" and "to your \"modloader\"" both name a destination;
    // a possessive or article may sit between the preposition and the name.
    let words: Vec<&str> = before.split_whitespace().collect();
    return words.iter().rev().take(MATCH_LAST_WORDS).any(|word| DESTINATION.contains(word));
}

/// Character ranges of each quoted span, between its quote characters.
fn quoted_span_ranges(text: &str) -> Vec<(usize, usize)>
{
    let characters = text.chars().collect::<Vec<_>>();
    let mut ranges = Vec::new();
    let mut index = 0;
    while index < characters.len()
    {
        if !is_quote_character(characters[index])
        {
            index += 1;
            continue;
        }
        let quote = characters[index];
        let open = index;
        index += 1;
        let mut close = None;
        while index < characters.len()
        {
            if characters[index] == quote
            {
                close = Some(index);
                break;
            }
            index += 1;
        }
        let Some(close) = close else {
            return ranges;
        };
        ranges.push((open + 1, close));
        index = close + 1;
    }
    return ranges;
}

fn span_text(characters: &[char], range: (usize, usize)) -> String
{
    return characters[range.0..range.1]
        .iter()
        .collect::<String>()
        .trim()
        .to_string();
}
/// Matching heuristics shared by the analysis parts.
const MATCH_PAIR_INDEX: usize = 2;
const MATCH_MIN_STEM_CHARS: usize = 2;
const MATCH_MIN_EXTENSION_CHARS: usize = 2;
const MATCH_MAX_EXTENSION_CHARS: usize = 5;
const MATCH_WINDOW_BEFORE_CHARS: usize = 80;
const MATCH_MAX_TARGET_CHARS: usize = 60;
const MATCH_MIN_CHILDREN: usize = 2;
fn normalize_readme_line(line: &str) -> String
{
    // A URL is a link, never an install path: its words ("modloader",
    // "dlcpacks") must not be read as a destination. Strip whole URL tokens
    // before word matching; the raw line stays as the instruction evidence.
    let text = line
        .split_whitespace()
        .filter(|word| !is_url_word(word))
        .collect::<Vec<_>>()
        .join(" ");
    return text.replace('\\', "/")
        .replace(
            [
                '"', '\'', '`', '\u{201c}', '\u{201d}', '\u{2018}', '\u{2019}',
            ],
            "",
        )
        .replace(['*', '\u{2022}', '\u{25e6}', '\u{25aa}', '\u{25ab}'], " ")
        .replace(['-', '\u{2013}', '\u{2014}', '\u{2192}', '\u{21d2}'], " ")
        .replace(
            [
                ':', ';', ',', '.', '(', ')', '[', ']', '{', '}', '<', '>', '_',
            ],
            " ",
        )
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

/// The line with link tokens removed but its punctuation intact: a literal
/// path keeps its file extension (`anim.img`), while a URL can still never
/// masquerade as a destination.
fn strip_url_words(line: &str) -> String
{
    return line
        .split_whitespace()
        .filter(|word| !is_url_word(word))
        .collect::<Vec<_>>()
        .join(" ");
}

/// The folder a step header navigated to, used by a line that says only
/// "drag & drop … into the folder". A line naming an archive is an archive
/// step and does not borrow this folder destination.
fn step_folder_target(line: &str, step_folder: Option<&str>) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    if lower.contains("into the archive")
    {
        return None;
    }
    let points_at_folder = lower.contains("into the folder")
        || lower.contains("into that folder")
        || lower.contains("into this folder");
    if !points_at_folder
    {
        return None;
    }
    return step_folder.map(str::to_string);
}

/// The game-relative folder a step header navigates to ("Navigate to
/// \common\data", "Navigate to x:\Grand Theft Auto IV\common\data"), so a
/// following line that says only "into the folder" keeps its destination. The
/// header must spell out a path; "navigate to the folder" is prose, not one.
fn navigated_folder_destination(line: &str) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    let phrases = ["navigate to ", "go to ", "open the folder "];
    let (index, phrase) = phrases
        .iter()
        .find_map(|phrase| lower.find(phrase).map(|index| (index, *phrase)))?;
    let tail = crate::game_strategies::trim_path_tail(&line[index + phrase.len()..]);
    if !tail.contains('\\') && !tail.contains('/')
    {
        return None;
    }
    let slashed = tail.replace('\\', "/");
    let relative = crate::game_strategies::tighten_path_segments(&slashed);
    let relative = strip_leading_drive(&relative);
    if relative.is_empty()
    {
        return None;
    }
    return Some(relative);
}

/// The archive a step header opens: "Open resident.rpf located in \pc\audio\Sfx"
/// becomes `pc/audio/Sfx/resident.rpf`. The header must say where the archive
/// lives, or spell out the path itself.
fn opened_archive_destination(line: &str) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    if !lower.contains("open")
    {
        return None;
    }
    let token = archive_destination_token(line)?;
    let slashed_token = token.replace('\\', "/");
    let archive_name = file_name(&slashed_token).to_string();
    let phrases = ["located in ", "located at ", "found in "];
    let located = phrases
        .iter()
        .find_map(|phrase| lower.find(phrase).map(|index| (index, *phrase)));
    let Some((index, phrase)) = located else
    {
        if !slashed_token.contains('/')
        {
            return None;
        }
        let relative = crate::game_strategies::tighten_path_segments(&slashed_token);
        return Some(strip_leading_drive(&relative));
    };
    let tail = crate::game_strategies::trim_path_tail(&line[index + phrase.len()..]);
    if !tail.contains('\\') && !tail.contains('/')
    {
        return None;
    }
    let folder_tail = tail.replace('\\', "/");
    let folder = crate::game_strategies::tighten_path_segments(&folder_tail);
    let folder = strip_leading_drive(&folder);
    if folder.is_empty()
    {
        return None;
    }
    return Some(format!("{folder}/{archive_name}"));
}

/// The game-relative target for an absolute readme path; a path naming the
/// game root itself is `"."`, not an empty string.
fn relative_game_target(game_root: &Path, path: &Path) -> Option<String>
{
    let relative = path.strip_prefix(game_root).ok()?;
    let normalized = normalize_path(&relative.display().to_string());
    return Some(if normalized.is_empty() { ".".to_string() } else { normalized });
}

/// Infer which package folder a readme line names. A line that spells out a
/// folder path may name any depth, so the longest matching path is the most
/// specific. A line that only names a folder ("extract the folder X") is
/// relative to the readme that says it: a readme in the package root means the
/// root folder, not a same-named folder inside an option variant. When several
/// same-named folders exist and none is beside the readme, the line is
/// ambiguous — no source is claimed rather than one being guessed.
fn infer_source_from_line(
    line: &str,
    candidates: &[String],
    document_folder: &str,
) -> Option<String>
{
    let matches = candidates
        .iter()
        .filter(|candidate| is_source_candidate_match_for_line(SourceCandidateLine { candidate, line }))
        .collect::<Vec<_>>();
    let mut path_matches = matches
        .iter()
        .copied()
        .filter(|candidate| has_candidate_path_name(line, candidate))
        .collect::<Vec<_>>();
    if !path_matches.is_empty()
    {
        path_matches.sort_by(|left, right| right.len().cmp(&left.len()).then_with(|| left.cmp(right)));
        return path_matches.first().map(|candidate| (*candidate).clone());
    }
    // Among bare names, the folder the sentence names first is the source:
    // "Put GTA VEHICLE SOUNDS to modloader" names the payload before the
    // destination, and `to modloader/` may itself be a wrapper folder. Equal
    // positions are the namesake case the readme folder disambiguates.
    let earliest = matches
        .iter()
        .map(|candidate| candidate_match_position(line, candidate))
        .min()
        .unwrap_or(0);
    let best = matches
        .iter()
        .copied()
        .filter(|candidate| candidate_match_position(line, candidate) == earliest)
        .collect::<Vec<_>>();
    let beside_readme = best
        .iter()
        .copied()
        .filter(|candidate| source_parent(candidate) == document_folder)
        .collect::<Vec<_>>();
    if beside_readme.len() == 1
    {
        return Some(beside_readme[0].clone());
    }
    if best.len() == 1
    {
        return Some(best[0].clone());
    }
    return None;
}

fn is_source_candidate_match_for_line(context: SourceCandidateLine<'_>) -> bool
{
    let candidate = context.candidate;
    let line = context.line;
    let lower = candidate.to_ascii_lowercase().replace('\\', "/");
    let name = file_name(&lower);
    if name.len() < MIN_SOURCE_NAME_LEN
    {
        return false;
    }
    return has_line_path(LinePath { line, path: &lower })
        || has_line_token(LineNeedle { line, needle: name })
        || line.contains(&format!("folder {name}"))
        || line.contains(&format!("directory {name}"))
        || line.contains(&format!("contents of {name}"))
        || line.contains(&format!("files from {name}"))
        // Readmes quote folder names: `Extract the folder "Proper Fixes" …`.
        // The quote makes the name one token to the token matcher, so accept
        // the delimited form as well.
        || line.contains(&format!("\"{name}\""))
        || line.contains(&format!("'{name}'"))
        || has_line_phrase(line, &name_words(name))
        // "WheelDetach" matches "Wheel Detach": compare compact forms.
        || line.split(|character: char| !character.is_alphanumeric()).any(|token| token.eq_ignore_ascii_case(&compact_name(name)))
}

fn has_candidate_path_name(line: &str, candidate: &str) -> bool
{
    // A single folder name is the same text as a one-segment path; only a
    // multi-segment candidate can be the path a line spells out.
    if !candidate.contains('/') && !candidate.contains('\\')
    {
        return false;
    }
    let lower = candidate.to_ascii_lowercase().replace('\\', "/");
    return has_line_path(LinePath { line, path: &lower });
}

/// Where the candidate's name appears in the normalized line, if it does.
/// A line that names a payload and a destination matches both; the payload
/// comes first in prose ("Put X to Y").
fn candidate_match_position(line: &str, candidate: &str) -> usize
{
    let lower = candidate.to_ascii_lowercase().replace('\\', "/");
    let words = name_words(file_name(&lower));
    return line.find(&words).unwrap_or(usize::MAX);
}

fn source_parent(candidate: &str) -> &str
{
    return candidate.rsplit_once('/').map(|(parent, _)| parent).unwrap_or("");
}

/// The folder a readme sits in, as a package-relative path (empty at the root).
fn readme_folder(path: &str) -> String
{
    let normalized = normalize_path(path);
    return normalized
        .rsplit_once('/')
        .map(|(folder, _)| folder.to_string())
        .unwrap_or_default();
}

fn infer_target_from_line(
    line: &str,
    source: Option<&str>,
    game_root_aliases: &[String],
    adapter: Option<GameAdapterId>,
) -> Option<String>
{
    if has_gta3_img_mention(line)
    {
        // The mod's own ModLoader folder is decided by the plan, not here.
        return Some(crate::planning::PACKAGE_GTA3_IMG_TARGET.to_string());
    }
    if let Some(subfolder) = cleo_subfolder_mention(line)
    {
        return Some(subfolder.to_string());
    }
    if has_cleo_mention(line)
    {
        return Some("CLEO".to_string());
    }
    if has_sa_modloader_name(line, adapter)
    {
        return Some("modloader".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "data" })
    {
        return Some("data".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "models" })
    {
        return Some("models".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "text" })
    {
        return Some("text".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "anim" })
    {
        return Some("anim".to_string());
    }
    if has_game_asset_folder_mention(GameAssetFolderMention { line, folder: "audio" })
    {
        return Some("audio".to_string());
    }
    if has_scripts_folder_mention(line)
    {
        return Some("scripts".to_string());
    }
    if has_plugins_folder_mention(line)
    {
        return Some("plugins".to_string());
    }
    if has_install_folder_name(line, game_root_aliases)
    {
        if let Some(source) = source
        {
            let source_name = file_name(&source.to_ascii_lowercase()).to_string();
            if matches!(
                source_name.as_str(),
                "cleo" | "data" | "models" | "text" | "anim" | "audio" | "modloader"
            )
            {
                return Some(source_name);
            }
        }
        return Some(".".to_string());
    }
    return None
}

fn has_gta3_img_mention(line: &str) -> bool
{
    return line.contains("gta3 img")
        || line.contains("gta3img")
        || line.contains("gta3 image")
        || line.contains("img archive")
        || line.contains("models/gta3")
        || line.contains("models gta3")
}

struct SourceCandidateLine<'a>
{
    candidate: &'a str,
    line: &'a str,
}

fn has_install_folder_name(line: &str, aliases: &[String]) -> bool
{
    return has_game_root_mention(line) || has_game_name_root_mention(line, aliases);
}

const MIN_GAME_NAME_ALIAS_LENGTH: usize = 4;

/// "in your GTA San Andreas" names the install folder. The game name must not
/// be followed by a path separator: "GTA San Andreas\modloader" names a
/// subfolder, not the root.
fn has_game_name_root_mention(line: &str, aliases: &[String]) -> bool
{
    for alias in aliases
    {
        let Some(position) = line.find(alias.as_str()) else {
            continue;
        };
        let rest = line[position + alias.len()..].trim_start();
        let follows_path = matches!(rest.chars().next(), Some('/') | Some('\\'));
        if follows_path
        {
            continue;
        }
        return true;
    }
    return false;
}

/// The adapter's own root vocabulary plus the detected display name, so both
/// "GTA 5 directory" and "Grand Theft Auto V folder" name the install root.
fn install_root_aliases(install: Option<&GameInstall>) -> Vec<String>
{
    let mut aliases: Vec<String> = install
        .map(|install| {
            install
                .adapter
                .root_aliases()
                .iter()
                .map(|alias| alias.to_string())
                .collect()
        })
        .unwrap_or_default();
    if let Some(install) = install
    {
        for alias in game_name_aliases(&install.display_name)
        {
            if !aliases.contains(&alias)
            {
                aliases.push(alias);
            }
        }
    }
    return aliases;
}

/// Folder aliases a readme can use for the game's install folder: the detected
/// game name and each alternative in a combined display name ("GTA IV /
/// EFLC"). Short aliases are refused so a stray word is not read as the root.
fn game_name_aliases(display_name: &str) -> Vec<String>
{
    let mut aliases = Vec::new();
    for part in display_name.split('/')
    {
        let alias = part.trim().to_ascii_lowercase();
        if alias.len() < MIN_GAME_NAME_ALIAS_LENGTH
        {
            continue;
        }
        if !aliases.contains(&alias)
        {
            aliases.push(alias);
        }
    }
    return aliases;
}

fn is_url_word(word: &str) -> bool
{
    let lower = word.to_ascii_lowercase();
    return lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("www.");
}

fn strip_leading_drive(path: &str) -> String
{
    let mut parts = path.split('/');
    let Some(first) = parts.next() else
    {
        return path.to_string();
    };
    if is_drive_segment(first)
    {
        return parts.collect::<Vec<_>>().join("/");
    }
    return path.to_string();
}

fn infer_source_from_target_and_contents(
    target: Option<&str>,
    report: &PackageReport,
) -> Option<String>
{
    let target = target?.to_ascii_lowercase();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if target == "cleo_plugins" || target == "cleo_plugin" || target.ends_with("/cleo_plugins")
    {
        return source_with_extensions(report, &["cleo"])
            .or_else(|| source_named_like(report, &["cleo_plugins", "cleo_plugin"]));
    }
    if target == "cleo_text" || target.ends_with("/cleo_text")
    {
        return source_with_extensions(report, &["fxt"])
            .or_else(|| source_named_like(report, &["cleo_text"]));
    }
    if target == "cleo_modules" || target.ends_with("/cleo_modules")
    {
        return source_named_like(report, &["cleo_modules"]);
    }
    if target == "cleo_saves" || target.ends_with("/cleo_saves")
    {
        return source_named_like(report, &["cleo_saves"]);
    }
    if target == "cleo"
    {
        return source_with_extensions(report, &["cs", "cs4", "cs3", "fxt"])
            .or_else(|| source_named_like(report, &["cleo"]));
    }
    if target == "modloader"
    {
        return source_with_game_mirror(report)
            .or_else(|| source_with_extensions(report, &["dff", "txd"]))
            .or_else(|| source_named_like(report, &["modloader"]));
    }
    if target.ends_with("/gta3.img")
    {
        return source_with_extensions(report, &["dff", "txd"])
            .or_else(|| source_named_like(report, &["gta3.img", "models"]));
    }
    if matches!(
        target.as_str(),
        "data" | "models" | "text" | "anim" | "audio"
    )
    {
        return source_named_like(report, &[&target]);
    }
    if target == "."
    {
        return source_with_extensions(report, &["asi", "dll", "ini"]);
    }
    return None
}

fn source_with_extensions(report: &PackageReport, extensions: &[&str]) -> Option<String>
{
    let mut common: Option<Vec<String>> = None;
    let mut tops: BTreeSet<String> = BTreeSet::new();
    for entry in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let matched = extensions.iter().any(|extension| path.to_ascii_lowercase().ends_with(&format!(".{extension}")));
        if !matched
        {
            continue;
        }
        let parts: Vec<String> = path.split('/').map(str::to_string).collect();
        tops.insert(if parts.len() > 1 { parts[0].clone() } else { ".".to_string() });
        let parents = &parts[..parts.len().saturating_sub(1)];
        common = Some(match common {
            None => parents.to_vec(),
            Some(current) => current.iter().zip(parents).take_while(|(left, right)| left == right).map(|(left, _)| left.clone()).collect(),
        });
    }
    let common = common?;
    if common.is_empty()
    {
        return shortest_source(tops);
    }
    return Some(common.join("/"));
}

fn source_named_like(report: &PackageReport, names: &[&str]) -> Option<String>
{
    return package_source_candidates(report)
        .into_iter()
        .find(|candidate| {
            let name = file_name(&candidate.to_ascii_lowercase()).to_string();
            names.iter().any(|expected| &name == expected)
        })
}

fn package_source_candidates(report: &PackageReport) -> Vec<String>
{
    let mut candidates = BTreeSet::new();
    for entry in &report.entries
    {
        let path = normalize_path(&entry.path);
        let parts = path
            .split('/')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        for depth in 1..=parts.len().min(MAX_TARGET_PATH_DEPTH)
        {
            candidates.insert(parts[..depth].join("/"));
        }
    }
    return candidates.into_iter().collect()
}

fn source_with_game_mirror(report: &PackageReport) -> Option<String>
{
    let mut roots = BTreeSet::new();
    for entry in &report.entries
    {
        let path = normalize_path(&entry.path);
        let parts = path.split('/').collect::<Vec<_>>();
        if parts.iter().any(|part| {
            matches!(
                part.to_ascii_lowercase().as_str(),
                "data" | "models" | "text" | "anim" | "audio"
            )
        })
        {
            roots.insert(top_level_or_parent_source(&path));
        }
    }
    return shortest_source(roots)
}

/// Whether the target path begins with the folder's name, so the folder is a
/// destination segment rather than the source.
fn is_target_naming_folder(target: &str, folder: &str) -> bool
{
    let name = file_name(&normalize_path(folder).to_ascii_lowercase()).to_string();
    if name.is_empty()
    {
        return false;
    }
    let target = target.to_ascii_lowercase();
    return target == name || target.starts_with(&format!("{name}/"));
}

/// File names a raw readme line quotes (`move "d3d9.dll" …`). The normalized
/// line strips dots and quotes, so this must read the original text. Only
/// quoted names are used: an unquoted `gta_sa.exe` usually locates the game
/// folder rather than naming a file to copy.
pub(crate) fn quoted_file_names_in_text(text: &str) -> Vec<String>
{
    let mut names: Vec<String> = Vec::new();
    for (index, segment) in text
        .split(['"', '\u{201c}', '\u{201d}', '\''])
        .enumerate()
    {
        if index % MATCH_PAIR_INDEX == 0
        {
            continue;
        }
        let lower = segment.trim().to_ascii_lowercase();
        if lower.contains(char::is_whitespace)
        {
            continue;
        }
        let Some((stem, extension)) = lower.rsplit_once('.') else {
            continue;
        };
        let plausible = stem.len() >= MATCH_MIN_STEM_CHARS
            && extension.len() >= MATCH_MIN_EXTENSION_CHARS
            && extension.len() <= MATCH_MAX_EXTENSION_CHARS
            && extension
                .chars()
                .all(|character| character.is_ascii_alphabetic());
        if plausible && !names.contains(&lower)
        {
            names.push(lower);
        }
    }
    return names;
}

/// The package source that actually contains one of the named files, so an
/// instruction about a downloaded file never borrows an unrelated folder.
fn source_containing_named_file(report: &PackageReport, names: &[String]) -> Option<String>
{
    let mut roots = BTreeSet::new();
    for entry in &report.entries
    {
        if entry.is_dir
        {
            continue;
        }
        let path = normalize_path(&entry.path);
        let name = file_name(&path).to_ascii_lowercase();
        if !names.contains(&name)
        {
            continue;
        }
        roots.insert(top_level_or_parent_source(&path));
    }
    return shortest_source(roots);
}

fn requirement_target_from_line(line: &str, raw: &str) -> Option<String>
{
    if has_cleo_mention(line)
    {
        return Some("CLEO".to_string());
    }
    if has_modloader_mention(line)
    {
        return Some("Mod Loader".to_string());
    }
    if line.contains("asi loader") || line.contains("asiloader")
    {
        return Some("ASI Loader".to_string());
    }
    if line.contains("scripthook") || line.contains("script hook")
    {
        return Some("ScriptHook".to_string());
    }
    if line.contains("silentpatch") || line.contains("silent patch")
    {
        return Some("SilentPatch".to_string());
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if line.contains("1 0 exe")
        || line.contains("original exe")
        || line.contains("hoodlum exe")
        || line.contains("us 1 0")
    {
        return Some("GTA SA 1.0 executable".to_string());
    }
    if let Some(target) = crate::planning::readme_prose::clean_game_requirement(line)
    {
        return Some(target);
    }
    return crate::planning::readme_prose::requirement_target_from_raw(raw);
}

const NEGATED_PHRASES: [&str; 15] = [
    "not needed",
    "no need",
    "don't need",
    "dont need",
    "do not need",
    "doesn't need",
    "does not need",
    "isn't needed",
    "is not needed",
    "aren't needed",
    "are not needed",
    "not required",
    "isn't required",
    "is not required",
    "without needing",
];
/// A requirement marker inside a negated clause ("no additional mod … is
/// needed") states the opposite: nothing has to be installed.
fn has_negated_requirement(line: &str) -> bool
{
    if NEGATED_PHRASES.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    let Some(needed_at) = line.find("needed") else {
        return false;
    };
    // The window is counted in bytes; it starts at the first whole character
    // inside it, or a character outside ASCII straddling its start would be
    // cut through (and reading the readme would panic).
    let mut window_start = needed_at.saturating_sub(MATCH_WINDOW_BEFORE_CHARS);
    while !line.is_char_boundary(window_start)
    {
        window_start += 1;
    }
    let window = &line[window_start..needed_at];
    let before_is_negated = window.contains(" no ")
        || window.ends_with("no ")
        || window.contains("without ");
    return before_is_negated || line.trim_start().starts_with("no ");
}

fn copy_instruction_score(input: CopyInstructionScoreInput<'_>) -> ConfidenceScore
{
    let mut confidence: f32 = COPY_SCORE_BASE;
    let mut reasons = Vec::new();
    if input.source.is_some()
    {
        confidence += COPY_SCORE_VERB_BONUS;
        reasons.push("source matched readme/package contents".to_string());
    }
    if input.target.is_some()
    {
        confidence += COPY_SCORE_TARGET_BONUS;
        reasons.push("target resolved to a game folder".to_string());
    }
    if input.install_verb
    {
        confidence += COPY_SCORE_SOURCE_BONUS;
        reasons.push("install/copy verb present".to_string());
    }
    if input.install_section
    {
        confidence += COPY_SCORE_CONTENT_BONUS;
        reasons.push("inside install/manual section".to_string());
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if has_game_root_mention(input.line) || has_cleo_mention(input.line) || has_modloader_mention(input.line)
    {
        confidence += COPY_SCORE_CONTEXT_BONUS;
        reasons.push("target wording is explicit".to_string());
    }
    if input.line.contains("contents")
    {
        confidence -= COPY_SCORE_AMBIGUITY_PENALTY;
        reasons.push("source wording says contents; review destination shape".to_string());
    }
    if input.source.is_none()
    {
        reasons.push("source not found".to_string());
    }
    if input.target.is_none()
    {
        reasons.push("target not found".to_string());
    }
    return ConfidenceScore {
        value: confidence.clamp(0.0, COPY_SCORE_MAX),
        reasons,
    }
}

fn add_readme_instruction_hint(instruction: &ReadmeInstruction, hints: &mut BTreeSet<String>)
{
    let source = instruction.source.as_deref().unwrap_or("unknown source");
    let target = instruction.target.as_deref().unwrap_or("unknown target");
    hints.insert(format!(
        "readme instruction {} {} -> {} confidence {:.0}% ({}, line {}){}",
        instruction.action,
        source,
        target,
        instruction.confidence * CONFIDENCE_PERCENT_SCALE,
        instruction.source_readme,
        instruction.line_number,
        crate::planning::readme_prose::review_reason_note(
            &instruction.confidence_reasons,
            if instruction.confidence >= crate::settings::readme_auto_confidence()
            {
                crate::planning::readme_prose::ReviewNote::AutoProposed
            }
            else
            {
                crate::planning::readme_prose::ReviewNote::NeedsReview
            },
        )
    ));
}

fn is_readme_section_heading(line: &str) -> bool
{
    // "Optional files:" heads a section; "2. (Optional) Copy the HD folder"
    // is a step, and a heading is never read as one.
    let optional_heading = has_line_token(LineNeedle { line, needle: "optional" }) && !has_install_verb(line);
    return is_install_section_heading(line)
        || optional_heading
        || has_line_token(LineNeedle { line, needle: "requirements" })
        || has_line_token(LineNeedle { line, needle: "requirement" })
        || has_line_token(LineNeedle { line, needle: "compatibility" })
}

fn has_install_verb(line: &str) -> bool
{
    return [
        "copy",
        "copied",
        "copying",
        "put",
        "paste",
        "place",
        "placed",
        "move",
        "moved",
        "extract",
        "extracted",
        "unpack",
        "unpacked",
        "unzip",
        "unzipped",
        "drag",
        "drop",
        "transfer",
        "install",
        // "Replace handling.dat in your common/data folder": a readme that
        // overwrites a game file says where the copy goes, as "copy" does.
        "replace",
        "overwrite",
        "copiar",
        "copie",
        // Portuguese and Spanish readmes (two of the language packs) say
        // "coloque/jogue a pasta na pasta modloader" and "pega/pon la carpeta
        // en modloader" far more often than "copie".
        "copia",
        "coloque",
        "coloca",
        "jogue",
        "cole",
        "mova",
        "extraia",
        "substitua",
        "pega",
        "pegue",
        "pon",
        "ponga",
        "mueve",
        "mueva",
        "extrae",
        "reemplaza",
        "reemplace",
        "skopiuj",
        "skopiruyte",
        "instalar",
        "instalacja",
        "ustanovka",
    ]
    .iter()
    .any(|word| has_line_token(LineNeedle { line, needle: word }))
        || has_cyrillic_install_verb(line)
}

fn is_install_section_heading(line: &str) -> bool
{
    let words = line.split_whitespace().count();
    return words <= SHORT_LINE_WORD_LIMIT
        && (has_line_token(LineNeedle { line, needle: "install" })
            || has_line_token(LineNeedle { line, needle: "installation" })
            || has_line_token(LineNeedle { line, needle: "manual" }))
}

fn has_requirement(line: &str) -> bool
{
    return line.contains("requires")
        || line.contains("require ")
        || line.contains("requirement")
        || line.contains("dependencies")
        || line.contains("dependency")
        || line.contains("needed")
        || line.contains("need ")
        || line.contains("must have")
        || line.contains("you need")
}

fn has_optional_marker(line: &str) -> bool
{
    return has_line_token(LineNeedle { line, needle: "optional" })
        || has_line_token(LineNeedle { line, needle: "bonus" })
        || line.contains("for rosa")
        || line.contains("compatibility patch")
        || line.contains("if you want")
        || has_localized_conditional_offer(line)
        || localized_optional_start(line).is_some()
}

/// Whether a compatibility paragraph declares named incompatibilities, so its
/// list items inherit the meaning ("These mods are NOT compatible with X:").
pub(crate) fn has_incompatibility_declaration(paragraph: &str) -> bool
{
    return paragraph.contains("not compatible") || paragraph.contains("incompatible");
}

/// The line of a compatibility paragraph that actually declares the
/// incompatibility. A list item inheriting that meaning must quote the author's
/// warning (`WARNING Incompatible with German version!`), not only its own label
/// (`* Nude Mod`), or the conflict reads as if the label were the accusation.
pub(crate) fn paragraph_incompatibility_clause(paragraph: &str) -> Option<String>
{
    for line in paragraph.lines()
    {
        let lower = line.to_ascii_lowercase();
        if lower.contains("not compatible") || lower.contains("incompatible")
        {
            return Some(line.trim().to_string());
        }
    }
    return None;
}

fn has_load_after_marker(line: &str) -> bool
{
    return order_phrase_index(line, &["priority after", "load after", "loads after"]).is_some();
}

fn has_load_before_marker(line: &str) -> bool
{
    return order_phrase_index(line, &["priority before", "load before", "loads before"]).is_some();
}

/// Index of an ordering phrase that stands on its own word boundaries, so
/// "download before" or "payload after" is not read as an instruction.
fn order_phrase_index(line: &str, phrases: &[&str]) -> Option<usize>
{
    for phrase in phrases
    {
        let mut offset = 0;
        while let Some(index) = line[offset..].find(phrase)
        {
            let start = offset + index;
            let end = start + phrase.len();
            let before = line[..start].chars().next_back();
            let after = line[end..].chars().next();
            let starts_cleanly = before
                .map(|character| !character.is_alphanumeric())
                .unwrap_or(true);
            let ends_cleanly = after
                .map(|character| !character.is_alphanumeric())
                .unwrap_or(true);
            let stands_alone = starts_cleanly && ends_cleanly;
            if stands_alone
            {
                return Some(start);
            }
            offset = end;
        }
    }
    return None;
}

/// Install verbs of Russian readmes as they are written, in Cyrillic: the
/// imperative a readme addresses the player with, the informal one, and the
/// infinitive of a heading or a list ("Установка: скопировать папку ...").
const CYRILLIC_INSTALL_VERBS: [&str; 30] = [
    "скопируйте",
    "скопируй",
    "скопировать",
    "копируйте",
    "копировать",
    "переместите",
    "перемести",
    "переместить",
    "поместите",
    "помести",
    "поместить",
    "закиньте",
    "закинь",
    "закинуть",
    "киньте",
    "кинь",
    "кинуть",
    "вставьте",
    "вставь",
    "вставить",
    "распакуйте",
    "распакуй",
    "распаковать",
    "замените",
    "замени",
    "заменить",
    "перетащите",
    "перетащи",
    "установите",
    "установить",
];

/// Whether a readme line uses a Russian install verb. Readme lines are
/// lowercased for ASCII only, so a line's Cyrillic keeps its capitals
/// ("Скопируйте"); each word is lowercased here, where only the verb is
/// compared, and package names keep the spelling they are matched with.
fn has_cyrillic_install_verb(line: &str) -> bool
{
    return line
        .split_whitespace()
        .map(|word| trim_name_edges(word).to_lowercase())
        .any(|word| CYRILLIC_INSTALL_VERBS.contains(&word.as_str()));
}

/// "If you want" and "if you need" in the readme language packs: a step they
/// open offers its content instead of installing it, as the English phrases
/// do.
const LOCALIZED_CONDITIONAL_PHRASES: [&str; 13] = [
    "se quiser",
    "se você quiser",
    "caso queira",
    "se precisar",
    "caso precise",
    "si quieres",
    "si lo deseas",
    "si deseas",
    "si necesitas",
    "если хотите",
    "если нужно",
    "по желанию",
    "при желании",
];

/// "Optionally" and "(optional)" in the readme language packs.
const LOCALIZED_OPTIONAL_WORDS: [&str; 4] = ["opcionalmente ", "opcional ", "необязательно ", "опционально "];

/// Whether a readme line offers its step on a condition in a pack language.
/// Lowercased in full here: readme lines are lowercased for ASCII only, so a
/// Russian line keeps the capital it starts with ("По желанию").
fn has_localized_conditional_offer(line: &str) -> bool
{
    let lower = line.to_lowercase();
    return LOCALIZED_CONDITIONAL_PHRASES.iter().any(|phrase| lower.contains(phrase));
}

/// Where a pack-language "optionally" starts in `line`, so the step after it
/// is the one offered. `None` when lowercasing moved the line's byte offsets.
fn localized_optional_start(line: &str) -> Option<usize>
{
    let lower = line.to_lowercase();
    if lower.len() != line.len()
    {
        return None;
    }
    return LOCALIZED_OPTIONAL_WORDS.iter().filter_map(|word| lower.find(word)).min();
}
pub(crate) fn load_after_target_from_line(line: &str) -> Option<String>
{
    return order_target_from_line(line, &["priority after", "load after", "loads after"]);
}

pub(crate) fn load_before_target_from_line(line: &str) -> Option<String>
{
    return order_target_from_line(line, &["priority before", "load before", "loads before"]);
}

/// The ordering target an instruction names: the marker's own line first (so
/// an adjacent ordering sentence in the same paragraph cannot bleed into the
/// name), falling back to the paragraph for readmes that wrap the instruction.
pub(crate) fn load_after_target_from_contexts(line: &str, evidence: &str) -> Option<String>
{
    return load_after_target_from_line(line).or_else(|| load_after_target_from_line(evidence));
}

pub(crate) fn load_before_target_from_contexts(line: &str, evidence: &str) -> Option<String>
{
    return load_before_target_from_line(line).or_else(|| load_before_target_from_line(evidence));
}

fn has_skip_install_marker(line: &str) -> bool
{
    return line.contains("do not install")
        || line.contains("dont install")
        || line.contains("do not copy")
        || line.contains("dont copy")
        // Negated placement: "cannot be installed on ModLoader" states where a
        // file must NOT go and must never become a copy root.
        || line.contains("cant be installed")
        || line.contains("can't be installed")
        || line.contains("cannot be installed")
        || line.contains("should not be installed")
        || line.contains("nao pode ser instalado")
        || line.contains("não pode ser instalado")
}

/// Generic modding guidance ("how to install a CLEO mod", "CLEO mods can be
/// installed in either place") describes possibilities, not this package's
/// layout. Treating it as an instruction rewrites real plans, so it is not an
/// instruction at all.
fn has_generic_install_guidance(line: &str) -> bool
{
    return line.contains("how to install")
        || line.contains("install instructions")
        || line.contains("install option")
        || line.contains("installation option")
        // An archive editor's file-picker workflow is not a package copy.
        || line.contains("oiv file")
        || line.contains("package installer")
        || line.contains("reverse manual install")
        // "Extract X to your desktop" edits a game file outside the manager.
        || line.contains("your desktop")
        // An interactive installer's own menu prose is not a step list.
        || line.contains("select your mods")
        || line.contains("typing in the number")
        || line.contains("installation instructions")
        || line.contains("install guide")
        || line.contains("installation guide")
        || line.contains("como instalar")
        || line.contains("when installing a")
        || line.contains("ao instalar")
        || line.contains("can be installed in")
        || line.contains("pode ser instalado")
        || line.contains("prefer to include")
        || line.contains("prefira incluir")
        || line.contains("preferably install")
        // A loader's own description/usage prose teaches how to install *any*
        // mod, not how to install this package: "easy way to install and
        // uninstall your modifications", "the usage is simple", "to install a
        // mod in Mod Loader".
        || line.contains("install and uninstall")
        || line.contains("instalar e desinstalar")
        || line.contains("install a mod")
        || line.contains("instalar um mod")
        || line.contains("usage is simple")
        || line.contains("deseja instalar")
}

fn top_level_or_parent_source(path: &str) -> String
{
    let parts = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if parts.len() <= 1
    {
        return ".".to_string();
    }
    return parts[..parts.len().saturating_sub(1).min(1)].join("/");
}

fn shortest_source(roots: BTreeSet<String>) -> Option<String>
{
    return roots
        .into_iter()
        .min_by(|left, right| left.len().cmp(&right.len()).then_with(|| left.cmp(right)))
}

/// The CLEO subfolder a line names as a folder ("your `cleo_plugins` folder",
/// read as "cleo plugins folder" once normalized): CLEO 5 loads plugins,
/// text, modules and saves each from its own folder, so a readme naming one
/// means it, not CLEO/ itself. "The CLEO plugins" alone names files.
fn cleo_subfolder_mention(line: &str) -> Option<&'static str>
{
    return CLEO_SUBFOLDERS.iter().copied().find(|folder| {
        let spaced = folder.replace('_', " ");
        return [*folder, spaced.as_str()].iter().any(|name| {
            let phrases = [format!("{name} folder"), format!("{name} directory"), format!("folder {name}"), format!("/{name}")];
            return phrases.iter().any(|phrase| line.contains(phrase.as_str()));
        });
    });
}

const CLEO_SUBFOLDERS: [&str; 4] = ["cleo_plugins", "cleo_text", "cleo_modules", "cleo_saves"];

fn has_cleo_mention(line: &str) -> bool
{
    return has_line_token(LineNeedle { line, needle: "cleo" })
        || line.contains("cleo folder")
        || line.contains("cleo directory")
        || line.contains("cleo dir")
}

/// The folder a script hook (and San Andreas' ASI loader) loads from, named
/// as a folder: "your scripts folder", "folder scripts", "…/scripts". The bare
/// word is not enough: "copy the .cs scripts into the game folder" names
/// files, not this folder.
fn has_scripts_folder_mention(line: &str) -> bool
{
    return ["scripts folder", "scripts directory", "folder scripts", "directory scripts", "/scripts"]
        .iter()
        .any(|phrase| line.contains(phrase));
}

/// The folder ASI loaders read plugins from (GTA IV's, and Ultimate ASI
/// Loader in every game), named as a folder: "your plugins folder",
/// "folder plugins", "…/plugins". A line naming CLEO's `cleo_plugins` is
/// read as CLEO's before this is asked.
fn has_plugins_folder_mention(line: &str) -> bool
{
    return ["plugins folder", "plugins directory", "folder plugins", "directory plugins", "/plugins"]
        .iter()
        .any(|phrase| line.contains(phrase));
}

/// Whether a line's "mod loader" can be San Andreas's ModLoader, the folder a
/// `modloader` target means. Other games have no ModLoader: in a GTA V readme
/// the words name Lenny's Mod Loader, and that game maps the target to its
/// root. An install the manager cannot identify is treated as San Andreas.
fn has_sa_modloader_name(line: &str, adapter: Option<GameAdapterId>) -> bool
{
    return has_modloader_mention(line)
        && adapter.is_none_or(GameAdapterId::has_sa_runtime_mechanics);
}

fn has_modloader_mention(line: &str) -> bool
{
    return line.contains("modloader") || line.contains("mod loader") || line.contains("mod-loader");
}

/// A high-confidence readme sentence that places a named package folder in the
/// game folder outranks the detector's loader mirror for that same folder: the
/// author has said where the folder goes. Only the mirror is replaced — a
/// component split that routes files somewhere specific keeps its routing, and
/// a sentence below the auto threshold changes nothing.
fn apply_readme_placement_instructions(report: &mut PackageReport)
{
    let auto_confidence = crate::settings::readme_auto_confidence();
    let placements: BTreeSet<String> = report
        .readme_instructions
        .iter()
        .filter(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .filter(|instruction| instruction.confidence >= auto_confidence)
        .filter(|instruction| instruction.target.as_deref() == Some("."))
        .filter_map(|instruction| instruction.source.as_deref())
        .map(|source| normalize_path(source).to_ascii_lowercase())
        .collect();
    if placements.is_empty()
    {
        return;
    }
    // Only a folder the detector mirrored into the loader needs correcting; a
    // folder already placed elsewhere agrees with the author.
    let mirrored_sources: BTreeSet<String> = report
        .install_candidates
        .iter()
        .filter(|candidate| candidate.target_strategy.contains("modloader"))
        .map(|candidate| normalize_path(&candidate.source_root).to_ascii_lowercase())
        .filter(|source| placements.contains(source))
        .collect();
    if mirrored_sources.is_empty()
    {
        return;
    }
    // The sentence places the whole folder, so its split candidates (one for
    // the ASI, one for a config, ...) collapse into one folder root. Otherwise
    // the split copies only the recognised files and leaves the rest behind.
    let mut merged: BTreeMap<String, InstallCandidate> = BTreeMap::new();
    let mut kept = Vec::new();
    for candidate in std::mem::take(&mut report.install_candidates)
    {
        let source = normalize_path(&candidate.source_root).to_ascii_lowercase();
        if !mirrored_sources.contains(&source)
        {
            kept.push(candidate);
            continue;
        }
        let entry = merged.entry(source).or_insert_with(|| InstallCandidate {
            source_root: candidate.source_root.clone(),
            target_strategy: String::new(),
            file_count: 0,
            total_bytes: 0,
            component_paths: BTreeSet::new(),
            notes: BTreeSet::new(),
            file_paths: Vec::new(),
        });
        entry.component_paths.extend(candidate.component_paths);
        entry.notes.extend(candidate.notes);
        entry.file_paths.extend(candidate.file_paths);
    }
    let mut placed = Vec::new();
    for (_, mut candidate) in merged
    {
        candidate.target_strategy = README_PLACEMENT_TARGET_STRATEGY.to_string();
        candidate.component_paths.remove(&Component::ModLoaderContent);
        let source_path = normalize_path(&candidate.source_root);
        candidate.file_paths = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .map(|entry| normalize_path(&entry.path))
            .filter(|path| {
                is_path_under_source(path, &source_path) && !is_runtime_payload_path(path)
            })
            .collect();
        candidate.file_count = candidate.file_paths.len();
        candidate.total_bytes = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .filter(|entry| !is_runtime_payload_path(&normalize_path(&entry.path)))
            .filter(|entry| is_path_under_source(&normalize_path(&entry.path), &source_path))
            .map(|entry| entry.size)
            .sum();
        placed.push(candidate.source_root.clone());
        kept.push(candidate);
    }
    report.install_candidates = kept;
    placed.sort();
    report.context_hints.insert(format!(
        "readme places {} in the game folder; the loader mirror was dropped",
        placed.join(", ")
    ));
}

/// Target strategy for a folder the author places in the game folder: a direct
/// managed copy at the game root, not the bootstrap kind a literal "game root"
/// would select.
const README_PLACEMENT_TARGET_STRATEGY: &str = "game directory (readme placement)";

/// Loader proxies and game executables are runtime content a run never copies;
/// keeping them out of the merged candidate's file list also keeps the folder
/// root out of the bootstrap kind.
fn is_runtime_payload_path(path: &str) -> bool
{
    let Some(name) = path.rsplit('/').next() else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    return crate::constants::loader_proxy_file_names()
        .iter()
        .any(|known| *known == name)
        || crate::constants::game_executable_names()
            .iter()
            .any(|known| *known == name);
}

/// A translation container's immediate language folders are the choices. One
/// candidate for the whole container would copy
/// `cleo_text/<language>/file`, but CLEO reads text files flat, so split the
/// container into one candidate per language; each is an option and copies
/// its own files directly into the target.
fn split_translation_container_candidates(
    entries: &[PackageEntry],
    roots: &mut BTreeMap<String, InstallCandidate>,
    state: &mut EntryClassificationState,
)
{
    let container_keys: Vec<String> = roots
        .iter()
        .filter(|(_, candidate)| {
            normalize_path(&candidate.source_root)
                .rsplit('/')
                .next()
                .is_some_and(is_translation_folder_name)
        })
        .map(|(key, _)| key.clone())
        .collect();
    for key in container_keys
    {
        let Some(candidate) = roots.remove(&key) else {
            continue;
        };
        let container = normalize_path(&candidate.source_root);
        let children = translation_language_folders(entries, &container);
        if children.len() < MATCH_MIN_CHILDREN
        {
            roots.insert(key, candidate);
            continue;
        }
        // The language folders are the choices; the container itself no
        // longer names a source, so it does not belong in the option list.
        state
            .option_roots
            .retain(|option| !option.eq_ignore_ascii_case(&container));
        for child in children
        {
            let files = candidate
                .file_paths
                .iter()
                .filter(|path| is_path_under_source(&normalize_path(path), &child))
                .cloned()
                .collect::<Vec<_>>();
            if files.is_empty()
            {
                continue;
            }
            let (file_count, total_bytes) = entries
                .iter()
                .filter(|entry| !entry.is_dir)
                .filter(|entry| is_path_under_source(&normalize_path(&entry.path), &child))
                .fold((0usize, 0u64), |(count, bytes), entry| {
                    (count + 1, bytes + entry.size)
                });
            let mut notes = candidate.notes.clone();
            notes.insert(format!("language folder of {container}"));
            roots.insert(
                child.clone(),
                InstallCandidate {
                    source_root: child.clone(),
                    target_strategy: candidate.target_strategy.clone(),
                    file_count,
                    total_bytes,
                    component_paths: candidate.component_paths.clone(),
                    notes,
                    file_paths: files,
                },
            );
            state.option_roots.insert(child);
        }
    }
}

/// The immediate child folders of a translation container that hold files.
fn translation_language_folders(entries: &[PackageEntry], container: &str) -> BTreeSet<String>
{
    let container_parts: Vec<&str> = container.split('/').filter(|part| !part.is_empty()).collect();
    let mut folders = BTreeSet::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        if parts.len() <= container_parts.len()
        {
            continue;
        }
        let shares_container = parts
            .iter()
            .zip(&container_parts)
            .all(|(part, container)| part.eq_ignore_ascii_case(container));
        if !shares_container
        {
            continue;
        }
        folders.insert(parts[..container_parts.len() + 1].join("/"));
    }
    return folders;
}

/// When a package's readme names exactly one source folder with high
/// confidence, that folder is the author's install even if the shared-payload
/// heuristic grouped it with a sibling as an alternative (a base pack beside a
/// one-model alternate). A package whose readme names several sources may
/// genuinely describe choices, so its option groups are left alone.
fn apply_readme_author_sources(report: &mut PackageReport)
{
    let auto_confidence = crate::settings::readme_auto_confidence();
    let sources: BTreeSet<String> = report
        .readme_instructions
        .iter()
        .filter(|instruction| matches!(instruction.action, ReadmeAction::Copy))
        .filter(|instruction| instruction.confidence >= auto_confidence)
        .filter(|instruction| has_quoted_source_name(instruction))
        .filter(|instruction| !has_alternative_list_instruction(&instruction.text))
        .filter(|instruction| !has_optional_content_mention(&instruction.text))
        .filter_map(|instruction| instruction.source.as_deref())
        .map(|source| normalize_path(source).to_ascii_lowercase())
        .collect();
    if sources.is_empty()
    {
        return;
    }
    // The author's named folder is the install; option groups that are the
    // folder itself or live inside it are alternatives of its contents, not of
    // the folder as a whole.
    report.option_groups.retain(|option| {
        let option = normalize_path(option).to_ascii_lowercase();
        return !sources.iter().any(|source| {
            return option == *source || option.starts_with(&(source.clone() + "/"));
        });
    });
}

/// A sentence choosing between quoted alternatives ("Extract the "2K" or "4K"
/// folder") must keep the alternative grouping; an "and" list is cumulative
/// ("Extract the "CLEO" and "modloader" folders to your GTA SA folder").
fn has_alternative_list_instruction(text: &str) -> bool
{
    let lowered = format!(" {} ", text.to_ascii_lowercase());
    return lowered.contains(" or ") || lowered.contains(" ou ");
}

/// A sentence offering optional content ("optional urbanizations", Portuguese
/// "opcionais", an "extras" folder) is a choice, not the package install; its
/// quoted source must not be taken out of the option list.
fn has_optional_content_mention(text: &str) -> bool
{
    let lowered = format!(" {} ", text.to_ascii_lowercase());
    return [" optional", " opcional", " opcionais", " extras", " extra ", " bonus", " bônus", " choose", " escolha", " elige", " select one"]
        .iter()
        .any(|word| lowered.contains(word));
}

const SEPARATORS: [char; 10] = ['.', ',', ';', '!', '?', '(', ')', '[', ']', ':'];
/// The name an ordering line actually gives ("Load after Proper Fixes.").
/// Generic continuations ("this", "the game") and missing names yield `None`,
/// so the instruction stays evidence-only.
fn order_target_from_line(line: &str, markers: &[&str]) -> Option<String>
{
    for marker in markers
    {
        let Some(index) = order_phrase_index(line, &[*marker]) else {
            continue;
        };
        let tail = line[index + marker.len()..].trim_start_matches([' ', ':', '-', '>']);
        let target = tail
            .split(SEPARATORS)
            .next()
            .unwrap_or("")
            .trim()
            .trim_matches(['\'', '"']);
        if target.is_empty() || target.len() > MATCH_MAX_TARGET_CHARS
        {
            continue;
        }
        let lower = target.to_ascii_lowercase();
        let generic = [
            "this",
            "the game",
            "everything",
            "everything else",
            "all mods",
            "all other mods",
            "other mods",
            "mod loader",
            "cleo",
            "it",
            "them",
        ];
        if generic.contains(&lower.as_str())
        {
            continue;
        }
        return Some(target.to_string());
    }
    return None;
}

fn is_path_under_source(path: &str, source: &str) -> bool
{
    let path = path.to_ascii_lowercase();
    let source = source.to_ascii_lowercase();
    return path == source || path.starts_with(&format!("{source}/"));
}

/// Whether the sentence explicitly quotes the folder it names. Prose that
/// describes choices ("options (Waxed or Pubic Hair)") can also resolve to one
/// source at high confidence; only an explicit, quoted folder instruction is
/// strong enough to override the alternative grouping.
fn has_quoted_source_name(instruction: &ReadmeInstruction) -> bool
{
    let Some(source) = instruction.source.as_deref() else {
        return false;
    };
    // A quoted name is the source's last component; a quoted path
    // ("Speedo/Extras") its last components.
    let wanted = path_component_words(source);
    return quoted_spans_in_text(&instruction.text).iter().any(|quoted| {
        let named = path_component_words(quoted);
        return !named.is_empty() && wanted.ends_with(&named);
    });
}

/// Within one install target, a candidate whose files overlap another's but
/// that ships fewer files is an overlay (an alternate texture beside the base
/// pack). Operations apply in candidate order, so an overlay must run after
/// the pack it overlays; otherwise the base overwrites the chosen overlay's
/// file.
fn order_overlay_candidates(candidates: &mut [InstallCandidate])
{
    let mut overlays: BTreeSet<String> = BTreeSet::new();
    for (index, candidate) in candidates.iter().enumerate()
    {
        for other in candidates.iter().skip(index + 1)
        {
            if candidate.target_strategy != other.target_strategy
            {
                continue;
            }
            if shared_relative_files(candidate, other) == 0
            {
                continue;
            }
            let smaller = match candidate.file_count.cmp(&other.file_count)
            {
                std::cmp::Ordering::Less => candidate,
                std::cmp::Ordering::Greater => other,
                std::cmp::Ordering::Equal => continue,
            };
            overlays.insert(smaller.source_root.to_ascii_lowercase());
        }
    }
    if overlays.is_empty()
    {
        return;
    }
    candidates.sort_by(|left, right| {
        let left_overlay = overlays.contains(&left.source_root.to_ascii_lowercase());
        let right_overlay = overlays.contains(&right.source_root.to_ascii_lowercase());
        return left_overlay.cmp(&right_overlay);
    });
}

fn shared_relative_files(left: &InstallCandidate, right: &InstallCandidate) -> usize
{
    let left_files: BTreeSet<String> = left
        .file_paths
        .iter()
        .map(|path| relative_to_source(path, &left.source_root))
        .collect();
    return right
        .file_paths
        .iter()
        .filter(|path| {
            let relative = relative_to_source(path, &right.source_root);
            left_files.contains(&relative)
        })
        .count();
}

fn relative_to_source(path: &str, source: &str) -> String
{
    let path = normalize_path(path);
    let source = normalize_path(source);
    let relative = path
        .strip_prefix(&(source.clone() + "/"))
        .unwrap_or(&path);
    return relative.to_ascii_lowercase();
}

struct GameTreeMirror
{
    source: String,
    strategy: String,
    component: Option<Component>,
}

/// A path below a variant root that mirrors the game tree
/// ("(settings)/2- Medium/CLEO/Urbanize/Urbanize.ini"): the copy source is the
/// tree's own folder so `Urbanize/…` stays under CLEO. A tree folder at the
/// package root is not a mirror (index 0).
fn game_tree_mirror(path: &str) -> Option<GameTreeMirror>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    for (index, part) in parts.iter().enumerate()
    {
        if index == 0
        {
            continue;
        }
        let lower = part.to_ascii_lowercase();
        let (strategy, component, include_segment) = match lower.as_str()
        {
            "cleo" => ("cleo", Some(Component::Cleo), true),
            "modloader" => ("modloader", None, true),
            "data" | "models" | "text" | "anim" | "audio" => (".", None, false),
            _ => continue,
        };
        let source = if include_segment
        {
            parts[..=index].join("/")
        }
        else
        {
            parts[..index].join("/")
        };
        return Some(GameTreeMirror {
            source,
            strategy: strategy.to_string(),
            component,
        });
    }
    return None;
}
/// Alternate-name matching needs two members; a token pair comparison spans
/// two tokens; a path has at least two parts.
const MIN_FOLDERS: usize = 2;
const TOKEN_PAIR: usize = 2;
const MIN_EFFECTIVE: usize = 2;
const MIN_PATH_PARTS: usize = 2;

fn has_game_root_mention(line: &str) -> bool
{
    return line.contains("game root")
        || line.contains("root folder")
        || line.contains("root directory")
        || line.contains("main folder")
        || line.contains("main directory")
        || line.contains("install folder")
        || line.contains("installation folder")
        || line.contains("install directory")
        || line.contains("installation directory")
        || line.contains("game folder")
        || line.contains("game directory")
        || line.contains("gta folder")
        || line.contains("gta directory")
        || line.contains("gta sa folder")
        || line.contains("gta sa directory")
        || line.contains("gta san andreas folder")
        || line.contains("gta san andreas directory")
        || line.contains("folder with the game")
        || line.contains("folder where gta sa exe")
        || line.contains("directory where gta sa exe")
        || line.contains("folder with gta sa exe")
        || line.contains("gta sa exe")
        || line.contains("carpeta del juego")
        || line.contains("directorio del juego")
        || line.contains("pasta do jogo")
        || line.contains("diretorio do jogo")
        || line.contains("folderu gry")
        || line.contains("katalogu gry")
        || line.contains("papku s igroy")
        || line.contains("papka igry")
        || has_main_qualifier_folder_mention(line);
}

const MAX_QUALIFIER_WORDS: usize = 3;
/// "main <qualifier> folder/directory" names the game root when the qualifier
/// is a short game-title phrase ("main GTA V folder", "main game directory").
/// A qualifier naming a game subfolder ("main mods folder") keeps its own
/// meaning, so it is not treated as the root.
fn has_main_qualifier_folder_mention(line: &str) -> bool
{
    let subfolder_words = [
        "data", "models", "text", "anim", "audio", "cleo", "modloader", "mods", "scripts",
        "plugins", "update",
    ];
    let words: Vec<&str> = line.split_whitespace().collect();
    for (index, word) in words.iter().enumerate()
    {
        if *word != "main"
        {
            continue;
        }
        let mut names_folder = false;
        let mut names_subfolder = false;
        for qualifier in words.iter().skip(index + 1).take(MAX_QUALIFIER_WORDS)
        {
            if matches!(*qualifier, "folder" | "directory")
            {
                names_folder = true;
                break;
            }
            names_subfolder = names_subfolder || subfolder_words.contains(qualifier);
        }
        if names_folder && !names_subfolder
        {
            return true;
        }
    }
    return false;
}

struct GameAssetFolderMention<'a>
{
    line: &'a str,
    folder: &'a str,
}

/// The game asset folders a line names as sources. A line naming several
/// ("models,anim,data folders") is one sentence with several sources and must
/// not be reduced to a single source/target pair.
fn asset_folders_named_in_line(line: &str) -> Vec<&'static str>
{
    return ["models", "data", "text", "anim", "audio"]
        .into_iter()
        .filter(|folder| {
            has_game_asset_folder_mention(GameAssetFolderMention { line, folder })
        })
        .collect();
}

fn has_game_asset_folder_mention(mention: GameAssetFolderMention<'_>) -> bool
{
    let line = mention.line;
    let folder = mention.folder;
    return has_line_token(LineNeedle { line, needle: folder })
        && (line.contains("folder") || line.contains("directory") || line.contains("copy"));
}

#[derive(Clone, Copy)]
struct LineNeedle<'a>
{
    line: &'a str,
    needle: &'a str,
}

fn has_line_path(line_path: LinePath<'_>) -> bool
{
    let line = line_path.line;
    let path = line_path.path;
    if has_line_token(LineNeedle { line, needle: path })
    {
        return true;
    }
    // Only a multi-segment path can be written with spaces between its
    // segments. A one-word name must be a whole token: "mod" is not present
    // because the line says "modloader".
    if !path.contains('/')
    {
        return false;
    }
    let path_words = path.replace('/', " ");
    return line.contains(&path_words);
}

fn has_named_file_in_folder(folder: &str, files: &[String]) -> bool
{
    let prefix = format!("{}/", folder.to_ascii_lowercase());
    return files
        .iter()
        .any(|path| path.to_ascii_lowercase().starts_with(&prefix));
}

fn has_name_mention(line: &str, name: &str) -> bool
{
    let words = name_words(&name.to_ascii_lowercase());
    return !words.is_empty() && has_line_token(LineNeedle { line, needle: &words });
}

/// Whether the line names this entry: `Some(true)` when it names the file
/// itself, `Some(false)` when it names only a folder containing it. An
/// extensionless file's name is an ordinary word in the line ("WEAPONS" in
/// "weapons.img"), so only a folder name may claim it.
fn archive_entry_names(line_lower: &str, path_lower: &str) -> Option<bool>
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

const MIN_EVIDENCE_STEM_CHARS: usize = 5;
/// Whether the line names the stem as a whole word. Short stems are ordinary
/// words (`wad`, `hud`) and match prose too readily.
fn has_file_stem_mention(line_lower: &str, stem: &str) -> bool
{
    if stem.len() < MIN_EVIDENCE_STEM_CHARS
    {
        return false;
    }
    let is_boundary = |character: Option<char>| {
        character.is_none_or(|character| !character.is_ascii_alphanumeric())
    };
    let mut start = 0;
    while let Some(position) = line_lower[start..].find(stem)
    {
        let index = start + position;
        let before = line_lower[..index].chars().next_back();
        let after = line_lower[index + stem.len()..].chars().next();
        if is_boundary(before) && is_boundary(after)
        {
            return true;
        }
        start = index + stem.len();
    }
    return false;
}

/// Whether the line actually moves content into an archive. A step header
/// ("Open weapons.img located in …") names one but does not copy into it; only
/// a transfer verb makes a claim.
fn has_archive_content_claim(line_lower: &str) -> bool
{
    let verbs = [
        "drag", "drop", "copy", "install", "put", "place", "move", "transfer", "import",
    ];
    return verbs.iter().any(|verb| line_lower.contains(verb));
}

/// The destination archive of a claim: the archive a step header opened, when
/// the line says "into the archive"; otherwise the archive token named on the
/// line itself.
fn archive_claim_destination(context: &ReadmeLineContext, line_lower: &str) -> Option<String>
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

/// A line telling the reader to run a batch/shell installer is a manual step,
/// not a copy: the manager never runs scripts, and the "install" in
/// `INSTALL - EHI.bat` must not be read as an install verb.
fn has_runnable_installer_name(original: &str, normalized: &str) -> bool
{
    let runs = ["run", "execute", "executar", "ejecutar"]
        .iter()
        .any(|word| has_line_token(LineNeedle { line: normalized, needle: word }));
    let lower = original.to_ascii_lowercase();
    let names_script = [".bat", ".cmd", ".ps1", ".sh"]
        .iter()
        .any(|extension| lower.contains(extension));
    return runs && names_script;
}

fn has_line_phrase(line: &str, phrase: &str) -> bool
{
    if phrase.is_empty()
    {
        return false;
    }
    if line == phrase || line.starts_with(&(phrase.to_string() + " "))
    {
        return true;
    }
    return line.contains(&format!(" {phrase} ")) || line.ends_with(&format!(" {phrase}"));
}

struct LinePath<'a>
{
    line: &'a str,
    path: &'a str,
}

fn add_readme_context_hints(text: &str, hints: &mut BTreeSet<String>)
{
    let lower = text.to_ascii_lowercase();
    if lower.contains("cleo")
    {
        hints.insert("readme mentions CLEO install requirements".to_string());
    }
    if lower.contains("modloader") || lower.contains("mod loader")
    {
        hints.insert("readme mentions Mod Loader install support".to_string());
    }
    if lower.contains("asi loader") || lower.contains(".asi")
    {
        hints.insert("readme mentions ASI/plugin install requirements".to_string());
    }
    if lower.contains("copy") && lower.contains("root")
    {
        hints.insert("readme mentions copying files to the game root".to_string());
    }
}

/// Parse a `.wrap` manifest before classification. Its entry is then removed
/// from the package content: the manifest is metadata, never a payload or
/// manual step, and a later export writes a fresh one.
fn collect_wrap_manifest_roots(report: &mut PackageReport) -> Result<(), AppError>
{
    let Some(manifest_path) = wrap_manifest_path(report) else {
        if matches!(report.kind, PackageKind::Wrap)
        {
            return Err(AppError::Usage(
                ".wrap package must contain wrap.json, manifest.json, or package.wrap.json"
                    .to_string(),
            ));
        }
        return Ok(());
    };
    let Some(text) =
        read_package_text_file(&report.package, &manifest_path, MANIFEST_README_MAX_BYTES)?
    else {
        return Ok(());
    };
    let parsed = serde_json::from_str::<WrapManifestFile>(&text);
    // Outside a .wrap package, `manifest.json` is as often another tool's
    // metadata (a Thunderstore package's, for one). One that declares no
    // install roots is not a .wrap manifest and stays package content; a
    // .wrap package must carry a valid one.
    let declares_roots = parsed
        .as_ref()
        .is_ok_and(|manifest| !manifest.install_roots.is_empty());
    if !matches!(report.kind, PackageKind::Wrap) && !declares_roots
    {
        return Ok(());
    }
    let manifest = parsed
        .map_err(|err| AppError::Usage(format!("invalid .wrap manifest {manifest_path}: {err}")))?;
    validate_wrap_manifest(report, &manifest_path, &manifest)?;
    refuse_content_for_another_game(manifest.game.as_deref(), &report.game_root, ".wrap package")?;
    if matches!(report.kind, PackageKind::Wrap)
    {
        // The manifest is the wrapper's own metadata, not mod content. Leaving
        // it in the entry list made it a manual placement step and made a
        // re-export refuse because the source already held a `wrap.json`.
        report.entries.retain(|entry| {
            entry.is_dir || !normalize_path(&entry.path).eq_ignore_ascii_case(&manifest_path)
        });
    }
    let roots = manifest
        .install_roots
        .into_iter()
        .map(manifest_install_root_from_json)
        .collect();
    report.manifest_roots = roots;
    if !report.manifest_roots.is_empty()
    {
        report
            .context_hints
            .insert(format!("using explicit .wrap manifest: {manifest_path}"));
    }
    return Ok(());
}

fn wrap_manifest_path(report: &PackageReport) -> Option<String>
{
    let known = ["wrap.json", "manifest.json", "package.wrap.json"];
    return report.entries.iter().find_map(|entry| {
        if entry.is_dir
        {
            return None;
        }
        let normalized = normalize_path(&entry.path);
        let lower = normalized.to_ascii_lowercase();
        if known
            .iter()
            .any(|name| lower == *name || lower.ends_with(&format!("/{name}")))
        {
            Some(normalized)
        }
        else
        {
            None
        }
    });
}

fn validate_wrap_manifest(
    report: &PackageReport,
    manifest_path: &str,
    manifest: &WrapManifestFile,
) -> Result<(), AppError>
{
    if manifest.install_roots.is_empty()
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} must define at least one install_roots entry"
        )));
    }
    for (idx, root) in manifest.install_roots.iter().enumerate()
    {
        validate_wrap_install_root(report, manifest_path, idx, root)?;
    }
    return Ok(());
}

fn validate_wrap_install_root(
    report: &PackageReport,
    manifest_path: &str,
    idx: usize,
    root: &WrapInstallRootFile,
) -> Result<(), AppError>
{
    let source = normalize_path(&root.source);
    let target = normalize_path(&root.target);
    validate_wrap_relative_path(WrapRelativePathField { manifest_path, idx, field: "source", value: &source })?;
    validate_wrap_relative_path(WrapRelativePathField { manifest_path, idx, field: "target", value: &target })?;
    validate_wrap_kind(manifest_path, idx, &root.kind)?;
    path_from_package_root(&target).map_err(|err| {
        AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].target is invalid: {err}"
        ))
    })?;
    if !has_wrap_source(report, &source)
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].source does not exist in package: {source}"
        )));
    }
    return Ok(());
}

struct WrapRelativePathField<'a>
{
    manifest_path: &'a str,
    idx: usize,
    field: &'a str,
    value: &'a str,
}

fn validate_wrap_relative_path(path_field: WrapRelativePathField<'_>) -> Result<(), AppError>
{
    let manifest_path = path_field.manifest_path;
    let idx = path_field.idx;
    let field = path_field.field;
    let value = path_field.value;
    if value.trim().is_empty()
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].{field} must not be empty"
        )));
    }
    let path = Path::new(value);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if path.is_absolute() || value.starts_with('/') || has_parent_segment(value)
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].{field} must be a relative package path: {value}"
        )));
    }
    return Ok(());
}

fn has_parent_segment(value: &str) -> bool
{
    return value.split('/').any(|part| part == "..");
}

fn validate_wrap_kind(manifest_path: &str, idx: usize, kind: &str) -> Result<(), AppError>
{
    return if target_kind_from_manifest(kind).is_some()
    {
        Ok(())
    }
    else
    {
        Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].kind is unsupported: {kind}"
        )))
    };
}

fn has_wrap_source(report: &PackageReport, source: &str) -> bool
{
    if source == "."
    {
        return true;
    }
    return report.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path);
        path == source || path.starts_with(&format!("{source}/"))
    });
}

fn default_manifest_kind() -> String
{
    return "modloader".to_string();
}

#[derive(Deserialize)]
struct WrapManifestFile
{
    #[serde(default, alias = "install")]
    install_roots: Vec<WrapInstallRootFile>,
    /// The game the roots were made for, when the manager wrote the wrap.
    #[serde(default)]
    game: Option<String>,
}

#[derive(Deserialize)]
struct WrapInstallRootFile
{
    source: String,
    target: String,
    #[serde(default = "default_manifest_kind")]
    kind: String,
    #[serde(default)]
    optional: bool,
    #[serde(default = "is_default_manifest_enabled")]
    enabled: bool,
    #[serde(default)]
    notes: Vec<String>,
}

fn is_default_manifest_enabled() -> bool
{
    return true;
}

fn manifest_install_root_from_json(root: WrapInstallRootFile) -> ManifestInstallRoot
{
    return ManifestInstallRoot {
        source: normalize_path(&root.source),
        target: normalize_path(&root.target),
        kind: target_kind_from_manifest(&root.kind).unwrap_or(TargetKind::ModLoader),
        optional: root.optional,
        enabled: root.enabled,
        notes: root.notes,
    };
}

fn target_kind_from_manifest(kind: &str) -> Option<TargetKind>
{
    return match kind.to_ascii_lowercase().as_str()
    {
        "modloader" => Some(TargetKind::ModLoader),
        "cleo" => Some(TargetKind::Cleo),
        "cleo_text" => Some(TargetKind::CleoText),
        "cleo_plugins" | "cleo_plugin" => Some(TargetKind::CleoPlugin),
        "cleo_modules" | "cleo_module" => Some(TargetKind::CleoModules),
        "cleo_saves" | "cleo_save" => Some(TargetKind::CleoSaves),
        "asi" | "plugin" => Some(TargetKind::Asi),
        "scripts" | "script" => Some(TargetKind::Scripts),
        "bootstrap" | "runtime" => Some(TargetKind::Bootstrap),
        "direct" | "directmanaged" | "direct_managed" | "direct-managed" => {
            Some(TargetKind::DirectManaged)
        }
        _ => None,
    };
}

/// A document whose opening lines declare installation instructions is a
/// readme even when its name does not say so (`informations.txt`, mangled or
/// non-Latin names). The probe reads at most this much of a document.
const README_PROBE_MAX_BYTES: usize = 64 * 1024;
/// How many unnamed documents may be probed when reads are in-process zip
/// reads, and when each read costs an external 7-Zip extraction.
const README_PROBE_LIMIT: usize = 512;
const README_PROBE_LIMIT_ARCHIVE: usize = 12;

fn classify_entries(report: &mut PackageReport)
{
    let mut roots: BTreeMap<String, InstallCandidate> = BTreeMap::new();
    let mut state = EntryClassificationState::default();
    // Placement overrides that are adapter-specific: scripts/ () for GTA IV/V and
    // Mods/ trees for Saints Row.
    let adapter = discover_install_at(&report.game_root).map(|install| install.adapter);

    let mut probes_left = if is_package_reads_in_process(&report.package)
    {
        README_PROBE_LIMIT
    }
    else
    {
        README_PROBE_LIMIT_ARCHIVE
    };
    let mut promoted_readmes: Vec<String> = Vec::new();
    for entry in &report.entries
    {
        if should_probe_document(entry, &mut probes_left)
            && is_document_declaring_installation(&report.package, &entry.path)
        {
            promoted_readmes.push(entry.path.clone());
        }
        classify_package_entry(entry, &mut roots, &mut state, adapter);
    }
    // Instruction documents found by content go first: they are the documents
    // that say how to install, and the readme sample below is bounded.
    let mut readmes = promoted_readmes;
    for path in state.readmes
    {
        if !readmes.contains(&path)
        {
            readmes.push(path);
        }
    }
    state.readmes = readmes;
    mark_loader_distribution(&mut roots, &report.entries, adapter);
    mark_plugin_config_siblings(&mut roots, &report.entries);
    mark_named_option_folders(&report.entries, &mut state);
    mark_variant_option_groups(&report.entries, &mut state);
    mark_replace_only_delivery_hint(&report.entries, adapter, &mut state);
    split_translation_container_candidates(&report.entries, &mut roots, &mut state);
    let variant_tokens = adapter
        .map(GameAdapterId::variant_folder_tokens)
        .unwrap_or(&[]);
    mark_edition_option_families(&report.entries, variant_tokens, &mut state);
    mark_shared_payload_options(&roots, variant_tokens, &mut state);
    mark_identical_payload_siblings(&report.entries, adapter, &mut state);
    release_own_architecture_build(adapter, &mut state);
    let preset_choices = crate::planning::graphics_overlay::mark_graphics_overlay_root_files(&report.entries, &mut roots);
    state.option_roots.extend(preset_choices);

    report.readmes = state.readmes;
    report.component_paths = state.component_paths;
    report.context_hints = state.context_hints;
    report.risks = state.risks;
    report.install_candidates = roots.into_values().collect();
    report.option_groups = state.option_roots.into_iter().collect();
}

fn should_probe_document(entry: &PackageEntry, probes_left: &mut usize) -> bool
{
    let probe_budget_available = !entry.is_dir
        && *probes_left > 0
        && entry.size <= README_PROBE_MAX_BYTES as u64;
    if !probe_budget_available
    {
        return false;
    }
    let name = file_name(&entry.path.to_ascii_lowercase()).to_string();
    // Probe only text documents that carry no readme keyword: a readme is
    // already collected, and license prose is never installation guidance.
    let probeable_document = !is_readme_name(&name)
        && is_text_document_name(&name)
        && !is_legal_document_name(&name);
    if !probeable_document
    {
        return false;
    }
    *probes_left -= 1;
    return true;
}

fn is_document_declaring_installation(package: &Path, path: &str) -> bool
{
    let Ok(Some(head)) = read_package_text_file(package, path, README_PROBE_MAX_BYTES) else {
        return false;
    };
    let lower = head.to_ascii_lowercase();
    return lower.contains("installation")
        || lower.contains("how to install")
        || lower.contains("instructions");
}

/// Option folders named by their own path, including folders implied only by a
/// file's path: a zip need not store directory entries, so name-based option
/// detection must not depend on how the archive was written.
fn mark_named_option_folders(entries: &[PackageEntry], state: &mut EntryClassificationState)
{
    for path in package_folder_paths(entries)
    {
        if is_documentation_path(&path) || is_uninstall_path(&path)
        {
            continue;
        }
        if let Some(option) = detect_option_group(&path)
        {
            state.option_roots.insert(option);
        }
    }
}

/// Real packages ship the same payload several ways: resolution folders
/// (`720p`, `1080p +`), texture sizes (`2K` / `4K`) or alternative runtimes
/// (`AsiVersion` / `WrapperVersion`). Installing every sibling copies the same
/// files onto themselves and the last one wins silently. Sibling folders whose
/// names differ only by a variant marker are one choice, so each becomes an
/// option group: skipped unless explicitly included.
fn mark_variant_option_groups(entries: &[PackageEntry], state: &mut EntryClassificationState)
{
    // Work from every folder, not only detected candidates: an alternative can
    // consist of files no detector recognises and still be the other half of a
    // choice. Siblings are compared under their shared parent, so a choice
    // nested below a wrapper folder (`Mod/Add-on` beside `Mod/Replace`) is
    // found too.
    let mut families: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for entry in entries
    {
        // Reference trees (old versions, backups, examples) are not choices.
        if is_documentation_path(&entry.path)
        {
            continue;
        }
        let parts: Vec<&str> = entry
            .path
            .split('/')
            .filter(|part| !part.is_empty())
            .collect();
        let folder_count = if entry.is_dir {
            parts.len()
        } else {
            parts.len().saturating_sub(1)
        };
        for index in 0..folder_count
        {
            let folder = parts[index];
            let key = variant_family_key(folder);
            let parent = parts[..index].join("/");
            let full = if parent.is_empty()
            {
                folder.to_string()
            }
            else
            {
                format!("{parent}/{folder}")
            };
            // A parenthesized variant ("(low textures)") is an alternative to
            // the payload beside it even when no same-family sibling exists;
            // installing it silently would overwrite the chosen quality.
            if key.is_some() && is_parenthesized_name(folder)
            {
                state.option_roots.insert(full.clone());
                state.context_hints.insert(
                    "a parenthesized variant folder is a selectable option".to_string(),
                );
            }
            let Some(key) = key else {
                continue;
            };
            families
                .entry((parent, key))
                .or_default()
                .insert(full);
        }
    }
    for folders in families.values()
    {
        if folders.len() < MIN_FOLDERS
        {
            continue;
        }
        state.option_roots.extend(folders.iter().cloned());
        state.context_hints.insert(
            "mutually exclusive variant folders detected; include one with --include or the profile option list".to_string(),
        );
    }
}

/// GTA V vehicle packages ship replacement content, add-on content, or both.
/// When only replacement folders exist, say so: the manager installs them as
/// replacements, and add-on delivery needs the author's add-on pack or an
/// OpenIV-built `dlc.rpf` — conversion is not something a copy can do.
fn mark_replace_only_delivery_hint(
    entries: &[PackageEntry],
    adapter: Option<GameAdapterId>,
    state: &mut EntryClassificationState,
)
{
    let addon_dlc = adapter
        .map(|adapter| adapter.has_add_on_delivery_support())
        .unwrap_or(false);
    if !addon_dlc
    {
        return;
    }
    let mut families: BTreeMap<String, (bool, bool)> = BTreeMap::new();
    for path in package_folder_paths(entries)
    {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let Some(name) = parts.last() else {
            continue;
        };
        let tokens: Vec<String> = name
            .to_ascii_lowercase()
            .split(|character: char| !character.is_ascii_alphanumeric())
            .filter(|token| !token.is_empty())
            .map(str::to_string)
            .collect();
        let is_replace = tokens.iter().any(|token| matches!(token.as_str(), "replace" | "replacement"));
        let is_addon = tokens.iter().any(|token| token == "addon")
            || tokens.windows(TOKEN_PAIR).any(|pair| pair == ["add", "on"]);
        if !is_replace && !is_addon
        {
            continue;
        }
        let parent = parts[..parts.len() - 1].join("/");
        let family = families.entry(parent).or_default();
        family.0 = family.0 || is_replace;
        family.1 = family.1 || is_addon;
    }
    if families.values().any(|(replace, addon)| *replace && !*addon)
    {
        state.context_hints.insert(
            "replace-only vehicle content: installed as a replacement; add-on delivery needs the author's add-on pack or an OpenIV-built dlc.rpf (not converted automatically)".to_string(),
        );
    }
}

/// Adapter edition folders (`IV/` beside `EFLC/`) are one delivery choice when
/// a package offers them inside an explicit option tree. The choice is the
/// edition folder itself; episode trees inside it (`TLAD/`, `TBoGT/`) stay
/// cumulative parts of that edition, so they are never split into options.
fn mark_edition_option_families(
    entries: &[PackageEntry],
    variant_tokens: &[&str],
    state: &mut EntryClassificationState,
)
{
    let mut families: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in package_folder_paths(entries)
    {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let Some(name) = parts.last() else {
            continue;
        };
        if !variant_tokens
            .iter()
            .any(|token| token.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let ancestors = &parts[..parts.len().saturating_sub(1)];
        // An episode tree inside an edition is cumulative, not a choice.
        if ancestors
            .last()
            .is_some_and(|parent| {
                variant_tokens
                    .iter()
                    .any(|token| token.eq_ignore_ascii_case(parent))
            })
        {
            continue;
        }
        if !ancestors.iter().any(|segment| is_option_like_segment(segment))
        {
            continue;
        }
        families
            .entry(ancestors.join("/"))
            .or_default()
            .insert(path);
    }
    let mut families_found = false;
    for folders in families.values()
    {
        if folders.len() < MIN_FOLDERS
        {
            continue;
        }
        families_found = true;
        state.option_roots.extend(folders.iter().cloned());
    }
    if families_found
    {
        state.context_hints.insert(
            "edition folders (IV/EFLC) are one choice; episode trees inside an edition stay cumulative"
                .to_string(),
        );
    }
}

fn is_option_like_segment(segment: &str) -> bool
{
    let lower = segment.to_ascii_lowercase();
    return lower.contains("option") || is_conditional_folder_name(&lower);
}

/// Payload folders with the same file names are complete alternatives: each
/// becomes an option group, skipped until included. A strict-subset sibling is
/// an overlay (a bonus/upscaled copy) unless its name marks an edition or
/// version. Adapter game-variant folders (`IV/`, `EFLC/`, `TBoGT/`) are
/// cumulative parts of one install, never a choice.

fn mark_shared_payload_options(
    roots: &BTreeMap<String, InstallCandidate>,
    variant_tokens: &[&str],
    state: &mut EntryClassificationState,
)
{
    let mut owners: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut names_by_source: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for candidate in roots.values()
    {
        let source = option_family_root(candidate.source_root.trim_matches('/'));
        if source == "."
        {
            continue;
        }
        // Episode/variant trees are cumulative parts of one install, so a
        // payload inside one is never the alternative to another. The token
        // can be any path segment (`update/TBoGT/common` beside
        // `update/common`), not only the first.
        let has_variant_segment = source.split('/').any(|segment| {
            variant_tokens
                .iter()
                .any(|token| token.eq_ignore_ascii_case(segment))
        });
        // A conditional add-on is optional on its own; it must not turn the
        // main payload into the "other" alternative.
        let has_conditional_segment = source
            .split('/')
            .any(is_conditional_folder_name);
        if has_variant_segment || has_conditional_segment
        {
            continue;
        }
        let source = source.as_str();
        let source_names = names_by_source.entry(source.to_string()).or_default();
        // The alternative is the whole payload root, which can be nested
        // (`Default/Nipple 1/Bush` beside `Default/Nipple 1/Trimmed`): use the
        // candidate source, not only its first folder.
        for file in &candidate.file_paths
        {
            let Some(name) = file.rsplit('/').next() else {
                continue;
            };
            let name = name.to_ascii_lowercase();
            if name.is_empty()
            {
                continue;
            }
            source_names.insert(name.clone());
            owners.entry(name).or_default().insert(source.to_string());
        }
    }
    let mut alternatives: BTreeSet<String> = BTreeSet::new();
    for tops in owners.values()
    {
        // A candidate whose names are a strict subset of another's is an
        // overlay of the same files (a bonus or upscaled copy), not a different
        // complete choice; dropping it keeps the main payload a root.
        let effective: Vec<&String> = tops
            .iter()
            .filter(|source| !is_overlay_source(source, tops, &names_by_source))
            .collect();
        if effective.len() < MIN_EFFECTIVE
        {
            continue;
        }
        alternatives.extend(effective.into_iter().cloned());
    }
    if alternatives.is_empty()
    {
        return;
    }
    for folder in alternatives
    {
        state.option_roots.insert(folder);
    }
    state.context_hints.insert(
        "folders ship the same file names; treated as alternatives — include one".to_string(),
    );
}

/// Whether a candidate's file names are a strict subset of another candidate's
/// in the same shared-name family: an overlay of the same files rather than a
/// different complete choice.
fn is_overlay_source(
    source: &str,
    tops: &BTreeSet<String>,
    names_by_source: &BTreeMap<String, BTreeSet<String>>,
) -> bool
{
    // A reduced edition ships fewer files on purpose: a complete alternative,
    // not an overlay. A subset named Bonus/Patch/Upscaled has no marker.
    let reduced_edition = matches!(
        variant_family_key(&file_name(source).to_ascii_lowercase()).as_deref(),
        Some("kind:edition" | "kind:version" | "kind:variant" | "kind:alternative")
    );
    if reduced_edition
    {
        return false;
    }
    let Some(names) = names_by_source.get(source) else {
        return false;
    };
    return tops.iter().any(|other| {
        if other == source
        {
            return false;
        }
        let Some(other_names) = names_by_source.get(other) else {
            return false;
        };
        names.is_subset(other_names) && names.len() < other_names.len()
    });
}

fn classify_package_entry(
    entry: &PackageEntry,
    roots: &mut BTreeMap<String, InstallCandidate>,
    state: &mut EntryClassificationState,
    adapter: Option<GameAdapterId>,
)
{
    let path = normalize_path(&entry.path);
    let lower = path.to_ascii_lowercase();
    let name = file_name(&lower);

    if !entry.is_dir && is_readme_name(name)
    {
        let readme_path = entry.path.clone();
        state.readmes.push(readme_path);
    }

    classify_component(&lower, &mut state.component_paths);
    classify_context(&lower, &mut state.context_hints);
    classify_risk(&lower, &mut state.risks);
    classify_install_candidate(
        CandidateView {
            entry,
            path: &path,
            adapter,
        },
        roots,
        state,
    );
}

/// One entry being classified, with the adapter context.
struct CandidateView<'a>
{
    entry: &'a PackageEntry,
    path: &'a str,
    adapter: Option<GameAdapterId>,
}

fn classify_install_candidate(
    candidate: CandidateView<'_>,
    roots: &mut BTreeMap<String, InstallCandidate>,
    state: &mut EntryClassificationState,
)
{
    let CandidateView {
        entry,
        path,
        adapter,
    } = candidate;
    // Example/template/docs folders carry reference material, not payload; a
    // readme root or detector must not install them.
    if is_documentation_path(path)
    {
        return;
    }
    // Uninstall content restores the game's originals; installing it would undo
    // the mod. It is reported as a removal step, never planned as a root.
    if is_uninstall_path(path)
    {
        return;
    }
    if entry.is_dir
    {
        if let Some(option) = detect_option_group(path)
        {
            state.option_roots.insert(option);
        }
        return;
    }

    let gta_scripts = adapter
        .map(|adapter| adapter.has_scripts_folder())
        .unwrap_or(false);
    // One scripts root, regardless of file type, so the whole folder lands in
    // scripts/ instead of being classified as ModLoader content; under a
    // release wrapper folder too.
    if gta_scripts && let Some(source_root) = scripts_source_root(path)
    {
        let mut component_paths = BTreeSet::new();
        component_paths.insert(Component::Scripts);
        let mut notes = BTreeSet::new();
        notes.insert("GTA scripts load from the scripts/ folder".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root,
                target_strategy: "scripts folder".to_string(),
                file_count: 1,
                total_bytes: entry.size,
                component_paths,
                notes,
                file_paths: vec![path.to_string()],
            },
        );
        return;
    }
    let saints_row = adapter
        .map(|adapter| adapter.is_mods_folder_mod_root())
        .unwrap_or(false);
    // SR2's Juiced patch loads each Mods/<mod> as one mod; keep that root so
    // a package's Mods tree is preserved, under a release wrapper folder too.
    if saints_row && let Some(source_root) = mods_source_root(path)
    {
        let mut notes = BTreeSet::new();
        notes.insert("Saints Row mods load from Mods/<mod>".to_string());
        merge_install_candidate(
            roots,
            InstallCandidate {
                source_root,
                target_strategy: "mods folder".to_string(),
                file_count: 1,
                total_bytes: entry.size,
                component_paths: BTreeSet::new(),
                notes,
                file_paths: vec![path.to_string()],
            },
        );
        return;
    }

    if let Some(candidate) = detect_install_candidate(path, entry.size, adapter)
    {
        merge_install_candidate(roots, candidate);
    }
}

/// `[<wrapper>/]scripts` for a path inside a GTA IV/V `scripts/` folder, in
/// the package's own spelling, or `None` outside one. Only a top-level
/// `scripts/` was recognised, so a release wrapping the folder fell to the
/// wrapper fallback and installed as `<game>/<wrapper>/`, where no script hook
/// loads it. The root was also always spelled `scripts`, which names no files
/// of a package whose folder is `Scripts/`.
fn scripts_source_root(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let scripts = parts.iter().position(|part| part.eq_ignore_ascii_case("scripts"))?;
    return Some(parts[..=scripts].join("/"));
}

/// `[<wrapper>/]Mods/<mod>` for a path inside a Saints Row `Mods/` tree,
/// preserving case, or `None` outside one. Release archives often wrap their
/// tree in a folder named after the release; only a top-level `Mods/` was
/// recognised, so a wrapped mod was planned as loose files in the game folder
/// (SR3) or not at all (SR2).
fn mods_source_root(path: &str) -> Option<String>
{
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let mods = parts.iter().position(|part| part.eq_ignore_ascii_case("mods"))?;
    let end = (mods + MIN_PATH_PARTS).min(parts.len());
    return Some(parts[..end].join("/"));
}

/// A plugin's own config shares its file stem (`SkyGfx.asi` beside
/// `skygfx.ini`, `ZolikaPatch.asi` beside `ZolikaPatch.ini`). Such a file must
/// follow the plugin; left uncovered it became a `manual placement` entry even
/// though the plugin already has a placement rule. The stem match is generic
/// and adapter-neutral.
fn mark_plugin_config_siblings(
    roots: &mut BTreeMap<String, InstallCandidate>,
    entries: &[PackageEntry],
)
{
    let mut plugin_stems: BTreeSet<String> = BTreeSet::new();
    let mut covered: BTreeSet<String> = BTreeSet::new();
    for candidate in roots.values()
    {
        for file in &candidate.file_paths
        {
            let path = normalize_path(file).to_ascii_lowercase();
            covered.insert(path.clone());
            let name = path.rsplit('/').next().unwrap_or(&path);
            if let Some(stem) = plugin_stem(name)
            {
                plugin_stems.insert(stem.to_string());
            }
        }
    }
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let lower = path.to_ascii_lowercase();
        let name = lower.rsplit('/').next().unwrap_or(&lower);
        let Some(stem) = plugin_config_stem(name) else {
            continue;
        };
        let has_cleo_sibling = has_cleo_script_beside(entries, &lower, None);
        if covered.contains(&lower)
        {
            // A coarse folder candidate can own a config that belongs beside a
            // CLEO script or its own plugin elsewhere; move it out of the
            // coarse root, which would otherwise install around it.
            let belongs_elsewhere = has_cleo_sibling || has_plugin_beside(entries, &lower, stem);
            if !belongs_elsewhere || !try_detach_config_from_coarse(roots, &lower, entry.size)
            {
                continue;
            }
        }
        let stem = matching_plugin_stem(&plugin_stems, stem);
        if stem.is_none() && !has_cleo_sibling
        {
            continue;
        }
        // A stem shared with a CLEO script (not only an ASI/DLL) means the
        // config is that script's: `Enhance ParticleTXD.ini` beside
        // `Enhance ParticleTXD (Junior_Djjr).cs` is read by the script from
        // `CLEO/`, so it follows CLEO rather than the ASI placement rule.
        let cleo_config = match &stem
        {
            Some(stem) => has_cleo_script_beside(entries, &lower, Some(stem)),
            None => has_cleo_sibling,
        };
        // An option variant often mirrors the game tree
        // ("(settings)/2- Medium/CLEO/Urbanize/Urbanize.ini"). Copying the
        // leaf's parent drops the mirror path, so copy the variant root that
        // contains the tree instead; the game-tree folders keep their names.
        let mirror = game_tree_mirror(&path);
        let source_root = match &mirror
        {
            Some(mirror) => mirror.source.clone(),
            None if path.contains('/') =>
            {
                path.rsplit_once('/')
                    .map(|(parent, _)| parent)
                    .unwrap_or(&path)
                    .to_string()
            }
            None => path.clone(),
        };
        let mut component_paths = BTreeSet::new();
        match &mirror
        {
            Some(mirror) =>
            {
                component_paths.extend(mirror.component);
            }
            None if !cleo_config =>
            {
                component_paths.insert(Component::Asi);
            }
            None =>
            {
                component_paths.insert(Component::Cleo);
            }
        }
        let mut notes = BTreeSet::new();
        if cleo_config
        {
            notes.insert("CLEO config stays beside its script".to_string());
        }
        else if let Some(stem) = &stem
        {
            notes.insert(format!("Config follows its matching plugin `{stem}`"));
        }
        merge_install_candidate(
            roots,
            InstallCandidate {
                target_strategy: matching_candidate_strategy(roots, &source_root).unwrap_or_else(
                    || mirror.as_ref().map(|mirror| mirror.strategy.clone()).unwrap_or_else(
                        || {
                            if cleo_config
                            {
                                "CLEO or game root".to_string()
                            }
                            else
                            {
                                "same target as plugin".to_string()
                            }
                        },
                    ),
                ),
                source_root,
                file_count: 1,
                total_bytes: entry.size,
                component_paths,
                notes,
                file_paths: vec![path.clone()],
            },
        );
    }
}

/// Whether a CLEO script in this config's folder shares the given stem (or
/// any CLEO script when `stem` is None).
fn has_cleo_script_beside(entries: &[PackageEntry], file_lower: &str, stem: Option<&str>) -> bool
{
    return has_file_beside(entries, file_lower, |name| {
        has_cleo_script_extension(name) && stem.is_none_or(|stem| plugin_stem(name) == Some(stem))
    });
}

/// Whether the config's own plugin (an ASI, DLL or CLEO script sharing its
/// file stem) sits in the same folder.
fn has_plugin_beside(entries: &[PackageEntry], file_lower: &str, stem: &str) -> bool
{
    return has_file_beside(entries, file_lower, |name| plugin_stem(name) == Some(stem));
}

/// Remove a config file from a coarse folder candidate so it can be placed
/// beside its CLEO script or plugin. Returns false when no coarse root owns
/// it or it already sits under its own parent.
fn try_detach_config_from_coarse(
    roots: &mut BTreeMap<String, InstallCandidate>,
    file_lower: &str,
    size: u64,
) -> bool
{
    let Some((parent, _)) = file_lower.rsplit_once('/') else
    {
        return false;
    };
    let mut emptied: Option<String> = None;
    let mut detached = false;
    for (key, candidate) in roots.iter_mut()
    {
        let owns = candidate
            .file_paths
            .iter()
            .any(|file| normalize_path(file).to_ascii_lowercase() == file_lower);
        if !owns || candidate.source_root.eq_ignore_ascii_case(parent)
        {
            continue;
        }
        candidate
            .file_paths
            .retain(|file| normalize_path(file).to_ascii_lowercase() != file_lower);
        candidate.file_count = candidate.file_count.saturating_sub(1);
        candidate.total_bytes = candidate.total_bytes.saturating_sub(size);
        if candidate.file_paths.is_empty()
        {
            emptied = Some(key.clone());
        }
        detached = true;
        break;
    }
    // A candidate the config was the only file of has nothing left to
    // install; kept, the planner split it around the plugin's root into the
    // loose files beside it, and a readme installed as a ModLoader mod.
    if let Some(key) = emptied
    {
        roots.remove(&key);
    }
    return detached;
}

/// The destination strategy an existing candidate already uses for a source
/// folder. A config discovered later in that folder joins the folder's plan
/// instead of creating a second root that the planner then has to absorb.
fn matching_candidate_strategy(
    roots: &BTreeMap<String, InstallCandidate>,
    source: &str,
) -> Option<String>
{
    return roots
        .values()
        .find(|candidate| candidate.source_root == source)
        .map(|candidate| candidate.target_strategy.clone());
}

/// A package that ships the Mod Loader runtime itself (`modloader.asi` beside
/// `modloader/.data`) is a runtime distribution, not a mod: the tree holds the
/// loader's own plugins and config templates, read from the game's `modloader/`
/// folder. A package sandbox would put them where the loader never looks.
fn mark_loader_distribution(
    roots: &mut BTreeMap<String, InstallCandidate>,
    entries: &[PackageEntry],
    adapter: Option<GameAdapterId>,
)
{
    let is_loader_file = |entry: &PackageEntry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return !entry.is_dir && path.starts_with("modloader/");
    };
    let has_asi = entries.iter().any(|entry| {
        return !entry.is_dir && normalize_path(&entry.path).eq_ignore_ascii_case("modloader.asi");
    });
    // A pack that bundles the loader beside its own `modloader/<mod>` content
    // still sandboxes that content; only a pure runtime tree is global. A file
    // loose in `modloader/` (its `modloader.ini`, a log) is the loader's own:
    // ModLoader loads mods only from folders there.
    let runtime_only = entries.iter().all(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        let Some(rest) = path.strip_prefix("modloader/") else {
            return true;
        };
        return match rest.split_once('/')
        {
            Some((child, _)) => matches!(child, ".data" | ".profiles"),
            None => !entry.is_dir || matches!(rest, ".data" | ".profiles"),
        };
    });
    let is_distribution = adapter == Some(GameAdapterId::GtaSa) && has_asi && runtime_only;
    if !is_distribution
    {
        return;
    }
    roots.retain(|_, candidate| {
        let source = normalize_path(&candidate.source_root).to_ascii_lowercase();
        return source != "modloader" && !source.starts_with("modloader/");
    });
    let files: Vec<&PackageEntry> = entries.iter().filter(|entry| is_loader_file(entry)).collect();
    merge_install_candidate(
        roots,
        InstallCandidate {
            source_root: "modloader".to_string(),
            target_strategy: "loader root".to_string(),
            file_count: files.len(),
            total_bytes: files.iter().map(|entry| entry.size).sum(),
            component_paths: BTreeSet::from([Component::ModLoader]),
            notes: BTreeSet::from([
                "Mod Loader's own global tree; the loader reads it from `modloader/`".to_string(),
            ]),
            file_paths: files.iter().map(|entry| normalize_path(&entry.path)).collect(),
        },
    );
}

fn merge_install_candidate(
    roots: &mut BTreeMap<String, InstallCandidate>,
    candidate: InstallCandidate,
)
{
    // Keyed by source *and* destination: two detectors can classify different
    // files inside one folder toward different places (a CLEO script beside
    // CLEO text, an ASI beside its root-level config). Collapsing those by
    // source alone loses the finer destination and strands files in the wrong
    // root.
    let key = format!("{}\u{1f}{}", candidate.source_root, candidate.target_strategy);
    roots
        .entry(key)
        .and_modify(|existing| {
            existing.file_count += candidate.file_count;
            existing.total_bytes += candidate.total_bytes;
            let component_paths = candidate.component_paths.clone();
            existing.component_paths.extend(component_paths);
            let notes = candidate.notes.clone();
            existing.notes.extend(notes);
            existing.file_paths.extend(candidate.file_paths.iter().cloned());
        })
        .or_insert(candidate);
}

/// Whether a file in the same folder as `file_lower` has a matching name.
fn has_file_beside(entries: &[PackageEntry], file_lower: &str, matches: impl Fn(&str) -> bool) -> bool
{
    let Some((folder, _)) = file_lower.rsplit_once('/') else
    {
        return false;
    };
    return entries.iter().filter(|entry| !entry.is_dir).any(|entry| {
        let path = normalize_path(&entry.path).to_ascii_lowercase();
        return path.rsplit_once('/').is_some_and(|(other, name)| other == folder && matches(name));
    });
}

/// Strip quotes and punctuation from a word's edges so a quoted folder name
/// still matches: readmes write `"models"`, `'models'`, `(models)` and, in a
/// file decoded from a legacy codepage, `�models�`. Dots, dashes and
/// underscores stay: they are part of folder names such as `-Main` or
/// `v1.0.2`.
fn trim_name_edges(part: &str) -> &str
{
    return part.trim_matches(|character: char| {
        !(character.is_alphanumeric() || character == '_' || character == '-' || character == '.')
    });
}

/// Of builds offered side by side for each architecture (`x86/` beside
/// `x64/`), only the one the game's executable runs is no choice: it installs,
/// and the other stays offered. Whatever rule made them choices (variant names,
/// shared file names), installing neither left the mod installing nothing.
fn release_own_architecture_build(adapter: Option<GameAdapterId>, state: &mut EntryClassificationState)
{
    let Some(adapter) = adapter else {
        return;
    };
    let wanted_64_bit = adapter.is_64_bit_game();
    let mut released = Vec::new();
    for option in &state.option_roots
    {
        if folder_build_bitness(option) != Some(wanted_64_bit)
        {
            continue;
        }
        let parent = option.rsplit_once('/').map_or("", |(parent, _name)| parent);
        let siblings = state.option_roots.iter().filter(|other| {
            let other_parent = other.rsplit_once('/').map_or("", |(parent, _name)| parent);
            return other_parent == parent && *other != option;
        });
        let mut other_builds = siblings.map(|other| folder_build_bitness(other));
        let paired = other_builds.clone().any(|bitness| bitness == Some(!wanted_64_bit));
        let alone = !other_builds.any(|bitness| bitness == Some(wanted_64_bit));
        if paired && alone
        {
            released.push(option.clone());
        }
    }
    if released.is_empty()
    {
        return;
    }
    for option in &released
    {
        state.option_roots.remove(option);
    }
    let width = if wanted_64_bit { "64" } else { "32" };
    state.context_hints.insert(format!(
        "the {width}-bit build matches the game's executable and installs; the other build stays an option"
    ));
}

/// Whether a folder's name marks a 64-bit build (`x64`, `Win64`, `64 bit`) or
/// a 32-bit one (`x86`, `Win32`, `32-bit`); `None` when it marks neither.
fn folder_build_bitness(folder: &str) -> Option<bool>
{
    let name = folder.rsplit('/').next().unwrap_or(folder).to_ascii_lowercase();
    let tokens: Vec<&str> = name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    let says = |markers: &[&str], width: &str| {
        let marked = tokens.iter().any(|token| markers.contains(token));
        let spelled = tokens.windows(BITNESS_WORDS).any(|pair| pair == [width, "bit"]);
        return marked || spelled;
    };
    let is_64 = says(&["x64", "win64", "amd64"], "64");
    let is_32 = says(&["x86", "x32", "win32"], "32");
    if is_64 == is_32
    {
        return None;
    }
    return Some(is_64);
}

/// `64 bit`: a width followed by the word "bit".
const BITNESS_WORDS: usize = 2;

/// Sibling folders holding the same payload, file for file (`Chrome/wheels.dff`
/// beside `Black/wheels.dff`), are versions of one thing whatever their names.
/// San Andreas loads mod files by name (`ModLoader`, CLEO), so installed together
/// both copies load and which one the game shows is chance: each becomes an
/// option group, skipped until included. Documentation, uninstall trees and
/// data files `ModLoader` merges are no payload, and a conditional add-on stays
/// optional on its own. Other games tell content apart by folder too (two GTA V
/// `dlcpacks/<name>/dlc.rpf` are two add-ons), so the rule is San Andreas's.
fn mark_identical_payload_siblings(
    entries: &[PackageEntry],
    adapter: Option<GameAdapterId>,
    state: &mut EntryClassificationState,
)
{
    if adapter != Some(GameAdapterId::GtaSa)
    {
        return;
    }
    // Each folder's payload, relative to the folder.
    let mut payloads: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        if !is_name_matched_payload(&path)
        {
            continue;
        }
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        for depth in 1..parts.len()
        {
            let (Some(folder), Some(rest)) = (parts.get(..depth), parts.get(depth..)) else {
                continue;
            };
            let relative = rest.join("/").to_ascii_lowercase();
            payloads.entry(folder.join("/")).or_default().insert(relative);
        }
    }
    let mut versions: BTreeMap<(String, BTreeSet<String>), Vec<String>> = BTreeMap::new();
    for (folder, payload) in payloads
    {
        let (parent, name) = folder.rsplit_once('/').unwrap_or(("", folder.as_str()));
        if is_conditional_folder_name(&name.to_ascii_lowercase())
        {
            continue;
        }
        versions.entry((parent.to_string(), payload)).or_default().push(folder.clone());
    }
    // Folders another rule already offers as a choice keep that rule's hint.
    let alternatives: Vec<String> = versions
        .into_values()
        .filter(|folders| folders.len() >= MIN_EFFECTIVE)
        .flatten()
        .filter(|folder| !state.option_roots.contains(folder))
        .collect();
    if alternatives.is_empty()
    {
        return;
    }
    state.option_roots.extend(alternatives);
    state.context_hints.insert(
        "sibling folders hold the same files; they are versions of one mod — include one".to_string(),
    );
}

/// Whether a package file is payload San Andreas loads by its name: not
/// documentation, not an uninstall tree, not a data file `ModLoader` merges.
fn is_name_matched_payload(path: &str) -> bool
{
    return !is_documentation_path(path)
        && !is_uninstall_path(path)
        && !crate::planning::is_mergeable_game_resource_file(path);
}

/// Whether the line holds `token` as whole words. A one-word token is one of
/// the line's words; a phrase (`infernus txd`, how `infernus.txd` reads once
/// punctuation is normalized) stands between spaces, and the line's own start
/// and end count as spaces: a phrase that began or ended the line was missed.
fn has_line_token(needle: LineNeedle<'_>) -> bool
{
    let line = needle.line;
    let token = needle.needle;
    return line
        .split_whitespace()
        .map(trim_name_edges)
        .any(|part| part == token)
        || format!(" {line} ").contains(&format!(" {token} "));
}

fn list_folder_entries_inner(
    root: &Path,
    dir: &Path,
    entries: &mut Vec<PackageEntry>,
) -> Result<(), AppError>
{
    for entry in fs::read_dir(dir)?
    {
        let entry = entry?;
        // Recording every entry is the loop's job; only a directory needs to be
        // descended into, and `entry.path()` gives that path without a binding.
        push_folder_entry(root, &entry, entries)?;
        let metadata = entry.metadata()?;
        if metadata.is_dir()
        {
            list_folder_entries_inner(root, &entry.path(), entries)?;
        }
    }
    return Ok(());
}

fn push_folder_entry(
    root: &Path,
    entry: &fs::DirEntry,
    entries: &mut Vec<PackageEntry>,
) -> Result<(), AppError>
{
    let path = entry.path();
    let metadata = entry.metadata()?;
    let package_entry = package_entry_from_folder(root, &path, &metadata);
    entries.push(package_entry);
    return Ok(());
}

fn package_entry_from_folder(root: &Path, path: &Path, metadata: &fs::Metadata) -> PackageEntry
{
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
    let size = if metadata.is_file() {
        metadata.len()
    } else {
        0
    };
    return PackageEntry {
        path: rel,
        size,
        is_dir: metadata.is_dir(),
    };
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
/// Fixture values: the analysis under judgment is what these name.
const SAMPLE_LEVELS: usize = 12;
const SAMPLE_TWO: usize = 2;
const SAMPLE_THREE: usize = 3;
    use super::{
        REVIEW_CONFIDENCE_ASSERTION, has_game_root_mention, has_readme_injectable_table,
        is_streaming_nodes,
    };
    use crate::prelude::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn main_qualified_folder_names_the_game_root()
    {
        assert!(has_game_root_mention(
            "put addonspawner asi and the addonspawner folder in the main gta v folder"
        ));
        assert!(has_game_root_mention(
            "copy the files into the main game directory"
        ));
        assert!(!has_game_root_mention(
            "put the replacement files in the main mods folder"
        ));
    }

    #[test]
    fn gta_iv_scripts_folder_is_one_scripts_root()
    {
        let root = test_root("gta_iv_scripts_root");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("the test fixture is created before this assertion reads it");
        let package = root.join("script-mod.zip");
        write_zip_package(
            &package,
            &[
                ("scripts/MyScript.net.dll", "dll"),
                ("scripts/MyScript.ini", "config"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let scripts = report
            .install_candidates
            .iter()
            .find(|candidate| candidate.source_root == "scripts")
            .expect("scripts root");
        assert!(scripts.component_paths.contains(&Component::Scripts));
        // No conflicting root: scripts/ must not also be classified as ModLoader
        // content, which would copy the folder into plugins/.
        assert!(!report
            .install_candidates
            .iter()
            .any(|candidate| candidate.source_root == "."));
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_with_table_rows_is_flagged_but_prose_is_not()
    {
        // A handling.cfg-style row has many numeric fields.
        let handling_row = "INFERNUS 1000.0 5000.0 2.0 0.0 0.3 -0.1 75 0.8 0.9 27.0 200.0";
        assert!(has_readme_injectable_table(handling_row));
        // Ordinary prose (and a couple of version numbers) is not flagged.
        let prose = "Install v1.2 into your game. Requires CLEO 4.3. Enjoy!";
        assert!(!has_readme_injectable_table(prose));
        // Comment lines are ignored.
        assert!(!has_readme_injectable_table("; 1 2 3 4 5 6 7 8 9 10"));
    }

    #[test]
    fn a_document_that_declares_installation_is_read_despite_its_name()
    {
        let root = test_root("probe_readme");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("docs.zip");
        write_zip_package(
            &package,
            &[
                (
                    "informations.txt",
                    "Informations\n\nYou need OpenIV to install these files.\n\nInstallation instructions are inside the location named folders.\n",
                ),
                ("config.txt", "speed=1\nvolume=2\n"),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report.readmes.iter().any(|path| path.ends_with("informations.txt")),
            "an install-instructions document is a readme: {:?}",
            report.readmes
        );
        assert!(
            !report.readmes.iter().any(|path| path.ends_with("config.txt")),
            "a plain config is not a readme: {:?}",
            report.readmes
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn license_text_is_never_read_as_installation_guidance()
    {
        let root = test_root("license_probe");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("license.zip");
        write_zip_package(
            &package,
            &[
                (
                    "license.txt",
                    "GNU GENERAL PUBLIC LICENSE\n\nThe Corresponding Source includes any Installation Information needed to install and execute modified versions. This is fundamentally incompatible with the aim of protecting users' freedom.\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            !report.readmes.iter().any(|path| path.ends_with("license.txt")),
            "license prose is not a readme even when it says installation: {:?}",
            report.readmes
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn requirement_lines_are_named_and_negations_are_ignored()
    {
        assert!(super::has_negated_requirement(
            "no additional mod like a map loader is needed"
        ));
        assert!(!super::has_negated_requirement(
            "you need openiv to install these files"
        ));
        let root = test_root("requirement_negation");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("readme.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "You need OpenIV to install these files.\nThe added props work like the default ones and no additional mod like a map loader is needed.\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let requires: Vec<&ReadmeInstruction> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Requires)
            .collect();
        let named: Vec<(&str, Option<&str>)> = requires
            .iter()
            .map(|instruction| (instruction.text.as_str(), instruction.target.as_deref()))
            .collect();
        assert!(
            requires
                .iter()
                .any(|instruction| instruction.text.contains("OpenIV")
                    && instruction.target.as_deref() == Some("OpenIV")),
            "the requirement names OpenIV: {named:?}"
        );
        assert!(
            !report
                .readme_instructions
                .iter()
                .any(|instruction| instruction.text.contains("no additional mod")),
            "a negated need is not an instruction"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    const WINDOW_PADDING: std::ops::Range<usize> = 70..90;
    const CYRILLIC_LETTERS: usize = 45;
    #[test]
    fn text_outside_ascii_before_needed_does_not_stop_a_readme_being_read()
    {
        // The negation check looks back a fixed number of bytes before
        // "needed". A character outside ASCII straddling that point (accented
        // text, Cyrillic, a symbol) made the slice cut through it, and reading
        // the readme panicked: the package could not be analysed or imported.
        for wide in ['\u{e9}', '\u{20ac}', '\u{1f600}']
        {
            for pad in WINDOW_PADDING
            {
                let line = format!("{wide}{}needed", "a".repeat(pad));
                assert!(!super::has_negated_requirement(&line), "{line}");
            }
        }
        // As an import reads it: a readme line in Cyrillic that needs a mod.
        let root = test_root("requirement_wide_window");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("readme.zip");
        let readme = format!("x {} needed\n", "\u{43c}".repeat(CYRILLIC_LETTERS));
        write_zip_package(&package, &[("readme.txt", readme.as_str()), ("CLEO/script.cs", "x")]);
        analyze_package(&package, &root).expect("the readme is read");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_choices_that_contain_main_payload_are_not_options()
    {
        let candidates = vec![
            "main files/patch 7/tbogt/common".to_string(),
            "main files/patch 7/tlad/pc".to_string(),
        ];
        assert!(super::is_candidate_ancestor("Main Files/Patch 7", &candidates));
        assert!(!super::is_candidate_ancestor("Optionals/Visual", &candidates));
        assert!(!super::is_candidate_ancestor(
            "Main Files/Patch 7/TBoGT/common",
            &candidates
        ));
    }

    #[test]
    fn prose_alternatives_beside_options_become_an_option_family()
    {
        let root = test_root("prose_options");
        fs::write(root.join("SaintsRowTheThird.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("prose-options.zip");
        write_zip_package(
            &package,
            &[
                (
                    "SR3_Female_Nude_V.2/Readme.txt",
                    "Navigate pubic hair options (Waxed or with Pubic hair) and move files into install folder aswell",
                ),
                ("SR3_Female_Nude_V.2/Pubic Hair/customize_player.asm_pc", "pubic"),
                ("SR3_Female_Nude_V.2/Waxed/customize_player.asm_pc", "waxed"),
                ("SR3_Female_Nude_V.2/Female Asian.str2_pc", "base"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .option_groups
                .iter()
                .any(|group| group.ends_with("Pubic Hair")),
            "the prose names Pubic Hair as a choice: {:?}",
            report.option_groups
        );
        assert!(
            report.option_groups.iter().any(|group| group.ends_with("Waxed")),
            "the prose names Waxed as a choice: {:?}",
            report.option_groups
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_saints_row_file_directly_under_mods_lands_in_mods()
    {
        // A loose file under a Saints Row `Mods/` tree took its own path as
        // its target, and a single-file root's target is the folder it goes
        // into, so it installed at `Mods/items.xtbl/items.xtbl`.
        let root = test_root("sr2_mods_file");
        fs::write(root.join("SR2_pc.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("items.zip");
        write_zip_package(&package, &[("Mods/items.xtbl", "<table/>")]);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let operation = plan
            .operations
            .iter()
            .find(|operation| operation.source_root == "Mods/items.xtbl")
            .expect("the file installs");
        assert_eq!(operation.target_root, root.join("Mods"), "the folder it goes into");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_gta_v_readme_naming_lennys_mod_loader_is_not_san_andreas_modloader()
    {
        // "Mod loader" in a readme meant San Andreas's ModLoader whatever the
        // game. GTA V has no ModLoader and maps that target to the game root,
        // so an LML vehicle went to the root instead of the lml tree.
        let root = test_root("gtav_lml");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("car.zip");
        write_zip_package(
            &package,
            &[
                ("ReadMe.txt", "Copy the MyCar folder into your lml folder (Lenny's Mod Loader)\n"),
                ("MyCar/install.xml", "<install/>"),
                ("MyCar/stream/car.yft", "yft"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| instruction.target.as_deref() != Some("modloader")),
            "no San Andreas ModLoader target on GTA V: {:?}",
            report
                .readme_instructions
                .iter()
                .map(|instruction| &instruction.target)
                .collect::<Vec<_>>()
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_absolute_readme_path_on_the_next_line_becomes_the_target()
    {
        let root = test_root("absolute_target");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("car.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Car/ReadMe.txt",
                    "copy miura folder to
x:/Grand Theft Auto V/update/x64/dlcpacks
",
                ),
                ("Car/miura/dlc.rpf", "dlc"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| matches!(instruction.action, ReadmeAction::Copy))
            .expect("the wrapped instruction is parsed");
        assert!(
            copy.source
                .as_deref()
                .is_some_and(|source| source.ends_with("miura")),
            "source is the named folder: {:?}",
            copy.source
        );
        assert_eq!(
            copy.target.as_deref(),
            Some("update/x64/dlcpacks/miura"),
            "the install-name alias and drive letter are stripped and the named folder kept"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_variant_readme_does_not_borrow_its_sibling_options_files()
    {
        let root = test_root("option_borrow");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("variants.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Mod/ReadMe.txt",
                    "There are two install options: Add-on or Replace.
",
                ),
                ("Mod/Add-on/x64/file.dat", "addon"),
                ("Mod/Add-on/ReadMe.txt", "Extract the x64 folder to the game root.
"),
                ("Mod/Replace/file.dat", "replace"),
                ("Mod/Replace/ReadMe.txt", "To install the car go to x64
"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .option_groups
                .iter()
                .any(|group| group.ends_with("Add-on"))
                && report
                    .option_groups
                    .iter()
                    .any(|group| group.ends_with("Replace")),
            "both variants are options: {:?}",
            report.option_groups
        );
        let replace_sources: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| {
                instruction.source_readme.ends_with("Replace/ReadMe.txt")
                    && matches!(instruction.action, ReadmeAction::Copy)
            })
            .filter_map(|instruction| instruction.source.as_deref())
            .collect();
        assert!(
            replace_sources.iter().all(|source| !source.contains("Add-on")),
            "a Replace readme must not claim the Add-on variant: {replace_sources:?}"
        );
        let addon_sources: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| {
                instruction.source_readme.ends_with("Add-on/ReadMe.txt")
                    && matches!(instruction.action, ReadmeAction::Copy)
            })
            .filter_map(|instruction| instruction.source.as_deref())
            .collect();
        assert!(
            addon_sources.iter().any(|source| source.contains("Add-on")),
            "an Add-on readme keeps its own folder: {addon_sources:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn instruction_documents_are_ordered_before_readme_named_samples()
    {
        let root = test_root("probe_readme_order");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("many.zip");
        let mut entries: Vec<(String, String)> = Vec::new();
        for index in 0..SAMPLE_LEVELS
        {
            entries.push((format!("docs/readme{index}.txt"), "hello".to_string()));
        }
        entries.push((
            "informations.txt".to_string(),
            "Installation: copy the files to the game folder.".to_string(),
        ));
        let borrowed: Vec<(&str, &str)> = entries
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str()))
            .collect();
        write_zip_package(&package, &borrowed);

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readmes
                .first()
                .is_some_and(|path| path.ends_with("informations.txt")),
            "the content-detected instructions lead the bounded sample: {:?}",
            report.readmes
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_named_download_file_does_not_borrow_a_package_folder()
    {
        let root = test_root("named_download_file");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("enb.zip");
        write_zip_package(
            &package,
            &[
                (
                    "ENB Files (READ or nothing will work!).txt",
                    "You'll need to download ENB's \"d3d9.dll\" file.\n\nInstallation:\n\n1. Open up the \"Wrapper version\" folder from the downloaded .zip file\n\n2. ONLY move \"d3d9.dll\" from the Wrapper version folder to your GTA IV main folder\n",
                ),
                ("Optionals/readme.ini", "x"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let move_instruction = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.contains("ONLY move"))
            .expect("the move line is read as an instruction");
        assert_eq!(move_instruction.action, ReadmeAction::Copy);
        assert_eq!(
            move_instruction.source, None,
            "a file named from a download must not borrow an unrelated package folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_incompatibility_list_becomes_readme_conflict_evidence()
    {
        let root = test_root("incompatible_mods");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("preset.zip");
        write_zip_package(
            &package,
            &[
                ("d3d9.dll", "dll"),
                (
                    "Incompatible Mods.txt",
                    "These mods are NOT compatible with this preset:\n-DXVK, DxWrapper\n-Latest FusionFix\n-Any other ENB preset\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let conflicts: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Conflict)
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            conflicts.iter().any(|text| text.contains("NOT compatible")),
            "the heading is conflict evidence: {conflicts:?}"
        );
        assert!(
            conflicts.iter().any(|text| text.contains("DXVK")),
            "list items inherit the paragraph's incompatibility: {conflicts:?}"
        );
        assert!(
            conflicts.iter().any(|text| text.contains("FusionFix")),
            "every list item is evidence: {conflicts:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_inherited_conflict_quotes_the_rule_not_just_the_label()
    {
        let root = test_root("inherited_conflict");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("options.zip");
        write_zip_package(
            &package,
            &[(
                "readme.txt",
                "Options\n* Nude Mod\nRemoves the pixelation effects so you can see naughty bits. Client side only\n## WARNING Incompatible with German version!\n",
            )],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let conflicts: Vec<&str> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.action == ReadmeAction::Conflict)
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            conflicts.iter().any(|text| text.contains("Nude Mod")
                && text.contains("Incompatible with German version")),
            "the inherited entry quotes the author's rule: {conflicts:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_that_rejects_modloader_places_the_payload_in_the_game_tree()
    {
        let root = test_root("modloader_veto");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("veto.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme (or die).txt",
                    "Extract the files to your GTA SA folder (not compatible with ModLoader installation).\n",
                ),
                ("FirstPerson.asi", "asi"),
                ("FirstPerson.ini", "ini"),
                ("data/fonts/fp_font.dat", "dat"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let strategies: Vec<&str> = report
            .install_candidates
            .iter()
            .map(|candidate| candidate.target_strategy.as_str())
            .collect();
        assert!(
            strategies.iter().all(|strategy| !strategy.contains("modloader")),
            "the readme veto removes every loader root: {strategies:?}"
        );
        let whole_package = report
            .install_candidates
            .iter()
            .find(|candidate| candidate.source_root == ".")
            .expect("the payload is one game-tree root");
        assert!(
            whole_package.component_paths.contains(&Component::Asi),
            "the absorbed ASI evidence is kept: {:?}",
            whole_package.component_paths
        );
        assert!(
            !report
                .install_candidates
                .iter()
                .any(|candidate| candidate.source_root == "FirstPerson.asi"),
            "a file already covered by the whole-package root is not planned twice"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn streaming_nodes_files_are_recognized()
    {
        assert!(is_streaming_nodes("modloader/x/nodes0.dat"));
        assert!(is_streaming_nodes("NODES63.DAT"));
        assert!(!is_streaming_nodes("nodes.dat"));
        assert!(!is_streaming_nodes("handling.cfg"));
    }

    #[test]
    fn readme_table_injection_becomes_a_package_risk()
    {
        let root = test_root("readme_injection_risk");
        let package = root.join("carpack.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Paste this handling line:\nINFERNUS 1000.0 5000.0 2.0 0.0 0.3 -0.1 75 0.8 0.9 27.0 200.0 10.0",
                ),
                ("infernus.dff", "model"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .risks
                .iter()
                .any(|r| r.contains("std.data scans .txt")),
            "risks: {:?}",
            report.risks
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_manifest_roots_are_parsed_and_preferred_over_heuristics()
    {
        let root = test_root("wrap_manifest");
        let package = root.join("explicit.wrap");
        write_zip_package(
            &package,
            &[
                (
                    "wrap.json",
                    r#"{
                        "install_roots": [
                            {
                                "source": "files/CLEO",
                                "target": "CLEO",
                                "kind": "cleo",
                                "notes": ["declared by manifest"]
                            }
                        ]
                    }"#,
                ),
                (
                    "README.txt",
                    "Copy the CLEO folder to your game root. Requires CLEO.",
                ),
                ("files/CLEO/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.manifest_roots.len(), 1);
        assert_eq!(report.readme_documents.len(), 1);
        assert!(report.readme_documents[0].text.contains("Requires CLEO"));
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "files/CLEO");
        assert_eq!(plan.operations[0].target_root, root.join("CLEO"));
        assert_eq!(plan.operations[0].notes, vec!["declared by manifest"]);
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_without_manifest_is_rejected()
    {
        let root = test_root("wrap_missing_manifest");
        let package = root.join("missing.wrap");
        write_zip_package(&package, &[("CLEO/gravityfix.cs", "script")]);

        let err = analyze_package_error(&package, &root).to_string();

        assert!(err.contains("must contain wrap.json"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_manifest_validation_reports_bad_roots()
    {
        let root = test_root("wrap_bad_manifest");
        let package = root.join("bad.wrap");
        write_zip_package(
            &package,
            &[(
                "wrap.json",
                r#"{
                    "install_roots": [
                        {
                            "source": "../outside",
                            "target": "CLEO",
                            "kind": "cleo"
                        }
                    ]
                }"#,
            )],
        );

        let err = analyze_package_error(&package, &root).to_string();

        assert!(err.contains("install_roots[0].source"));
        assert!(err.contains("relative package path"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrap_manifest_validation_requires_existing_source()
    {
        let root = test_root("wrap_missing_source");
        let package = root.join("missing-source.wrap");
        write_zip_package(
            &package,
            &[(
                "wrap.json",
                r#"{
                    "install_roots": [
                        {
                            "source": "files/CLEO",
                            "target": "CLEO",
                            "kind": "cleo"
                        }
                    ]
                }"#,
            )],
        );

        let err = analyze_package_error(&package, &root).to_string();

        assert!(err.contains("source does not exist"));
        assert!(err.contains("files/CLEO"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn messy_readme_copy_instruction_drives_plan_when_confident()
    {
        let root = test_root("readme_instruction");
        let package = root.join("messy.zip");
        write_zip_package(
            &package,
            &[
                (
                    "InstallEN.txt",
                    "Manual install:\n- Transfer the contents of the folder CLEO into your GTA SA directory.",
                ),
                ("CLEO/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        // Inject explicit thresholds so plan inclusion depends only on the code
        // under test, not on the developer's local config file.
        let plan = crate::planning::build::build_install_plan_with(
            &report,
            &options,
            crate::settings::ReadmeThresholds::default(),
        );

        assert_eq!(report.readme_instructions.len(), 1);
        assert_eq!(
            report.readme_instructions[0].source.as_deref(),
            Some("CLEO")
        );
        assert_eq!(
            report.readme_instructions[0].target.as_deref(),
            Some("CLEO")
        );
        assert!(report.readme_instructions[0].confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "CLEO");
        assert_eq!(plan.operations[0].target_root, root.join("CLEO"));
        assert!(plan.operations[0].notes[0].contains("readme evidence"));
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn vague_readme_instruction_does_not_override_heuristics()
    {
        let root = test_root("vague_readme_instruction");
        let package = root.join("vague.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Install the files as usual."),
                ("CLEO/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::planning::build::build_install_plan_with(
            &report,
            &options,
            crate::settings::ReadmeThresholds::default(),
        );

        assert_eq!(report.readme_instructions.len(), 1);
        assert!(report.readme_instructions[0].confidence < REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "CLEO");
        assert!(
            !plan.operations[0]
                .notes
                .iter()
                .any(|note| note.contains("readme evidence"))
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn generic_install_guidance_is_not_a_copy_instruction()
    {
        let root = test_root("readme_generic_guidance");
        let package = root.join("generic.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "How to install CLEO mods:\n\
                     The CLEO mods can be installed in the CLEO folder or inside modloader.",
                ),
                ("CLEO/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");

        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| instruction.action != ReadmeAction::Copy),
            "generic how-to prose must not become a placement instruction"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_steps_for_players_without_modloader_are_offered_in_every_readme_language()
    {
        // Portuguese, Spanish and Russian install steps are read, but "without
        // ModLoader" was known only in English. A readme with both methods had
        // its second one applied over the first, as English readmes once did:
        // the folder went into modloader/<mod>/gta3.img, the archive route for
        // players who do not use ModLoader. The Russian heading keeps its
        // Cyrillic capital ("Без"), which ASCII-only lowercasing left alone.
        let root = test_root("without_modloader_languages");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let readmes = [
            (
                "ru.zip",
                "Установка с ModLoader:\n- скопируйте папку \"Better Roads\" в modloader\n\nБез ModLoader:\n- замените файлы в gta3.img\n",
            ),
            (
                "pt.zip",
                "Instalação com ModLoader:\n- coloque a pasta \"Better Roads\" na pasta modloader\n\nInstalação sem ModLoader:\n- substitua os arquivos no gta3.img\n",
            ),
            (
                "es.zip",
                "Instalación con ModLoader:\n- pon la carpeta \"Better Roads\" en modloader\n\nInstalación sin ModLoader:\n- reemplaza los archivos en gta3.img\n",
            ),
        ];
        for (name, readme) in readmes
        {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[("Pack/readme.txt", readme), ("Pack/Better Roads/road.txd", "t"), ("Pack/Better Roads/road.dff", "d")],
            );
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let id = name.trim_end_matches(".zip");
            let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();

            assert_eq!(targets, vec![root.join("modloader").join(format!("100_{id}"))], "{name}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn negated_placement_is_not_a_copy_instruction()
    {
        let root = test_root("readme_negated_placement");
        let package = root.join("negated.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Extract the files to your GTA SA folder.\n\
                     Can't be installed on ModLoader, as this mod needs to be loaded first.",
                ),
                ("CrashInfo.SA.asi", "asi"),
            ],
        );

        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");

        let negated = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.contains("Can't be installed"))
            .expect("the negation line is still captured as a do-not-install note");
        assert_eq!(negated.action, ReadmeAction::DoNotInstall);
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| instruction.action != ReadmeAction::Copy
                    || !instruction.text.contains("Can't be installed")),
            "a negated placement must never become a copy root"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_infers_missing_cleo_source_from_package_contents()
    {
        let root = test_root("readme_infer_cleo_source");
        let package = root.join("cleo-source.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Copy the files into the CLEO folder."),
                ("scripts/gravityfix.cs", "script"),
                ("scripts/gravityfix.fxt", "text"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.readme_instructions.len(), 1);
        assert_eq!(
            report.readme_instructions[0].source.as_deref(),
            Some("scripts")
        );
        assert_eq!(
            report.readme_instructions[0].target.as_deref(),
            Some("CLEO")
        );
        assert!(report.readme_instructions[0].confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert!(
            report.readme_instructions[0]
                .confidence_reasons
                .iter()
                .any(|reason| reason.contains("package contents"))
        );
        // The instruction names "scripts" as a whole, but the package mixes a
        // CLEO script with CLEO text. Each file keeps its own destination
        // instead of both being copied into one folder.
        assert_eq!(plan.operations.len(), SAMPLE_TWO);
        let script = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("gravityfix.cs"))
            .expect("the CLEO script gets its own operation");
        assert_eq!(script.target_root, root.join("CLEO"));
        let text = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.ends_with("gravityfix.fxt"))
            .expect("the CLEO text gets its own operation");
        assert_eq!(text.target_root, root.join("CLEO").join("cleo_text"));
        assert!(
            script
                .notes
                .iter()
                .any(|note| note.contains("split install")),
            "the split is explained on the operation"
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_normalizes_weird_formatting_and_fuzzy_root_targets()
    {
        let root = test_root("readme_weird_formatting");
        let package = root.join("root-asi.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "INSTALLATION:\n* DRAG-and-DROP the ASI files -> the folder where gta_sa.exe is.",
                ),
                ("plugin/limit_adjuster.asi", "asi"),
                ("plugin/limit_adjuster.ini", "ini"),
            ],
        );

        let report = analyze_package(&package, &root).expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.readme_instructions.len(), 1);
        let instruction = &report.readme_instructions[0];
        assert_eq!(instruction.source.as_deref(), Some("plugin"));
        assert_eq!(instruction.target.as_deref(), Some("."));
        assert!(instruction.normalized_text.contains("drag and drop"));
        assert!(instruction.normalized_text.contains("gta sa exe"));
        assert!(instruction.confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "plugin");
        assert_eq!(plan.operations[0].target_root, root);
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

#[test]
    fn an_authors_named_folder_root_outranks_per_file_notes()
    {
        let root = test_root("readme_folder_root");
        let package = root.join("skygfx.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme (or die).txt",
                    "Extract the \"SkyGfx\" folder to the ModLoader folder.\nPlace \"skygfx.asi\" in the game folder.\n",
                ),
                ("SkyGfx/skygfx.asi", "asi"),
                ("SkyGfx/skygfx1.ini", "ini"),
                ("SkyGfx/data/colorcycle.dat", "dat"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let operations: Vec<(&str, &Path)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
            .collect();
        assert_eq!(
            plan.operations.len(),
            1,
            "the author's folder is one root, not one root per file: {operations:?}"
        );
        assert_eq!(plan.operations[0].source_root, "SkyGfx");
        assert_eq!(plan.operations[0].target_kind, TargetKind::ModLoader);
        assert_eq!(
            plan.operations[0].target_root.parent(),
            Some(root.join("modloader").as_path())
        );
        remove_directory_if_exists(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_prefers_the_folder_beside_it_over_a_nested_namesake()
    {
        let candidates = vec![
            "Proper Fixes".to_string(),
            "(optionals)/(optional - Avery)/Proper Fixes".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "extract the folder \"proper fixes\" to your modloader folder.",
                &candidates,
                "",
            ),
            Some("Proper Fixes".to_string()),
            "the root readme means the root folder, not an option's namesake"
        );
        assert_eq!(
            super::infer_source_from_line(
                "extract the folder \"proper fixes\" to your modloader folder.",
                &candidates,
                "(optionals)/(optional - Avery)",
            ),
            Some("(optionals)/(optional - Avery)/Proper Fixes".to_string()),
            "a readme inside the option uses the folder beside it"
        );
    }

    #[test]
    fn an_ambiguous_namesake_is_not_guessed_as_a_source()
    {
        let candidates = vec![
            "first/Proper Fixes".to_string(),
            "second/Proper Fixes".to_string(),
        ];
        assert_eq!(
            super::infer_source_from_line(
                "extract the folder \"proper fixes\" to your modloader folder.",
                &candidates,
                "",
            ),
            None,
            "two namesakes and no readme-relative match is left for review"
        );
    }

    /// Each readme line, its candidate folders and the chosen source.
    const SAMPLE_INFER_SOURCE_CASES: [(&str, &[&str], &str); 2] = [
        (
            "copy (optionals)/(optional - avery)/proper fixes to the modloader folder.",
            &["Proper Fixes", "(optionals)/(optional - Avery)/Proper Fixes"],
            "(optionals)/(optional - Avery)/Proper Fixes",
        ),
        (
            "1 put gta vehicle sounds to modloader folder",
            &["to modloader", "to modloader/GTA VEHICLE SOUNDS"],
            "to modloader/GTA VEHICLE SOUNDS",
        ),
    ];

    #[test]
    fn infer_source_prefers_the_path_the_line_spells_over_the_wrapper()
    {
        for (line, candidates, expected) in SAMPLE_INFER_SOURCE_CASES
        {
            let owned: Vec<String> = candidates.iter().map(|entry| entry.to_string()).collect();
            assert_eq!(
                super::infer_source_from_line(line, &owned, ""),
                Some(expected.to_string()),
                "{line}"
            );
        }
    }

    #[test]
    fn quoted_and_lossy_folder_names_match_their_candidate()
    {
        assert!(super::has_line_token(super::LineNeedle {
            line: "extract the folder \"models\" to the game folder",
            needle: "models",
        }));
        assert!(super::has_line_token(super::LineNeedle {
            line: "copy the contents the \u{fffd}-main\u{fffd} in your gta san andreas",
            needle: "-main",
        }));
        assert!(super::has_line_token(super::LineNeedle {
            line: "replace (models) now",
            needle: "models",
        }));
    }

    #[test]
    fn the_game_name_names_the_install_folder_but_a_subfolder_does_not()
    {
        let aliases = super::game_name_aliases("GTA IV / EFLC");
        assert_eq!(aliases, vec!["gta iv".to_string(), "eflc".to_string()]);
        assert!(super::has_install_folder_name(
            "copy the contents of data in your gta iv",
            &aliases
        ));
        assert!(
            !super::has_install_folder_name(r"copy the contents of data to gta iv\modloader", &aliases),
            "a path after the game name names a subfolder, not the root"
        );
        assert!(!super::has_install_folder_name("copy the contents to the mods folder", &aliases));
    }

    #[test]
    fn a_readme_placed_folder_replaces_the_loader_mirror()
    {
        let root = test_root("readme_placement");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("enb.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Mod/Installation.txt",
                    "Installation:\nENG:\n-Copy the contents the \"-Main\" in your GTA San Andreas\n",
                ),
                ("Mod/-Main/enbseries.asi", "asi"),
                ("Mod/-Main/enbseries.ini", "[GLOBAL]\nUseEffect=true\n"),
                ("Mod/-Main/d3d9.dll", "proxy"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.source.as_deref().is_some_and(|source| source.ends_with("-Main")))
            .expect("the install sentence names -Main");
        assert_eq!(copy.target.as_deref(), Some("."));
        assert!(
            copy.confidence >= crate::settings::readme_auto_confidence(),
            "the sentence is confident enough to act on: {}",
            copy.confidence
        );
        let placed = report
            .install_candidates
            .iter()
            .find(|candidate| candidate.source_root.ends_with("-Main"))
            .expect("the folder has a candidate");
        assert_eq!(
            placed.target_strategy,
            super::README_PLACEMENT_TARGET_STRATEGY,
            "the loader mirror is replaced by the readme placement"
        );
        assert_eq!(
            placed.file_count, SAMPLE_TWO,
            "the whole folder is one root; the runtime DLL stays out of ordinary copies"
        );
        assert!(
            !placed
                .file_paths
                .iter()
                .any(|path| path.ends_with("d3d9.dll")),
            "loader proxies are runtime content, not ordinary folder files"
        );
        assert!(
            report
                .context_hints
                .iter()
                .any(|hint| hint.contains("loader mirror was dropped"))
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_url_is_not_read_as_an_install_destination()
    {
        let normalized = super::normalize_readme_line(
            "Download: https://example.com/modloader-priority-tutorial",
        );
        assert!(
            !normalized.contains("modloader"),
            "URL words are links, not destinations: {normalized}"
        );
        assert!(normalized.contains("download"));
    }

    #[test]
    fn an_advice_line_with_a_tutorial_url_is_not_an_auto_install()
    {
        let root = test_root("readme_advice_url");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("vehicles.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Leiame.txt",
                    "Instruções:\nExtraia a pasta \"Proper Vehicles Retex\" para a pasta do ModLoader.\n\nÉ recomendado diminuir a prioridade desta pasta caso você queira em seguida instalar novos veículos:\nhttps://example.com/modloader-priority-tutorial\n",
                ),
                ("Proper Vehicles Retex/a.txd", "txd"),
                ("ECG - VehicleTXD/b.txd", "txd"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let auto_confidence = crate::settings::readme_auto_confidence();
        let advice = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.text.to_ascii_lowercase().contains("recomendado"))
            .collect::<Vec<_>>();
        assert_eq!(advice.len(), 1, "the advice line is parsed once");
        assert!(
            advice[0].confidence < auto_confidence,
            "advice over a tutorial link is not an auto-install: {}",
            advice[0].confidence
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn change_log_names_are_recognized()
    {
        assert!(super::is_change_log_document("modloader/.data/CHANGELOG.md"));
        assert!(super::is_change_log_document("Release_Notes.txt"));
        assert!(super::is_change_log_document("whats-new.md"));
        assert!(!super::is_change_log_document("Readme.txt"));
        assert!(!super::is_change_log_document("Leia-me.txt"));
    }

    #[test]
    fn a_readme_named_loader_folder_lands_where_its_overlay_does()
    {
        // "Copy the modloader folder from Main" named `Main/modloader`, which
        // holds one mod folder. Detection installs that folder's contents into
        // the package's ModLoader folder, as it does the selected HD option's
        // `modloader/Pack`; the readme's whole `modloader` copy kept the extra
        // `Pack/` level, so the HD car.txd landed beside the main one instead
        // of replacing it, and ModLoader picked between the two. Routed onto
        // the main file, the option must also copy after it.
        let root = test_root("readme_loader_overlay");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("HdOverlay.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/Main/modloader/Pack/car.dff", "main dff"),
                ("Pack/Main/modloader/Pack/car.txd", "main txd"),
                ("Pack/Optional/HD Textures/modloader/Pack/car.txd", "hd txd"),
                (
                    "Pack/readme.txt",
                    "Installation:\nCopy the modloader folder from Main to your game folder.",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: ["Pack/Optional".to_string()].into_iter().collect(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let mut plan = build_install_plan(&report, &options);
        crate::planning::sort_operations_for_apply(&mut plan);
        let copies = [
            "Pack/Main/modloader/Pack/car.txd",
            "Pack/Optional/HD Textures/modloader/Pack/car.txd",
        ];
        let destinations: Vec<PathBuf> = copies
            .iter()
            .filter_map(|file| {
                let operation = plan.operations.iter().find(|operation| {
                    file.to_ascii_lowercase().starts_with(&(operation.source_root.to_ascii_lowercase() + "/"))
                })?;
                let relative = &file[operation.source_root.len() + 1..];
                return Some(operation.target_root.join(relative));
            })
            .collect();
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert_eq!(destinations.len(), copies.len(), "both copies are planned: {sources:?}");
        assert_eq!(destinations[0], destinations[1], "the HD texture replaces the main one: {sources:?}");
        let main = sources.iter().position(|source| source.starts_with("Pack/Main"));
        let option = sources.iter().position(|source| source.starts_with("Pack/Optional"));
        assert!(main < option, "the option copies after the tree it replaces files of: {sources:?}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn changelog_prose_is_not_an_install_instruction()
    {
        let root = test_root("changelog_instructions");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Installation:\nExtract the \"Loader\" folder to your game directory.\n",
                ),
                (
                    "CHANGELOG.md",
                    "* CLEO files aren't copied and pasted anymore, they're injected into CLEO.asi searches\n",
                ),
                ("Loader/loader.asi", "asi"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| !instruction.source_readme.to_ascii_lowercase().contains("changelog")),
            "a changelog's fixed/copied lines are not install steps"
        );
        assert!(
            report
                .readme_instructions
                .iter()
                .any(|instruction| instruction.source_readme.contains("README")),
            "the real readme still contributes"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_modloader_asi_is_a_bootstrap_root_not_loader_content()
    {
        let root = test_root("loader_asi_root");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                ("modloader.asi", "asi"),
                ("modloader/.data/config.txt", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let loader = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("modloader.asi"))
            .expect("the loader ASI is planned");
        assert_eq!(
            loader.target_root, root,
            "an ASI loader must find the ModLoader ASI at the game root"
        );
        assert!(
            plan.operations.iter().all(|operation| {
                !operation.source_root.eq_ignore_ascii_case("modloader.asi")
                    || !operation.target_root.starts_with(root.join("modloader"))
            }),
            "the loader itself is never installed inside its own loader folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn loader_usage_prose_is_not_an_install_instruction()
    {
        let root = test_root("loader_usage");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("loader.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Mod Loader is an ASI Plugin that adds an easy way to install and uninstall your modifications.\n\
                     The usage is simple, you just have to create one or more folders inside modloader directory and then drop the mod contents there.\n\
                     To install a mod in Mod Loader, just extract the contents of the mod into a folder inside modloader directory.\n\
                     Then just extract modloader.asi and modloader folder into your game directory.\n",
                ),
                ("modloader.asi", "asi"),
                ("modloader/.data/config.txt", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let usage = report
            .readme_instructions
            .iter()
            .filter(|instruction| {
                let text = instruction.text.to_ascii_lowercase();
                text.contains("install and uninstall")
                    || text.contains("usage is simple")
                    || text.contains("install a mod in")
            })
            .count();
        assert_eq!(usage, 0, "usage prose teaches installing other mods");
        let real = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("then just extract"))
            .expect("the real placement sentence still parses");
        assert_eq!(
            real.target.as_deref(),
            Some("modloader"),
            "the folder keeps its name under the game root; a bare . would flatten it"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }




    #[test]
    fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder()
    {
        let root = test_root("multi_folder_drag_drop");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("hd.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Drag and drop \"models,anim,data\" folders into your GTA SA directory.
",
                ),
                ("models/ped.dff", "model"),
                ("anim/ped.ifp", "anim"),
                ("data/ped.dat", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let drag: Vec<_> = report
            .readme_instructions
            .iter()
            .filter(|instruction| instruction.text.to_ascii_lowercase().contains("drag and drop"))
            .collect();
        assert_eq!(drag.len(), SAMPLE_THREE, "one instruction per named folder");
        let pairs: Vec<(Option<&str>, Option<&str>)> = drag
            .iter()
            .map(|instruction| (instruction.source.as_deref(), instruction.target.as_deref()))
            .collect();
        for folder in a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases()
        {
            assert!(
                pairs.contains(&(Some(folder), Some(folder))),
                "{folder} keeps its own name under the game root: {pairs:?}"
            );
        }
        for instruction in &drag
        {
            assert!(
                instruction.confidence >= crate::settings::readme_auto_confidence(),
                "a resolved folder is applied: {}",
                instruction.confidence
            );
        }
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        // GTA SA: asset folders live in the package's ModLoader tree.
        let loader = root
            .join("modloader")
            .join(crate::settings::modloader_folder_name(&plan.package_id));
        for folder in a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases_2()
        {
            assert!(
                plan.operations
                    .iter()
                    .any(|operation| operation.source_root == folder
                        && operation.target_root == loader.join(folder)),
                "{folder} installs under its own name in the loader tree: {:?}",
                plan.operations
                    .iter()
                    .map(|operation| (&operation.source_root, &operation.target_root))
                    .collect::<Vec<_>>()
            );
        }
        assert!(
            plan.operations
                .iter()
                .all(|operation| operation.target_root != root.join("data")
                    || operation.source_root == "data"),
            "models is never sent into data"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }



    /// Cases for `a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder`, declared apart from the logic that reads them.
    fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases() -> Vec<&'static str>
    {
        return vec!["models", "anim", "data"];
    }

    /// Cases for `a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder`, declared apart from the logic that reads them.
    fn a_multi_folder_drag_and_drop_line_expands_to_one_root_per_folder_cases_2() -> Vec<&'static str>
    {
        return vec!["models", "anim", "data"];
    }
    #[test]
    fn a_multi_folder_line_with_a_missing_folder_stays_for_review()
    {
        let root = test_root("multi_folder_missing");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("hd.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Drag and drop \"models,anim,data\" folders into your GTA SA directory.
",
                ),
                ("models/ped.dff", "model"),
                ("data/ped.dat", "data"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let drag = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("drag and drop"))
            .expect("the sentence is recorded for review");
        assert!(
            drag.source.is_none() && drag.target.is_none(),
            "a partial list is not applied as a guess"
        );
        assert!(
            drag.confidence < crate::settings::readme_auto_confidence(),
            "the line is not auto-applied: {}",
            drag.confidence
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_run_installer_line_is_not_a_copy_instruction()
    {
        let root = test_root("run_installer_line");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("ehi.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Installation:\nRun the \"INSTALL - EHI.bat\" file located in the root game folder.\n",
                ),
                ("Mod/map.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .readme_instructions
                .iter()
                .all(|instruction| !instruction.text.to_ascii_lowercase().contains(".bat")),
            "running an installer script is a manual step, not a copy"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_loaders_own_ini_beside_its_runtime_keeps_the_distribution_global()
    {
        // ModLoader's config sits loose in `modloader/` beside `.data`. A
        // package carrying it is still the loader's own tree: sandboxing it
        // moved `.data/plugins` into `modloader/100_<pkg>/`, where the loader
        // never looks, so no ModLoader mod would load at all.
        let root = test_root("loader_dist_with_ini");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("modloader_0.3.9.zip");
        write_zip_package(
            &package,
            &[
                ("modloader.asi", "asi"),
                ("modloader/modloader.ini", "[Config]"),
                ("modloader/.data/plugins/std.asi.dll", "plugin"),
                ("modloader/.data/plugins/gta3/std.data.dll", "plugin"),
                ("modloader/.profiles", ""),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let sandboxed: Vec<&str> = report
            .install_candidates
            .iter()
            .map(|candidate| candidate.source_root.as_str())
            .filter(|source| source.to_ascii_lowercase().starts_with("modloader/"))
            .collect();
        assert!(sandboxed.is_empty(), "the loader's own files are not a mod: {sandboxed:?}");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let tree = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("modloader"))
            .expect("one runtime tree");
        assert_eq!(
            tree.target_root,
            root.join("modloader"),
            "the plugins land in modloader/.data, where the loader reads them"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_pack_bundling_the_loader_with_a_mod_still_sandboxes_the_mod()
    {
        let root = test_root("loader_bundle_with_mod");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("bundle.zip");
        write_zip_package(
            &package,
            &[
                ("modloader.asi", "asi"),
                ("modloader/.data/plugins/std.asi.dll", "plugin"),
                ("modloader/Better Cars/infernus.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report
                .install_candidates
                .iter()
                .all(|candidate| candidate.target_strategy != "loader root"),
            "a mod folder means this is not a bare loader distribution"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_wrapped_saints_row_mods_tree_still_lands_in_mods()
    {
        // Archives often wrap their tree in a folder named after the release.
        // Only a top-level `Mods/` was recognised, so `<wrapper>/Mods/<mod>`
        // was classified as loose overrides and installed into the game
        // folder itself, where the Juiced patch never finds a mod.
        let root = test_root("sr2_wrapped_mods");
        fs::write(root.join("SR2_pc.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("wrapped.zip");
        write_zip_package(
            &package,
            &[
                ("SrWrap v1.2/Mods/WrapMod/items.xtbl", "<table/>"),
                ("SrWrap v1.2/Mods/WrapMod/weapons.xtbl", "<table/>"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let targets: Vec<(&str, &Path)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.target_root.as_path()))
            .collect();
        let expected = root.join("Mods").join("WrapMod");
        assert_eq!(
            targets,
            vec![("SrWrap v1.2/Mods/WrapMod", expected.as_path())],
            "the mod keeps its Mods/<mod> folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_wrapped_gta_v_scripts_folder_still_lands_in_scripts()
    {
        // Only a top-level `scripts/` was recognised. Wrapped in a folder
        // named after the release, the tree fell to the wrapper fallback, was
        // called ModLoader content (which GTA V does not have) and installed
        // as `<game>/Cool Script v2/`, where no script hook loads it.
        let root = test_root("gtav_wrapped_scripts");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("script.zip");
        let files = [
            ("Cool Script v2/scripts/CoolScript.dll", "dll"),
            ("Cool Script v2/scripts/CoolScript/data.xml", "<x/>"),
        ];
        write_zip_package(&package, &files);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let targets: Vec<(&str, &Path, usize)> = plan
            .operations
            .iter()
            .map(|operation| {
                return (
                    operation.source_root.as_str(),
                    operation.target_root.as_path(),
                    operation.file_count,
                );
            })
            .collect();
        let expected = root.join("scripts");
        assert_eq!(
            targets,
            vec![("Cool Script v2/scripts", expected.as_path(), files.len())],
            "the scripts land where the script hook loads them"
        );
        // A root always spelled `scripts` named none of a `Scripts/` folder's
        // files: the preview counted nothing, and a case-sensitive file system
        // would copy nothing.
        let capitalised = root.join("capitalised.zip");
        write_zip_package(&capitalised, &[("Scripts/CoolScript.dll", "dll")]);
        let report = analyze_package(&capitalised, &root)
            .expect("the test fixture is created before this assertion reads it");
        let plan = build_install_plan(&report, &options);
        let counts: Vec<(&str, usize)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.as_str(), operation.file_count))
            .collect();
        assert_eq!(counts, vec![("Scripts", 1)], "the root names the package's own folder");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }



    #[test]
    fn an_excluded_folder_is_left_out_whichever_operation_would_install_it()
    {
        // `--exclude` matched an operation's root exactly, and an operation a
        // readme sentence planned ("copy the modloader folder") never checked
        // it: excluding the root `dry-install` showed still installed every
        // file. Without the readme, excluding `modloader` left
        // `modloader/CarA` and `modloader/CarB` installing.
        let root = test_root("exclude_whole_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let files = an_excluded_folder_is_left_out_whichever_operation_would_install_it_cases_2();
        let readme = ("readme.txt", "Copy the modloader folder into your GTA San Andreas folder.");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::from(["modloader".to_string()]),
            write_manifest: false,
        };
        for (name, with_readme) in an_excluded_folder_is_left_out_whichever_operation_would_install_it_cases()
        {
            let package = root.join(name);
            let mut entries = files.to_vec();
            if with_readme
            {
                entries.push(readme);
            }
            write_zip_package(&package, &entries);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let plan = build_install_plan(&report, &options);
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            assert!(sources.is_empty(), "{name}: nothing under modloader installs: {sources:?}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }



    /// Cases for `an_excluded_folder_is_left_out_whichever_operation_would_install_it`, declared apart from the logic that reads them.
    fn an_excluded_folder_is_left_out_whichever_operation_would_install_it_cases_2() -> Vec<(&'static str, &'static str)>
    {
        return vec![("modloader/CarA/a.dff", "a"), ("modloader/CarB/b.dff", "b")];
    }

    /// Cases for `an_excluded_folder_is_left_out_whichever_operation_would_install_it`, declared apart from the logic that reads them.
    fn an_excluded_folder_is_left_out_whichever_operation_would_install_it_cases() -> Vec<(&'static str, bool)>
    {
        return vec![("with-readme.zip", true), ("without-readme.zip", false)];
    }

    #[test]
    fn an_exclude_inside_a_root_installed_whole_is_reported()
    {
        // The readme's folder root installs `modloader` whole, so excluding
        // one of the folders `plan` lists inside it cannot take effect; it
        // was dropped without a word and the folder installed anyway.
        let root = test_root("exclude_inside_root");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("pack.zip");
        write_zip_package(
            &package,
            &[
                ("modloader/CarA/a.dff", "a"),
                ("modloader/CarB/b.dff", "b"),
                ("readme.txt", "Copy the modloader folder into your GTA San Andreas folder."),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::from(["modloader/CarB".to_string()]),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.selection_warnings
                .iter()
                .any(|warning| warning.contains("modloader/CarB") && warning.contains("not excluded")),
            "the ignored exclude is reported: {:?}",
            plan.selection_warnings
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_include_naming_nothing_in_the_package_is_reported()
    {
        // Option names keep the package's own folders (`Car Pack v2/...`).
        // `--include Optional/HD` named no folder of it, selected nothing,
        // and said nothing, so an import stored the choice without the option.
        let root = test_root("include_names_nothing");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("pack.zip");
        write_zip_package(
            &package,
            &[
                ("Car Pack v2/Main/modloader/Car/a.dff", "a"),
                ("Car Pack v2/Optional/HD/modloader/CarHD/a.txd", "hd"),
                ("Car Pack v2/Optional/SD/modloader/CarSD/a.txd", "sd"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let plan_with = |include: &str| {
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::from([include.to_string()]),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            return build_install_plan(&report, &options);
        };
        let names_nothing = |plan: &InstallPlan| {
            return plan.selection_warnings.iter().any(|warning| warning.contains("names nothing"));
        };
        let missed = plan_with("Optional/HD");
        assert!(names_nothing(&missed), "the include is reported: {:?}", missed.warnings);
        assert!(
            missed.warnings.iter().any(|warning| warning.contains("Car Pack v2/Optional/HD")),
            "the report names the options there are: {:?}",
            missed.warnings
        );
        let chosen = plan_with("Car Pack v2/Optional/HD");
        assert!(!names_nothing(&chosen), "a real option is not reported: {:?}", chosen.warnings);
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_listing_two_files_inside_a_folder_installs_both()
    {
        // "Copy SilentPatchSA.asi and SilentPatchSA.ini to your game
        // directory" names two files inside `SilentPatch/`. Only top-level
        // files counted as named, so the line parsed as a copy of the .asi
        // alone and narrowed the planned root to it: the plugin's own .ini
        // was never installed.
        let root = test_root("readme_one_file_of_root");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("SilentPatch.zip");
        let payload = [
            ("SilentPatch/SilentPatchSA.asi", "asi"),
            ("SilentPatch/SilentPatchSA.ini", "[SilentPatch]"),
        ];
        let mut entries = payload.to_vec();
        entries.push(("SilentPatch/ReadMe.txt", "Copy SilentPatchSA.asi and SilentPatchSA.ini to your game directory."));
        write_zip_package(&package, &entries);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let files: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert_eq!(files, payload.len(), "the .asi and its .ini both install: {sources:?}");
        assert!(
            plan.operations.iter().all(|operation| operation.target_root == root),
            "both go to the game folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_only_the_plugin_keeps_its_own_config_beside_it()
    {
        // "Copy SilentPatchSA.asi to your game directory" narrowed the planned
        // `SilentPatch` root to the .asi, and the plugin's own SilentPatchSA.ini
        // (its settings, which the analyzer keeps with the plugin) was dropped.
        let root = test_root("readme_plugin_only");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("SilentPatch.zip");
        let payload = [
            ("SilentPatch/SilentPatchSA.asi", "asi"),
            ("SilentPatch/SilentPatchSA.ini", "[SilentPatch]"),
        ];
        let mut entries = payload.to_vec();
        entries.push(("SilentPatch/ReadMe.txt", "Copy SilentPatchSA.asi to your game directory."));
        write_zip_package(&package, &entries);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let files: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert_eq!(files, payload.len(), "the .ini follows its .asi: {sources:?}");
        assert!(
            plan.operations.iter().all(|operation| operation.target_root == root),
            "both go to the game folder"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_plugin_config_does_not_leave_a_documentation_root_behind()
    {
        // The plugin's .ini sat in `MyAsi/scripts/` beside its .asi, but was
        // also classified into a coarse `MyAsi` ModLoader candidate. Splitting
        // that root around `MyAsi/scripts` left only the readme, which then
        // installed into `modloader/100_<pkg>/` as if it were a mod.
        let root = test_root("plugin_config_doc_root");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("MyAsi.zip");
        write_zip_package(
            &package,
            &[
                ("MyAsi/scripts/MyAsi.asi", "asi"),
                ("MyAsi/scripts/MyAsi.ini", "[MyAsi]"),
                ("MyAsi/notes.txt", "release notes"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert_eq!(sources, vec!["MyAsi/scripts"], "only the plugin folder installs");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_quoting_a_folder_by_its_path_installs_that_folder()
    {
        // "Copy the files from the \"Speedo/Extras\" folder" names a folder
        // the package holds, by its path. Only a quoted single name was
        // matched, against a folder's last component, so the path was
        // reported as a folder this package does not contain and the optional
        // folder the readme asked for was never installed.
        let root = test_root("readme_quoted_path");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Speedo.zip");
        write_zip_package(
            &package,
            &[
                ("Speedo/CLEO/speedo.cs", "script"),
                ("Speedo/Extras/alt.cs", "alt"),
                (
                    "Speedo/readme.txt",
                    "Installation:\nCopy the files from the \"Speedo/Extras\" folder into the CLEO folder of your game.",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert!(sources.contains(&"Speedo/Extras"), "the quoted folder installs: {sources:?}");
        assert!(
            !plan.warnings.iter().any(|warning| warning.contains("does not contain")),
            "the folder is found: {:?}",
            plan.warnings
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_step_goes_where_its_own_line_says()
    {
        // "2. Copy the \"data\" folder to your GTA SA directory." read its
        // destination from the whole paragraph, where a CLEO folder named by
        // another step (or a "Requires CLEO 4." line) outranked the game
        // folder the line itself names, so `data` and `modloader` were copied
        // into CLEO/. An unquoted step read its payload the same way, taking
        // the folder the first step names. A line that names no destination of
        // its own still reads it from the paragraph ("from the Extras folder"
        // / "into your CLEO folder.").
        let root = test_root("readme_step_target");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let with_data = ["Pack/CLEO/a.cs", "Pack/data/c.dat", "Pack/modloader/PackML/b.dff"];
        for (name, readme, payload) in readme_step_cases(&with_data)
        {
            let package = root.join(name);
            let mut entries: Vec<(&str, &str)> = payload.iter().map(|path| (*path, "payload")).collect();
            entries.push(("Pack/readme.txt", readme));
            write_zip_package(&package, &entries);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let into_cleo: Vec<&str> = plan
                .operations
                .iter()
                .filter(|operation| operation.target_root == root.join("CLEO"))
                .map(|operation| operation.source_root.as_str())
                .collect();
            assert_eq!(into_cleo, vec!["Pack/CLEO"], "{name}: only the CLEO folder goes into CLEO");
            let cleo_elsewhere = plan
                .operations
                .iter()
                .any(|operation| operation.source_root == "Pack/CLEO" && operation.target_root != root.join("CLEO"));
            assert!(!cleo_elsewhere, "{name}: the CLEO folder goes nowhere else");
        }
        let wrapped = root.join("Wrapped.zip");
        write_zip_package(
            &wrapped,
            &[
                ("Pack/Extras/x.cs", "x"),
                ("Pack/Main/m.asi", "m"),
                ("Pack/readme.txt", "How to install:\nCopy the files from the \"Extras\" folder\ninto your CLEO folder."),
            ],
        );
        let report = analyze_package(&wrapped, &root)
            .expect("the test fixture is created before this assertion reads it");
        let extras = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.source.as_deref() == Some("Pack/Extras"))
            .and_then(|instruction| instruction.target.as_deref());
        assert_eq!(extras, Some("CLEO"), "a wrapped destination still applies");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

/// The README forms the fixture parses: zip name, readme text and the package
/// payload it lists.
fn readme_step_cases<'a>(
    with_data: &[&'a str],
) -> Vec<(&'static str, &'static str, Vec<&'a str>)>
{
    return vec![
        (
        "Steps.zip",
        "How to install:\n1. Copy the \"CLEO\" folder to your GTA SA directory.\n2. Copy the \"data\" folder to your GTA SA directory.\n3. Copy the \"modloader\" folder to your GTA SA directory.",
        with_data.to_vec(),
        ),
        (
        "Required.zip",
        "How to install:\nCopy the \"data\" folder to your GTA SA directory.\nRequires CLEO 4.",
        with_data.to_vec(),
        ),
        (
        "Unquoted.zip",
        "How to install:\n1. Copy the CLEO folder to your GTA SA directory.\n2. Copy the modloader folder to your GTA SA directory.",
        ["Pack/CLEO/a.cs", "Pack/modloader/PackML/b.dff"].to_vec(),
        ),
        (
        "Portuguese.zip",
        "Instala\u{e7}\u{e3}o:\nCopie a pasta modloader para a pasta do jogo.\nCopie a pasta CLEO para a pasta do jogo.",
        ["Pack/CLEO/a.cs", "Pack/modloader/PackML/b.dff"].to_vec(),
        ),
        (
        "Spanish.zip",
        "Instalacion:\nCopia la carpeta CLEO en la carpeta del juego.\nCopia la carpeta data en la carpeta del juego.",
        with_data.to_vec(),
        ),
    ];
}

    #[test]
    fn a_readme_sentence_wrapped_before_its_destination_keeps_it()
    {
        // "Copy the files from the \"data\" folder" / "to your modloader
        // folder." is one sentence wrapped before its destination. Only a line
        // ending in a connector ("… folder to") was joined to the next, so the
        // destination was read from the paragraph, where the CLEO step beside
        // it won: the data folder was copied into CLEO/. A finished sentence
        // followed by one that starts with "To" is still two sentences.
        let root = test_root("readme_wrapped_destination");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Wrapped.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/data/x.dat", "x"),
                ("Pack/CLEO/a.cs", "a"),
                (
                    "Pack/readme.txt",
                    "Installation:\nCopy the files from the \"data\" folder\nto your modloader folder.\nCopy the \"CLEO\" folder to your game folder.\nTo uninstall, delete them.",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let target_of = |source: &str| {
            return report
                .readme_instructions
                .iter()
                .find(|instruction| instruction.source.as_deref() == Some(source))
                .and_then(|instruction| instruction.target.clone());
        };
        assert_eq!(target_of("Pack/data").as_deref(), Some("modloader"), "the wrapped destination applies");
        assert_eq!(target_of("Pack/CLEO").as_deref(), Some("CLEO"), "the next step keeps its own");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_loose_modloader_data_file_installs_into_the_mods_loader_folder()
    {
        // A handling mod ships a bare `handling.cfg`. ModLoader's std.data
        // reads it by name anywhere in a mod folder, as std.stream reads a
        // loose .dff, but no rule recognised a loose data file: the package
        // was left as a manual placement and installed nothing.
        let root = test_root("loose_data_file");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Realistic Handling.zip");
        write_zip_package(
            &package,
            &[
                ("Realistic Handling/handling.cfg", "; handling"),
                ("Realistic Handling/vehicles.ide", "cars"),
                (
                    "Realistic Handling/readme.txt",
                    "Replace handling.cfg in your GTA SA data folder with the one included.",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let loader = root.join("modloader");
        let installed = plan
            .operations
            .iter()
            .any(|operation| operation.source_root == "Realistic Handling" && operation.target_root.starts_with(&loader));
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert!(installed, "the data files go to the mod's ModLoader folder: {sources:?}");
        assert!(report.manual_payloads.is_empty(), "nothing is left to place by hand");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
    #[test]
    fn a_readme_step_offered_as_a_choice_is_not_installed_by_default()
    {
        // "If you want the night version, copy the Night folder" and
        // "Optionally, copy the Night folder" offer a choice. The first was
        // read as an optional-content note about the main folder, so the night
        // folder dropped out of the plan without being offered; the second
        // was not read as optional at all, and the night texture was installed
        // over the main one by default. A "(Optional)" step was taken for a
        // section heading and never read as a step.
        let root = test_root("readme_offered_choice");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let lines = [
            "If you want the night version, copy the \"Night\" folder to your modloader folder too.",
            "Optionally, copy the \"Night\" folder to your modloader folder.",
            "2. (Optional) Copy the \"Night\" folder to your modloader folder.",
        ];
        for (index, line) in lines.iter().enumerate()
        {
            let package = root.join(format!("Choice{index}.zip"));
            let readme = format!("Installation:\nCopy the \"Main\" folder to your modloader folder.\n{line}\n");
            write_zip_package(
                &package,
                &[
                    ("Pack/Main/car.dff", "main dff"),
                    ("Pack/Main/car.txd", "main txd"),
                    ("Pack/Night/car.txd", "night txd"),
                    ("Pack/readme.txt", readme.as_str()),
                ],
            );
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let plan_with = |includes: BTreeSet<String>| {
                let options = CommandOptions {
                    game_root: root.clone(),
                    profile: "default".to_string(),
                    includes,
                    excludes: BTreeSet::new(),
                    write_manifest: false,
                };
                return build_install_plan(&report, &options);
            };
            let installs_night = |plan: &InstallPlan| {
                return plan.operations.iter().any(|operation| operation.source_root == "Pack/Night");
            };
            let plan = plan_with(BTreeSet::new());
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            assert!(!installs_night(&plan), "{line}: the choice is not installed by default: {sources:?}");
            assert!(
                !sources.iter().any(|source| source.to_ascii_lowercase().ends_with("readme.txt")),
                "{line}: the readme beside the choice is not installed: {sources:?}"
            );
            assert!(
                report.conditional_sources.iter().any(|source| source == "Pack/Night"),
                "{line}: the choice is offered: {:?}",
                report.conditional_sources
            );
            let chosen = plan_with(["Pack/Night".to_string()].into_iter().collect());
            assert!(installs_night(&chosen), "{line}: including the choice installs it");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_beside_folders_split_apart_is_not_installed()
    {
        // A package root holding CLEO/, data/ and modloader/ is split into the
        // folders each placement needs. Its readme was split out with them and
        // installed into the package's ModLoader folder as if it were payload.
        let root = test_root("readme_split_child");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Split.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/CLEO/a.cs", "a"),
                ("Pack/data/c.dat", "c"),
                ("Pack/modloader/PackML/b.dff", "b"),
                (
                    "Pack/readme.txt",
                    "How to install:\n1. Copy the CLEO folder to your GTA SA directory.\n2. Copy the modloader folder to your GTA SA directory.",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
        assert!(
            !sources.iter().any(|source| source.to_ascii_lowercase().ends_with("readme.txt")),
            "the readme is not installed: {sources:?}"
        );
        assert!(sources.contains(&"Pack/data"), "the payload folders still install: {sources:?}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn an_enb_preset_installs_its_enbseries_folder()
    {
        // ENB reads its shaders and per-weather settings from an `enbseries`
        // folder beside the game executable. The root files of a preset were
        // installed, but the folder fell to manual placement (and a shader in
        // it named like a root file would have been flattened onto the root),
        // so the preset ran without its effects.
        let root = test_root("enb_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("Enb.zip");
        write_zip_package(
            &package,
            &[
                ("ENB/enbseries.ini", "[a]"),
                ("ENB/enblocal.ini", "[b]"),
                ("ENB/enbseries/effect.fx", "fx"),
                ("ENB/enbseries/enbeffect.fx", "fx"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let placements: Vec<_> = plan
            .operations
            .iter()
            .map(|operation| (&operation.source_root, &operation.target_root))
            .collect();
        let folder = plan
            .operations
            .iter()
            .find(|operation| operation.target_root == root.join("enbseries"));
        let shaders = ["effect.fx", "enbeffect.fx"];
        assert_eq!(folder.map(|operation| operation.file_count), Some(shaders.len()), "{placements:?}");
        assert!(
            !plan.operations.iter().any(|operation| operation.source_root.ends_with("enbseries/enbeffect.fx")),
            "the folder's shaders stay in it: {placements:?}"
        );
        assert!(
            !report.manual_payloads.iter().any(|payload| payload.path.contains("enbseries/")),
            "nothing is left to place by hand: {:?}",
            report.manual_payloads
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_offering_a_method_without_modloader_keeps_the_modloader_one()
    {
        // "Copy the folder from \"With ModLoader\" into modloader, or use IMG
        // Tool with the files in \"Without ModLoader\"" offers two methods.
        // "without modloader" was read as the readme ruling ModLoader out, so
        // every candidate lost its ModLoader target: the IMG files were then
        // planned loose into the game folder itself, where nothing reads them.
        // Said with no other mention of ModLoader, it still rules it out.
        let root = test_root("without_modloader_alternative");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let analyze = |name: &str, readme: &str| {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[
                    ("With ModLoader/Better Infernus/infernus.dff", "dff"),
                    ("With ModLoader/Better Infernus/infernus.txd", "txd"),
                    ("Without ModLoader/models/infernus.dff", "dff"),
                    ("Without ModLoader/models/infernus.txd", "txd"),
                    ("readme.txt", readme),
                ],
            );
            return analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
        };
        let is_vetoed = |report: &PackageReport| {
            return report
                .install_candidates
                .iter()
                .any(|candidate| candidate.target_strategy.contains("vetoed"));
        };

        let report = analyze(
            "Alternatives.zip",
            "Installation: copy the folder from \"With ModLoader\" into modloader, or use IMG Tool with the files in \"Without ModLoader\".\n",
        );
        assert!(!is_vetoed(&report), "both methods are offered");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: ["Without ModLoader/models".to_string()].into_iter().collect(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            !plan.operations.iter().any(|operation| operation.target_root == root),
            "the IMG files are not dropped loose into the game folder"
        );

        let report = analyze("Direct.zip", "This version works without ModLoader. Copy models into your game folder.\n");
        assert!(is_vetoed(&report), "without any other mention the loader is ruled out");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_the_scripts_folder_places_the_plugin_there()
    {
        // San Andreas' ASI loaders read plugins from the game folder and from
        // `scripts/`. "Copy SkyGfx.asi to the scripts folder" resolved its
        // target through the adapter, whose San Andreas `scripts` placement
        // was the game folder itself, so the plugin and its ini landed beside
        // gta_sa.exe. A copy already in `scripts/` then loaded twice.
        let root = test_root("readme_scripts_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("SkyGfx.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/SkyGfx.asi", "asi"),
                ("Pack/SkyGfx.ini", "ini"),
                ("Pack/readme.txt", "Put SkyGfx.asi and SkyGfx.ini in the scripts folder.\n"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let targets: Vec<String> = plan
            .operations
            .iter()
            .map(|operation| format!("{} -> {}", operation.source_root, operation.target_root.display()))
            .collect();
        assert!(!plan.operations.is_empty(), "the plugin is planned");
        assert!(
            plan.operations.iter().all(|operation| operation.target_root == root.join("scripts")),
            "the plugin and its ini go to scripts/: {targets:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_step_installing_a_runtime_the_package_lacks_is_a_requirement()
    {
        // "1. Install Ultimate ASI Loader into your game folder. 2. Copy
        // MyMod.asi into the scripts folder." The first step names no
        // package content, so the whole package became its source: the
        // plugin was planned where the loader goes, and that plan outranked
        // the second step, which places the plugin.
        let root = test_root("readme_runtime_step");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("MyMod.zip");
        write_zip_package(
            &package,
            &[
                ("Pack/MyMod.asi", "asi"),
                (
                    "Pack/readme.txt",
                    "1. Install Ultimate ASI Loader (dinput8.dll) into your game folder.\n2. Copy MyMod.asi into the scripts folder.\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires && instruction.target.as_deref() == Some("ASI Loader")
            }),
            "the loader step is a requirement"
        );
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let targets: Vec<String> = plan
            .operations
            .iter()
            .map(|operation| format!("{} -> {}", operation.source_root, operation.target_root.display()))
            .collect();
        assert!(
            plan.operations.iter().any(|operation| operation.target_root == root.join("scripts")),
            "the plugin goes where its own step places it: {targets:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_build_for_the_games_own_bitness_installs_without_a_choice()
    {
        // A plugin shipped as `x86/` and `x64/` builds was one open choice:
        // nothing installed until the user picked the build, though only
        // one can run in the game. The build matching the game's executable
        // now installs; the other stays an offered option.
        let root = test_root("architecture_builds");
        for (executable, own, other) in [("gta_sa.exe", "x86", "x64"), ("GTA5.exe", "x64", "x86")]
        {
            let game = root.join(executable);
            fs::create_dir_all(&game).expect("the test fixture is created before this assertion reads it");
            fs::write(game.join(executable), b"exe").expect("the test fixture is created before this assertion reads it");
            let package = root.join(format!("{executable}.zip"));
            write_zip_package(
                &package,
                &[("Pack/x86/MyMod.asi", "32-bit"), ("Pack/x64/MyMod.asi", "64-bit")],
            );
            let report = analyze_package(&package, &game)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: game.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            assert_eq!(sources, vec![format!("Pack/{own}").as_str()], "{executable}: its own build installs");
            assert!(
                report.option_groups.contains(&format!("Pack/{other}")),
                "{executable}: the other build is still offered: {:?}",
                report.option_groups
            );
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_russian_readme_places_the_files_it_names()
    {
        // Russian readmes are read in their own code page, but install verbs
        // were known only transliterated ("skopiruyte"). "Скопируйте папку
        // Машина в папку modloader" was not read: the whole wrapper was
        // installed, and with a script the readme went into CLEO beside it.
        let root = test_root("russian_readmes");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            (
                "car.zip",
                vec![
                    ("Pack/Машина/car.dff", "d"),
                    ("Pack/Машина/car.txd", "t"),
                    ("Pack/Readme.txt", "Установка:\nСкопируйте папку \"Машина\" в папку modloader.\n"),
                ],
                "Pack/Машина",
            ),
            (
                "script.zip",
                vec![("Pack/Script.cs", "cs"), ("Pack/Readme.txt", "Переместите файл Script.cs в папку CLEO.\n")],
                "Pack/Script.cs",
            ),
        ];
        for (name, files, named) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &files);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();

            assert_eq!(sources, vec![named], "{name}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn sibling_folders_holding_the_same_files_are_a_choice()
    {
        // `Pack/Chrome/wheels.dff` beside `Pack/Black/wheels.dff` are two
        // versions of one model. Only folders whose names marked a variant
        // (`Option`, `2K`/`4K`, `x86`/`x64`) were a choice; these installed
        // together into one ModLoader folder, where both copies load and which
        // one shows is chance. A readme's "copy Chrome or Black" picked
        // Chrome without offering Black. Folders that only share a readme, or
        // a data file ModLoader merges, are not versions of each other.
        let root = test_root("identical_sibling_folders");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            (
                "wheels.zip",
                vec![("Pack/Chrome/wheels.dff", "a"), ("Pack/Black/wheels.dff", "b"), ("Pack/body.dff", "c")],
                vec!["Pack/Black", "Pack/Chrome"],
            ),
            (
                "cars.zip",
                vec![
                    ("Pack/CarA/a.dff", "a"),
                    ("Pack/CarA/readme.txt", "car a"),
                    ("Pack/CarB/b.dff", "b"),
                    ("Pack/CarB/readme.txt", "car b"),
                ],
                Vec::new(),
            ),
            (
                "handling.zip",
                vec![("Pack/Sport/handling.cfg", "s"), ("Pack/Drift/handling.cfg", "d")],
                Vec::new(),
            ),
        ];
        for (name, files, choice) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &files);

            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");

            let options: Vec<&str> = report.option_groups.iter().map(String::as_str).collect();
            assert_eq!(options, choice, "{name}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
    #[test]
    fn a_package_of_several_graphics_presets_offers_each_as_a_choice()
    {
        // Several ENB or ReShade presets in one package (`Preset Day/`,
        // `Preset Night/`) ship the same file names; they were left out of
        // automatic placement as variants "the option system chooses
        // between", but no option installed anything: choosing `Preset Night`
        // planned nothing, and two ReShade presets were not even offered.
        let root = test_root("graphics_presets");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases: Vec<(&str, &[(&str, &str)], &str, &str)> = vec![
            (
                "Enb.zip",
                &[
                    ("Pack/Preset Day/enbseries.ini", "[day]"),
                    ("Pack/Preset Day/enblocal.ini", "[local]"),
                    ("Pack/Preset Day/enbseries/enbeffect.fx.ini", "day effect"),
                    ("Pack/Preset Night/enbseries.ini", "[night]"),
                    ("Pack/Preset Night/enblocal.ini", "[local]"),
                    ("Pack/Preset Night/enbseries/enbeffect.fx.ini", "night effect"),
                ],
                "Pack/Preset Day",
                "Pack/Preset Night",
            ),
            (
                "ReShade.zip",
                &[
                    ("Pack/Realistic/ReShade.ini", "[realistic]"),
                    ("Pack/Realistic/Realistic.ini", "[preset]"),
                    ("Pack/Vivid/ReShade.ini", "[vivid]"),
                    ("Pack/Vivid/Vivid.ini", "[preset]"),
                ],
                "Pack/Realistic",
                "Pack/Vivid",
            ),
        ];
        for (name, files, first, second) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, files);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            for preset in [first, second]
            {
                assert!(report.option_groups.iter().any(|group| group == preset), "{name}: {preset} is offered: {:?}", report.option_groups);
            }
            let plan_with = |includes: BTreeSet<String>| {
                let options = CommandOptions {
                    game_root: root.clone(),
                    profile: "default".to_string(),
                    includes,
                    excludes: BTreeSet::new(),
                    write_manifest: false,
                };
                return build_install_plan(&report, &options);
            };
            assert!(plan_with(BTreeSet::new()).operations.is_empty(), "{name}: no preset is chosen for the user");
            let chosen = plan_with([second.to_string()].into_iter().collect());
            let sources: Vec<&str> = chosen.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            assert_eq!(sources, vec![second], "{name}: the chosen preset installs");
            assert!(
                chosen.operations.iter().all(|operation| operation.target_root == root),
                "{name}: beside the game executable"
            );
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_the_plugins_folder_installs_the_plugin_there()
    {
        // "Copy IVTrainer.asi into your plugins folder" lost its folder: only
        // `.../plugins` spelled as a path was read as one, so the plugin went
        // to the game root. GTA IV's ASI loaders read plugins/, and Ultimate
        // ASI Loader reads it in every game.
        let root = test_root("plugins_folder_readme");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("trainer.zip");
        write_zip_package(
            &package,
            &[
                ("IVTrainer/IVTrainer.asi", "asi"),
                ("IVTrainer/readme.txt", "Copy IVTrainer.asi into your plugins folder.\n"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.contains("plugins folder"))
            .expect("the copy line is read as an instruction");
        assert_eq!(copy.target.as_deref(), Some("plugins"), "{}", copy.text);

        // CLEO's own plugin folder is not this one.
        let cleo_package = root.join("cleo-plugin.zip");
        write_zip_package(
            &cleo_package,
            &[
                ("Pack/Pack.cleo", "cleo"),
                ("Pack/readme.txt", "Copy Pack.cleo into your cleo_plugins folder.\n"),
            ],
        );
        let report = analyze_package(&cleo_package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let cleo_targets: Vec<Option<&str>> =
            report.readme_instructions.iter().map(|instruction| instruction.target.as_deref()).collect();
        assert!(!cleo_targets.contains(&Some("plugins")), "{cleo_targets:?}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_a_cleo_subfolder_installs_into_that_subfolder()
    {
        // "Copy Pack.cleo into your cleo_plugins folder" installed into CLEO/:
        // the mention of CLEO was read first, and the subfolder CLEO 5 loads
        // plugins from was lost unless the line spelled out CLEO/cleo_plugins.
        let root = test_root("cleo_subfolder_readme");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            ("plugin.zip", "Pack/Pack.cleo", "Copy Pack.cleo into your cleo_plugins folder.\n", "cleo_plugins"),
            ("text.zip", "Pack/Pack.fxt", "Put Pack.fxt in the cleo_text folder.\n", "cleo_text"),
            // "The CLEO plugins" names files; the folder named is CLEO.
            ("files.zip", "Pack/Pack.cleo", "Copy the CLEO plugins into your CLEO folder.\n", "CLEO"),
        ];
        for (name, payload, readme, expected) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &[(payload, "x"), ("Pack/readme.txt", readme)]);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let targets: Vec<Option<&str>> =
                report.readme_instructions.iter().map(|instruction| instruction.target.as_deref()).collect();
            assert!(targets.contains(&Some(expected)), "{readme}: {targets:?}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_folder_a_readme_copies_from_is_not_copied_itself()
    {
        // "2. Copy the models folder from Main to your GTA folder" was read as
        // two copies, `Main/models -> models` and `Main -> Main`. The second
        // overruled the readme's other steps, and the plan copied all of Main
        // into a new Main folder in the game, where nothing loads.
        let root = test_root("copy_from_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("hd.zip");
        write_zip_package(
            &package,
            &[
                ("Main/gta_sa_hd.asi", "asi"),
                ("Main/models/hd.txd", "txd"),
                (
                    "readme.txt",
                    "Installation:\n1. Copy gta_sa_hd.asi to your GTA folder.\n2. Copy the models folder from Main to your GTA folder, overwrite.\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let placements: Vec<(String, PathBuf)> = plan
            .operations
            .iter()
            .map(|operation| (operation.source_root.clone(), operation.target_root.clone()))
            .collect();
        assert!(
            placements.contains(&("Main/gta_sa_hd.asi".to_string(), root.clone())),
            "the plugin goes to the game folder: {placements:?}"
        );
        // San Andreas keeps the originals: models go to the mod's ModLoader
        // folder as `models`, not over the game's own.
        assert!(
            placements.iter().any(|(source, target)| source == "Main/models" && target.ends_with("models")),
            "the models folder stays models: {placements:?}"
        );
        assert!(
            !placements.iter().any(|(_, target)| target.starts_with(root.join("Main"))),
            "nothing lands in a Main folder: {placements:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_lenny_mod_loader_package_installs_into_lml()
    {
        // Lenny's Mod Loader reads each mod's loose files from lml/<mod>/: an
        // install.xml and replacement models and textures (`stream/*.yft`).
        // GTA V declared no loose overlay folder, so the .yft read as archive
        // content for OpenIV and install.xml as a manual placement: a typical
        // LML mod imported with nothing to install.
        let root = test_root("lml_package");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("lml.zip");
        write_zip_package(
            &package,
            &[("lml/CoolMod/install.xml", "<xml/>"), ("lml/CoolMod/stream/car.yft", "yft")],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();

        let manual: Vec<&str> = report.manual_payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert!(manual.is_empty(), "nothing is left to OpenIV or by hand: {manual:?}");
        assert!(!targets.is_empty(), "the mod installs");
        assert!(
            targets.iter().all(|target| target.starts_with(root.join("lml").join("CoolMod"))),
            "{targets:?}"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_gta_iv_loose_texture_replacement_is_copied_into_pc_textures()
    {
        // GTA IV keeps its HUD, font and loading-screen textures loose in
        // pc/textures/, and a mod replacing one ships it at that path. The
        // .wtd fell to the OpenIV rule ("game archive content must be inserted
        // with OpenIV") though no archive is involved, and nothing installed.
        let root = test_root("iv_loose_textures");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("screens.zip");
        write_zip_package(&package, &[("Screens/pc/textures/loadingscreens.wtd", "wtd")]);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        let manual: Vec<&str> = report.manual_payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert!(manual.is_empty(), "no OpenIV step for a loose file: {manual:?}");
        let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();
        assert_eq!(targets, vec![root.join("pc")], "the package's pc/ tree lands on the game's");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_lone_timecyc_installs_into_its_modloader_folder()
    {
        // A timecyc (weather) mod is often its timecyc.dat alone. ModLoader
        // reads it by name from a mod folder, as it reads handling.cfg; but
        // only data files ModLoader merges were recognised loose, so the
        // file was left as a manual placement and the mod installed nothing.
        let root = test_root("lone_timecyc");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("weather.zip");
        write_zip_package(&package, &[("timecyc.dat", "weather"), ("popcycle.dat", "people")]);
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        let manual: Vec<&str> = report.manual_payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert!(manual.is_empty(), "nothing is left to place by hand: {manual:?}");
        let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();
        assert!(!targets.is_empty(), "the mod installs");
        assert!(targets.iter().all(|target| target.starts_with(root.join("modloader"))), "{targets:?}");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_that_says_replace_or_overwrite_places_the_file()
    {
        // "Copy handling.dat to your GTA IV\common\data folder" installed the
        // file; "Replace handling.dat in your GTA IV\common\data folder" and
        // "Overwrite carcols.dat in GTAIV/common/data" were not read as
        // instructions at all, and on GTA IV, with no ModLoader to find a
        // loose data file by name, the mod installed nothing.
        let root = test_root("replace_verbs");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            ("replace.zip", "handling.dat", "Replace handling.dat in your GTA IV\\common\\data folder.\n"),
            ("overwrite.zip", "carcols.dat", "Overwrite carcols.dat in GTAIV/common/data with this file.\n"),
        ];
        for (name, file, readme) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &[(file, "data"), ("readme.txt", readme)]);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let placements: Vec<(String, PathBuf)> = plan
                .operations
                .iter()
                .map(|operation| (operation.source_root.clone(), operation.target_root.clone()))
                .collect();
            assert_eq!(placements, vec![(file.to_string(), root.join("common").join("data"))], "{readme}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_steps_for_players_without_modloader_are_not_applied()
    {
        // A readme offering two methods ("Installation (Mod Loader): copy
        // the folder to modloader" and "Installation (without Mod Loader):
        // replace the files in gta3.img") had its second method applied over
        // the first: the folder went into modloader/<mod>/gta3.img, the
        // archive route for players who do not use ModLoader.
        let root = test_root("without_modloader_section");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("roads.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Pack/readme.txt",
                    "Installation (Mod Loader):\n- copy the \"Better Roads\" folder to modloader\n\nInstallation (without Mod Loader):\n- replace the files in gta3.img\n",
                ),
                ("Pack/Better Roads/road.txd", "t"),
                ("Pack/Better Roads/road.dff", "d"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();

        assert_eq!(targets, vec![root.join("modloader").join("100_roads")], "the ModLoader method applies");
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_naming_one_loader_data_file_keeps_the_rest_of_the_mod_folder()
    {
        // "Copy handling.cfg to your GTA SA data folder" in a handling mod
        // that also ships vehicles.ide narrowed the install to handling.cfg
        // alone: vehicles.ide was dropped from the plan, though ModLoader
        // reads both by name from the mod folder the layout already chose.
        let root = test_root("named_loader_data_file");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            ("copy.zip", "Copy handling.cfg to your GTA SA data folder.\n"),
            ("replace.zip", "Replace handling.cfg in your GTA SA data folder with the one included.\n"),
        ];
        for (name, readme) in cases
        {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[
                    ("Realistic Handling/handling.cfg", "; handling"),
                    ("Realistic Handling/vehicles.ide", "cars"),
                    ("Realistic Handling/readme.txt", readme),
                ],
            );
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            let loader = root.join("modloader");
            let in_loader = plan.operations.iter().all(|operation| operation.target_root.starts_with(&loader));

            assert_eq!(sources, vec!["Realistic Handling"], "{readme}");
            assert!(in_loader, "{readme}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_portuguese_or_spanish_readme_places_the_files_it_names()
    {
        // Spanish and Portuguese are language packs the readme reader knows,
        // but only "copiar", "copie" and "instalar" counted as install verbs.
        // "Coloque o arquivo Script.cs na pasta CLEO" and "Pon la carpeta
        // Coche dentro de modloader" were not read at all: the whole wrapper
        // was installed, the readme copied into CLEO beside the script.
        let root = test_root("portuguese_spanish_readmes");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            (
                "script.zip",
                vec![
                    ("Pack/Script.cs", "cs"),
                    ("Pack/Leia-me.txt", "Coloque o arquivo Script.cs na pasta CLEO.\n"),
                ],
                "Pack/Script.cs",
            ),
            (
                "car.zip",
                vec![
                    ("Pack/Coche/coche.dff", "d"),
                    ("Pack/Coche/coche.txd", "t"),
                    ("Pack/Leeme.txt", "Pon la carpeta \"Coche\" dentro de modloader.\n"),
                ],
                "Pack/Coche",
            ),
        ];
        for (name, files, named) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &files);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();

            assert_eq!(sources, vec![named], "{name}");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_step_a_readme_offers_is_offered_in_every_readme_language()
    {
        // "If you want, copy the Night folder" and "(Optional) Copy the Night
        // folder" offer the folder instead of installing it. The phrases were
        // English only: once Portuguese, Spanish and Russian install steps
        // were read, "Se quiser, coloque a pasta Night ...", "Si quieres, pon
        // la carpeta Night ..." and "(Необязательно) скопируйте папку Night
        // ..." installed the extra beside the main folder.
        let root = test_root("offered_steps_languages");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let readmes = [
            ("pt.zip", "Coloque a pasta Main na pasta modloader.\nSe quiser, coloque a pasta Night na pasta modloader.\n"),
            ("es.zip", "Pon la carpeta Main en modloader.\nSi quieres, pon la carpeta Night en modloader.\n"),
            ("ru.zip", "Скопируйте папку Main в modloader.\nПо желанию скопируйте папку Night в modloader.\n"),
            ("pt_opt.zip", "Coloque a pasta Main na pasta modloader.\n(Opcional) Coloque a pasta Night na pasta modloader.\n"),
            ("ru_opt.zip", "Скопируйте папку Main в modloader.\n(Необязательно) скопируйте папку Night в modloader.\n"),
        ];
        for (name, readme) in readmes
        {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[("Pack/readme.txt", readme), ("Pack/Main/road.dff", "m"), ("Pack/Night/lamp.dff", "n")],
            );
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();

            assert_eq!(sources, vec!["Pack/Main"], "{name}: the offered folder is not installed");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_that_rejects_modloader_is_heeded_in_every_readme_language()
    {
        // "not compatible with ModLoader" and "do not use ModLoader" place a
        // package in the game tree instead of a ModLoader folder, but the
        // phrases were English only. "não é compatível com o ModLoader", "no
        // es compatible con ModLoader" and "не совместим с ModLoader" left the
        // package in modloader/, which its author said it does not work from.
        let root = test_root("modloader_veto_languages");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let readmes = [
            ("pt.zip", "Extraia os arquivos na pasta do GTA SA (não é compatível com o ModLoader).\n"),
            ("es.zip", "Extrae los archivos en la carpeta del GTA SA (no es compatible con ModLoader).\n"),
            ("ru.zip", "Распакуйте файлы в папку с игрой (не совместим с ModLoader).\n"),
        ];
        for (name, readme) in readmes
        {
            let package = root.join(name);
            write_zip_package(
                &package,
                &[
                    ("Readme.txt", readme),
                    ("FirstPerson.asi", "asi"),
                    ("FirstPerson.ini", "ini"),
                    ("data/fonts/fp_font.dat", "dat"),
                ],
            );
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let strategies: Vec<&str> = report
                .install_candidates
                .iter()
                .map(|candidate| candidate.target_strategy.as_str())
                .collect();

            assert!(!strategies.is_empty(), "{name}: the payload is planned");
            assert!(
                strategies.iter().all(|strategy| !strategy.contains("modloader")),
                "{name}: the readme veto removes every loader root: {strategies:?}"
            );
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_cleo_plugin_goes_where_the_installed_cleo_loads_it()
    {
        // `.cleo` plugins always went to CLEO/cleo_plugins, CLEO 5's folder.
        // CLEO 4 loads plugins only from CLEO/ itself, so on a CLEO 4 game the
        // plugin never loaded and every script needing it failed. CLEO 5
        // still reads CLEO/ as its legacy location, but keeps cleo_plugins
        // as its own; a game without CLEO yet gets CLEO 5's layout.
        let cases = [
            ("cleo4", vec!["CLEO.asi", "CLEO/cleo_text/x.fxt"], vec!["CLEO"]),
            ("cleo5", vec!["cleo.asi", "CLEO/cleo_plugins/SA.Math.cleo"], vec!["CLEO", "cleo_plugins"]),
            ("none", Vec::new(), vec!["CLEO", "cleo_plugins"]),
        ];
        for (name, installed, expected) in cases
        {
            let root = test_root(&format!("cleo_plugin_target_{name}"));
            fs::write(root.join("gta_sa.exe"), b"exe")
                .expect("the test fixture is created before this assertion reads it");
            for file in installed
            {
                let path = root.join(file);
                fs::create_dir_all(path.parent().expect("a fixture file has a folder"))
                    .expect("the test fixture is created before this assertion reads it");
                fs::write(&path, b"installed").expect("the test fixture is created before this assertion reads it");
            }
            let package = root.join("plugin.zip");
            write_zip_package(&package, &[("IniFiles.cleo", "plugin")]);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let targets: Vec<PathBuf> = plan.operations.iter().map(|operation| operation.target_root.clone()).collect();
            let expected_target = expected.iter().fold(root.clone(), |path, part| path.join(part));

            assert_eq!(targets, vec![expected_target], "{name}");
            fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        }
    }

    #[test]
    fn a_step_naming_two_files_installs_both()
    {
        // "Put bmyst.dff and bmyst.txd in gta3.img" and "Replace infernus.dff
        // and infernus.txd" name two files, but a step whose target the list
        // reader could not place fell back to one instruction for its first
        // file, and the plan narrowed the install to it: the model went in
        // without its texture.
        let root = test_root("step_naming_two_files");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let cases = [
            (
                "skin.zip",
                "Skin/readme.txt",
                "Put bmyst.dff and bmyst.txd in gta3.img using IMG Tool.\n",
                ["Skin/bmyst.dff", "Skin/bmyst.txd"],
            ),
            (
                "car.zip",
                "Infernus/readme.txt",
                "Installation:\n1. Open gta3.img with IMG Tool 2.0\n2. Replace infernus.dff and infernus.txd\n3. Rebuild the archive\n",
                ["Infernus/infernus.dff", "Infernus/infernus.txd"],
            ),
        ];
        for (name, readme_path, readme, files) in cases
        {
            let package = root.join(name);
            write_zip_package(&package, &[(readme_path, readme), (files[0], "d"), (files[1], "t")]);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let mut sources: Vec<&str> = plan.operations.iter().map(|operation| operation.source_root.as_str()).collect();
            sources.sort_unstable();

            assert_eq!(sources, files.to_vec(), "{name}: both files install");
        }
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_cleo_distribution_keeps_its_own_plugin_layout()
    {
        // CLEO 4 itself ships its plugins as `cleo/IniFiles.cleo`, but every
        // `.cleo` was sent to CLEO/cleo_plugins, CLEO 5's folder: installed on
        // a game without CLEO, CLEO 4 then never loaded its own plugins. And on
        // a CLEO 4 game the rule for that game moved CLEO 5's own plugins out
        // of cleo_plugins, though the package replaces that CLEO with CLEO 5.
        let cases = [
            (
                "cleo4_on_none",
                Vec::new(),
                vec![("CLEO.asi", "cleo4"), ("cleo/IniFiles.cleo", "p"), ("cleo/IntOperations.cleo", "p")],
                ("cleo/IniFiles.cleo", vec!["CLEO", "IniFiles.cleo"]),
            ),
            (
                "cleo5_on_cleo4",
                vec!["CLEO.asi", "CLEO/cleo_text/x.fxt"],
                vec![("cleo.asi", "cleo5"), ("cleo/cleo_plugins/SA.IniFiles.cleo", "p"), ("cleo/.cleo_config.ini", "c")],
                ("cleo/cleo_plugins/SA.IniFiles.cleo", vec!["CLEO", "cleo_plugins", "SA.IniFiles.cleo"]),
            ),
        ];
        for (name, installed, package_files, (plugin, expected)) in cases
        {
            let root = test_root(&format!("cleo_distribution_{name}"));
            fs::write(root.join("gta_sa.exe"), b"exe")
                .expect("the test fixture is created before this assertion reads it");
            for file in installed
            {
                let path = root.join(file);
                fs::create_dir_all(path.parent().expect("a fixture file has a folder"))
                    .expect("the test fixture is created before this assertion reads it");
                fs::write(&path, b"installed").expect("the test fixture is created before this assertion reads it");
            }
            let package = root.join("cleo.zip");
            write_zip_package(&package, &package_files);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = build_install_plan(&report, &options);
            let landed: Vec<PathBuf> = plan
                .operations
                .iter()
                .filter_map(|operation| {
                    let source = operation.source_root.trim_end_matches('/');
                    let relative = if plugin == source
                    {
                        plugin.rsplit('/').next()
                    }
                    else
                    {
                        plugin.strip_prefix(&format!("{source}/"))
                    };
                    return relative.map(|relative| operation.target_root.join(relative));
                })
                .collect();
            let expected_path = expected.iter().fold(root.clone(), |path, part| path.join(part));

            assert_eq!(landed, vec![expected_path], "{name}");
            fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        }
    }
/// Fixture values: the analysis under judgment is what these name.
const SAMPLE_LEVELS_02: usize = 5;
const SAMPLE_TWO_02: usize = 2;
const SAMPLE_THREE_02: usize = 3;

    #[test]
    fn declared_metadata_is_read_from_the_package()
    {
        let root = test_root("package_metadata");
        let package = root.join("metadata.zip");
        write_zip_package(
            &package,
            &[
                (
                    "fabric.mod.json",
                    r#"{"id":"examplemod","name":"Example","version":"1.2.3",
                        "depends":{"fabric-api":"*"},"breaks":{"badmod":"*"}}"#,
                ),
                ("example/data.txt", "payload"),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert_eq!(report.package_metadata.len(), 1);
        let metadata = &report.package_metadata[0];
        assert_eq!(metadata.id.as_deref(), Some("examplemod"));
        assert_eq!(metadata.version.as_deref(), Some("1.2.3")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(
            metadata
                .dependencies
                .iter()
                .any(|dependency| dependency.id == "fabric-api" && dependency.kind == "requires")
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn uncovered_archive_assets_are_reported_as_manual_payloads()
    {
        let root = test_root("manual_payloads");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("img.zip");
        write_zip_package(
            &package,
            &[
                ("radar.img", "img"),
                ("plugins/NoCursorEscape.asi", "asi"),
                ("README.txt", "Drop the img into the game."),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");

        assert_eq!(report.manual_payloads.len(), 1);
        assert_eq!(report.manual_payloads[0].path, "radar.img");
        assert_eq!(report.manual_payloads[0].tool, "OpenIV");
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn gta_iv_update_overlay_archives_install_instead_of_waiting_for_openiv()
    {
        // Fusion Fix ships its own archives under update/; reporting them as
        // OpenIV steps left every profile with a half-installed Fusion Fix.
        let root = test_root("update_overlay");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("fusionfix.zip");
        write_zip_package(
            &package,
            &[
                ("plugins/GTAIV.EFLC.FusionFix.asi", "asi"),
                ("update/common/data/hud.dat", "dat"),
                ("update/GTAIV.EFLC.FusionFix/GTAIV.EFLC.FusionFix.img", "img"),
                ("update/GTAIV.EFLC.FusionFix/IV/GTAIV.FusionFix.img", "img"),
                ("update/pc/textures/skydome.wtd", "wtd"),
                ("update/Fixes/Install.oiv", "oiv"),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let manual: Vec<&str> = report
            .manual_payloads
            .iter()
            .map(|payload| payload.path.as_str())
            .collect();
        assert_eq!(
            manual,
            vec!["update/Fixes/Install.oiv"],
            "only the OpenIV package is a tool step"
        );

        let options = crate::prelude::CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let target_of = |source: &str| {
            return plan
                .operations
                .iter()
                .find(|operation| operation.source_root == source)
                .map(|operation| (operation.target_root.clone(), operation.target_kind));
        };
        let sources: Vec<&str> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.as_str())
            .collect();
        let update = root.join("update");
        assert_eq!(
            target_of("update/GTAIV.EFLC.FusionFix"),
            Some((
                update.join("GTAIV.EFLC.FusionFix"),
                crate::prelude::TargetKind::DirectManaged
            )),
            "Fusion Fix's archives land in its update/ folder: {sources:?}"
        );
        assert_eq!(
            target_of("update/pc/textures"),
            Some((
                update.join("pc").join("textures"),
                crate::prelude::TargetKind::DirectManaged
            )),
            "a loose texture keeps its update/pc/textures path"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_vulkan_runtime_beside_a_d3d9_proxy_is_a_bootstrap_step()
    {
        // Fusion Fix ships vulkan.dll beside its d3d9.dll; the proxy loads it
        // from the game root. It was reported as an unplaceable manual file.
        let root = test_root("vulkan_runtime");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("proxy.zip");
        write_zip_package(
            &package,
            &[
                ("d3d9.dll", "proxy"),
                ("vulkan.dll", "runtime"),
                ("plugins/GTAIV.EFLC.FusionFix.asi", "asi"),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(
            report.manual_payloads.is_empty(),
            "the runtime is placed, not left as a manual step"
        );
        let options = crate::prelude::CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = crate::prelude::build_install_plan(&report, &options);
        let vulkan = plan
            .operations
            .iter()
            .find(|operation| operation.source_root == "vulkan.dll")
            .fixture("the runtime has an install operation");
        assert_eq!(vulkan.target_kind, crate::prelude::TargetKind::Bootstrap);
        assert_eq!(vulkan.target_root, root);
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }


    #[test]
    fn xlive_and_dxgi_proxies_are_bootstrap_steps()
    {
        // A proxy the executable loads is the runtime layer, installed only as
        // a bootstrap step. XLiveLess replaces GTA IV's `xlive.dll`, and
        // ReShade for DirectX 10-12 games is `dxgi.dll`; neither was listed
        // (only `xliveless.dll` and ENB's `d3d11.dll` were), so a run copied
        // them as ordinary mod files and its cleanup took them away again.
        for (exe, proxy) in xlive_and_dxgi_proxies_are_bootstrap_steps_cases()
        {
            let root = test_root(&format!("proxy_{proxy}"));
            fs::write(root.join(exe), b"exe").fixture("write the game");
            let package = root.join("proxy.zip");
            write_zip_package(&package, &[(proxy, "proxy"), ("readme.txt", "notes")]);

            let report = analyze_package(&package, &root).fixture("analyze");
            let options = crate::prelude::CommandOptions {
                game_root: root.clone(),
                profile: "default".to_string(),
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            let plan = crate::prelude::build_install_plan(&report, &options);
            let operation = plan
                .operations
                .iter()
                .find(|operation| operation.source_root.eq_ignore_ascii_case(proxy))
                .fixture("the proxy has an install operation");
            assert_eq!(operation.target_kind, crate::prelude::TargetKind::Bootstrap, "{proxy}");
            remove_directory_if_exists(&root).fixture("remove fixture");
        }
    }


    /// Cases for `xlive_and_dxgi_proxies_are_bootstrap_steps`, declared apart from the logic that reads them.
    fn xlive_and_dxgi_proxies_are_bootstrap_steps_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("GTAIV.exe", "xlive.dll"), ("GTA5.exe", "dxgi.dll")];
    }
    #[test]
    fn folders_shipping_the_same_file_names_are_alternatives()
    {
        let roots = BTreeMap::from([
            (
                "a".to_string(),
                shared_candidate("Main Files/common", &["handling.cfg"]),
            ),
            (
                "b".to_string(),
                shared_candidate("Minimal Edition/common", &["handling.cfg"]),
            ),
            (
                "c".to_string(),
                shared_candidate("IV/common", &["handling.cfg"]),
            ),
        ]);

        let mut state = EntryClassificationState::default();
        super::mark_shared_payload_options(&roots, &["iv"], &mut state);

        assert!(state.option_roots.contains("Main Files/common"));
        // A candidate inside a marked family folder is represented by the
        // family folder itself, so one include covers its whole tree.
        assert!(state.option_roots.contains("Minimal Edition"));
        assert!(
            !state.option_roots.contains("IV/common"),
            "adapter variant folders are cumulative, not alternatives"
        );
        assert!(
            state
                .context_hints
                .iter()
                .any(|hint| hint.contains("alternatives"))
        );
    }

    #[test]
    fn a_file_name_subset_is_an_overlay_unless_it_names_an_edition()
    {
        let overlay = BTreeMap::from([
            (
                "main".to_string(),
                shared_candidate("Storyline Improvement", &["a.txd", "b.txd", "c.txd"]),
            ),
            (
                "bonus".to_string(),
                shared_candidate(".Bonus/Upscaled", &["a.txd", "b.txd"]),
            ),
        ]);
        let mut state = EntryClassificationState::default();
        super::mark_shared_payload_options(&overlay, &[], &mut state);
        assert!(!state.option_roots.contains(".Bonus"));
        let editions = BTreeMap::from([
            (
                "main".to_string(),
                shared_candidate("Main Files/common", &["a.txd", "b.txd", "c.txd"]),
            ),
            (
                "edition".to_string(),
                shared_candidate("Minimal Edition/common", &["a.txd"]),
            ),
        ]);
        let mut edition = EntryClassificationState::default();
        super::mark_shared_payload_options(&editions, &[], &mut edition);
        assert!(
            edition.option_roots.contains("Minimal Edition"),
            "a reduced edition is an alternative, not an overlay"
        );
    }

    #[test]
    fn sibling_resolution_folders_are_mutually_exclusive_options()
    {
        let root = test_root("variant_resolution_folders");
        let package = root.join("variants.zip");
        write_zip_package(
            &package,
            &[
                ("720p/My Mod/data/fonts.dat", "small"),
                ("1080p/My Mod/data/fonts.dat", "large"),
            ],
        );

        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(report.option_groups.contains(&"720p".to_string()));
        assert!(report.option_groups.contains(&"1080p".to_string()));
        assert!(
            report
                .context_hints
                .iter()
                .any(|hint| hint.contains("mutually exclusive variant folders"))
        );

        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.is_empty(),
            "a choice between variants must not install every variant"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn sibling_runtime_versions_are_one_family_but_unrelated_folders_are_not()
    {
        assert_eq!(
            variant_family_key("AsiVersion"),
            variant_family_key("WrapperVersion")
        );
        assert_eq!(
            variant_family_key("Loadscreens 2K Definitive"),
            variant_family_key("Loadscreens 4K Definitive")
        );
        assert!(variant_family_key("models").is_none());
        assert!(variant_family_key("Proper Fixes").is_none());
    }

    #[test]
    fn goal_and_quantity_tiers_are_one_family()
    {
        let less = variant_family_key("For Less Mods");
        let more = variant_family_key("For More Mods");
        assert_eq!(less, more);
        let low_quantity = variant_family_key("0,1x traffic");
        let high_quantity = variant_family_key("5x traffic 5x peds");
        assert_eq!(low_quantity, high_quantity);
        assert_eq!(low_quantity, variant_family_key("Stock Traffic (Means Gta base)"));
        let default_density = variant_family_key("Default Trash Density");
        assert_eq!(default_density, variant_family_key("More Trash Density"));
        assert_eq!(default_density, variant_family_key("Remove All Trash"));
    }

    #[test]
    fn manual_install_and_tool_installer_are_one_delivery_choice()
    {
        let manual = variant_family_key("Manual install");
        assert_eq!(manual, variant_family_key("OIV installer"));
        assert_eq!(manual, Some("kind:install-mode".to_string()));
        assert!(variant_family_key("Screenshots").is_none());
    }

    #[test]
    fn readme_prose_install_options_become_option_folders()
    {
        let root = test_root("readme_install_options");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("lights.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "File contains two main different install options, HPS (4139 lights) and LED (4421 lights).\n",
                ),
                ("Set/HPS Lights/a.dat", "hps"),
                ("Set/LED Lights/b.dat", "led"),
                ("Other/Alpha/x.dat", "alpha"),
                ("Other/Beta/y.dat", "beta"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(report.option_groups.iter().any(|option| option == "Set/HPS Lights"));
        assert!(report.option_groups.iter().any(|option| option == "Set/LED Lights"));
        assert!(!report.option_groups.iter().any(|option| option == "Other/Alpha"));
        assert!(!report.option_groups.iter().any(|option| option == "Other/Beta"));
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }
    #[test]
    fn readme_fuses_multiline_install_paragraph_context()
    {
        let root = test_root("readme_multiline_context");
        let package = root.join("multiline.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Installation:\nCopy the files.\nDestination: CLEO folder.",
                ),
                ("scripts/gravityfix.cs", "script"),
            ],
        );

        let report = analyze_package(&package, &root).fixture("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.readme_instructions.len(), 1);
        let copy = report
            .readme_instructions
            .iter()
            .find(|instruction| matches!(instruction.action, ReadmeAction::Copy))
            .fixture("the test fixture is created before this assertion reads it");
        assert_eq!(copy.source.as_deref(), Some("scripts"));
        assert_eq!(copy.target.as_deref(), Some("CLEO"));
        assert!(copy.normalized_text.contains("destination cleo folder"));
        assert!(copy.confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "scripts");
        assert_eq!(plan.operations[0].target_root, root.join("CLEO"));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_maps_loose_model_files_to_modloader_gta3_img()
    {
        let root = test_root("readme_loose_models");
        let package = root.join("vehicle.zip");
        write_zip_package(
            &package,
            &[
                ("README.txt", "Copy the files into gta3.img."),
                ("models/infernus.dff", "model"),
                ("models/infernus.txd", "texture"),
            ],
        );

        let report = analyze_package(&package, &root).fixture("the test fixture is created before this assertion reads it");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);

        assert_eq!(report.readme_instructions.len(), 1);
        let instruction = &report.readme_instructions[0];
        assert_eq!(instruction.source.as_deref(), Some("models"));
        // The analysis names the mod's own gta3.img; the plan resolves it to
        // the mod's ModLoader folder (the one every other root of it uses).
        assert_eq!(
            instruction.target.as_deref(),
            Some(crate::planning::PACKAGE_GTA3_IMG_TARGET)
        );
        assert!(instruction.confidence >= REVIEW_CONFIDENCE_ASSERTION);
        assert_eq!(plan.operations.len(), 1);
        assert_eq!(plan.operations[0].source_root, "models");
        assert_eq!(
            plan.operations[0].target_root,
            root.join("modloader")
                .join(crate::settings::modloader_folder_name(&plan.package_id))
                .join("gta3.img")
        );
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_readme_gta3_img_copy_lands_in_the_mods_own_loader_folder()
    {
        // The target was fixed at analysis time from the analysed path's
        // name. Re-analysing the library copy (an option change, a nested
        // archive) names it `source`, so every such mod shared one
        // modloader/source/gta3.img, apart from its own ModLoader folder.
        let root = test_root("readme_gta3_library_copy");
        let package = root.join("source");
        fs::create_dir_all(package.join("models")).fixture("create fixture");
        fs::write(package.join("README.txt"), "Copy the files into gta3.img.").fixture("write fixture");
        fs::write(package.join("models").join("infernus.dff"), b"model").fixture("write fixture");
        fs::write(package.join("models").join("infernus.txd"), b"texture").fixture("write fixture");
        let report = analyze_package(&package, &root).fixture("analyze");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let plan = build_install_plan_with_id(&report, &options, Some("vehicle"));

        let loader = root
            .join("modloader")
            .join(crate::settings::modloader_folder_name("vehicle"));
        assert_eq!(plan.operations.len(), 1, "{:#?}", describe_plan(&plan));
        assert_eq!(plan.operations[0].target_root, loader.join("gta3.img"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn deep_analysis_reports_nested_archive_shape()
    {
        let root = test_root("deep_nested_shape");
        let inner = root.join("inner.zip");
        write_zip_package(&inner, &[("CLEO/nested.cs", "script")]);
        let inner_bytes = fs::read(&inner).fixture("the test fixture is created before this assertion reads it");
        let outer = root.join("outer.zip");
        write_zip_package_bytes(&outer, &[("mods/inner.zip", &inner_bytes)]);

        let shallow = analyze_package(&outer, &root).fixture("the test fixture is created before this assertion reads it");
        assert!(shallow.nested.is_empty());

        let deep = analyze_package_with_options(
            &outer,
            &root,
            AnalyzeOptions {
                deep: true,
            },
        )
        .fixture("the test fixture is created before this assertion reads it");
        assert_eq!(deep.nested.len(), 1);
        assert_eq!(deep.nested[0].path, "mods/inner.zip");
        assert_eq!(deep.nested[0].depth, 1);
        assert_eq!(deep.nested[0].shape, PackageShape::CleoPackage);
        assert_eq!(deep.nested[0].entry_count, 1);
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn deep_analysis_stops_at_the_depth_cap()
    {
        let root = test_root("deep_depth_cap");
        let payload_zip = root.join("leaf.zip");
        write_zip_package(&payload_zip, &[("CLEO/leaf.cs", "script")]);
        let mut payload = fs::read(&payload_zip).fixture("the test fixture is created before this assertion reads it");
        for level in 0..SAMPLE_LEVELS_02
        {
            let wrapper = root.join(format!("layer-{level}.zip"));
            let name = format!("layer-{level}.zip");
            write_zip_package_bytes(&wrapper, &[(name.as_str(), &payload)]);
            payload = fs::read(&wrapper).fixture("the test fixture is created before this assertion reads it");
        }
        let outer = root.join("deepest.zip");
        fs::write(&outer, &payload).fixture("the test fixture is created before this assertion reads it");

        let report = analyze_package_with_options(
            &outer,
            &root,
            AnalyzeOptions {
                deep: true,
            },
        )
        .fixture("the test fixture is created before this assertion reads it");
        // Layers 1..=3 are inspected; the fourth is past the cap.
        assert_eq!(report.nested.len(), super::DEEP_INSPECT_MAX_DEPTH);
        assert!(report.nested.iter().all(|info| info.depth <= super::DEEP_INSPECT_MAX_DEPTH));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn detected_option_sources_lists_optional_folders()
    {
        let root = test_root("detected_options");
        let package = root.join("options");
        fs::create_dir_all(package.join("Optional").join("Extra"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(package.join("data"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(package.join("Optional").join("Extra").join("x.txd"), "texture")
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(package.join("data").join("handling.cfg"), "handling")
            .fixture("the test fixture is created before this assertion reads it");
        let report = analyze_package(&package, &root).fixture("the test fixture is created before this assertion reads it");
        assert!(report.option_groups.iter().any(|option| option.to_ascii_lowercase().contains("optional")));
        let sources = detected_option_sources(&report);
        assert!(sources.iter().any(|source| source.to_ascii_lowercase().contains("optional")));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    }

    fn shared_candidate(source: &str, files: &[&str]) -> InstallCandidate
    {
        return InstallCandidate {
            source_root: source.to_string(),
            target_strategy: "modloader/<mod>".to_string(),
            file_count: files.len(),
            total_bytes: 1,
            component_paths: BTreeSet::new(),
            notes: BTreeSet::new(),
            file_paths: files
                .iter()
                .map(|file| format!("{source}/{file}"))
                .collect(),
        };
    }

    fn analyze_package_error(package: &Path, root: &Path) -> AppError
    {
        return analyze_package(package, root)
            .map(|_| ())
            .expect_err("test package should fail analysis");
    }

    fn write_zip_package_bytes(path: &Path, entries: &[(&str, &[u8])])
    {
        let file = fs::File::create(path).fixture("the test fixture is created before this assertion reads it");
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, bytes) in entries
        {
            zip.start_file(*name, options).fixture("the test fixture is created before this assertion reads it");
            zip.write_all(bytes).fixture("the test fixture is created before this assertion reads it");
        }
        zip.finish().fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn add_on_and_replace_choices_are_mutually_exclusive_options()
    {
        let root = test_root("addon_replace_options");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("car.zip");
        write_zip_package(
            &package,
            &[
                ("[Add-On]/update/x64/dlcpacks/bc/dlc.rpf", "archive"),
                ("[Add-On]/Readme.txt", "notes"),
                ("[Replace]/osiris.yft", "model"),
                ("[Replace]/ENG Readme.txt", "notes"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.contains("Add-On")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.contains("Replace")),
            "options: {options:?}"
        );
        let archive = report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with("bc/dlc.rpf"))
            .fixture("the add-on archive is a manual payload");
        assert!(archive.reason.contains("dlclist.xml"));
        // Documentation inside a choice folder is not a payload.
        assert!(
            !report
                .manual_payloads
                .iter()
                .any(|payload| payload.path.to_ascii_lowercase().ends_with("readme.txt"))
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn wrapped_add_on_and_replace_folders_are_options()
    {
        let root = test_root("wrapped_addon_options");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("wrapped-car.zip");
        write_zip_package(
            &package,
            &[
                ("2017 Ford GT/ADD-ON/Files/dlc.rpf", "archive"),
                ("2017 Ford GT/REPLACE/Files/bullet.yft", "model"),
                ("2017 Ford GT/TEMPLATE/template.jpg", "image"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("ADD-ON")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("REPLACE")),
            "options: {options:?}"
        );
        // The image in TEMPLATE is documentation, not a payload.
        assert!(
            !report
                .manual_payloads
                .iter()
                .any(|payload| payload.path.to_ascii_lowercase().ends_with(".jpg"))
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_lines_describing_payloads_are_attached_as_evidence()
    {
        let root = test_root("payload_evidence");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("sound-pack.zip");
        write_zip_package(
            &package,
            &[
                ("RSE5.3_StandardFull.oiv", "archive"),
                ("Fivem Files/RESIDENT.rpf", "archive"),
                ("Other Files/thing.dat", "data"),
                (
                    "Readme.txt",
                    "RSE5.3_StandardFull.oiv => Full Mod\n\
                     Fivem Files Folder => Files necessary for operation in Fivem\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let evidence = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("payload {suffix} is listed"))
                .readme_evidence
                .clone()
        };
        let full_mod = evidence("RSE5.3_StandardFull.oiv").fixture("the oiv has evidence");
        assert!(full_mod.contains("Full Mod"), "evidence: {full_mod}");
        let fivem = evidence("RESIDENT.rpf").fixture("the folder description applies");
        assert!(fivem.contains("Fivem"), "evidence: {fivem}");
        assert!(
            evidence("thing.dat").is_none(),
            "an undescribed payload gets no evidence"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn single_player_and_fivem_folders_are_options()
    {
        let root = test_root("installation_modes");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("modes-car.zip");
        write_zip_package(
            &package,
            &[
                ("765ltv2/FiveM/765lt/stream/765lt.yft", "model"),
                ("765ltv2/SP - OIV/765lt.oiv", "archive"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("FiveM")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("SP - OIV")),
            "options: {options:?}"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_tables_describing_payload_choices_become_insights()
    {
        let root = test_root("readme_choice");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("choice.zip");
        write_zip_package(
            &package,
            &[
                ("RSE5.3_StandardFull.oiv", "archive"),
                ("RSE5.3_OnlySound_NoMeta.oiv", "archive"),
                (
                    "Readme.txt",
                    "RSE5.3_StandardFull.oiv => Full Mod\n\
                     RSE5.3_OnlySound_NoMeta.oiv => Only Sound Version (no meta files edit)\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let insight = report
            .readme_insights
            .iter()
            .find(|insight| insight.rule_id == "readme.choice-table")
            .fixture("the described choice is an insight");
        assert!(insight.detail.contains("StandardFull"));
        assert!(insight.detail.contains("OnlySound"));
        assert_eq!(insight.source_readme, "Readme.txt");

        // Two described files without choice wording are a table, not a choice.
        let plain = root.join("plain.zip");
        write_zip_package(
            &plain,
            &[
                ("a.dat", "x"),
                ("b.dat", "y"),
                ("Readme.txt", "a.dat => first data file\nb.dat => second data file\n"),
            ],
        );
        let report = analyze_package(&plain, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(
            !report
                .readme_insights
                .iter()
                .any(|insight| insight.rule_id == "readme.choice-table")
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }


    #[test]
    fn a_config_beside_its_plugin_follows_it()
    {
        let root = test_root("plugin_config_sibling");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("zlp.zip");
        write_zip_package(
            &package,
            &[
                ("ZolikaPatch.asi", "plugin"),
                ("ZolikaPatch.ini", "[Options]"),
                ("ZolikaPatch.toml", "Option = true"),
                ("unrelated.ini", "[Other]"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        for config in a_config_beside_its_plugin_follows_it_cases()
        {
            assert!(
                report
                    .install_candidates
                    .iter()
                    .any(|candidate| candidate
                        .file_paths
                        .iter()
                        .any(|path| path == config)),
                "{config} is part of the plan"
            );
            assert!(
                !report
                    .manual_payloads
                    .iter()
                    .any(|payload| payload.path == config),
                "{config} is not a manual step"
            );
        }
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }


    /// Cases for `a_config_beside_its_plugin_follows_it`, declared apart from the logic that reads them.
    fn a_config_beside_its_plugin_follows_it_cases() -> Vec<&'static str>
    {
        return vec!["ZolikaPatch.ini", "ZolikaPatch.toml"];
    }
    #[test]
    fn replace_only_vehicle_delivery_is_explained()
    {
        let root = test_root("replace_only_vehicle");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let replace_only = root.join("replace-only.zip");
        write_zip_package(
            &replace_only,
            &[("[Replace]/vehicles.meta", "<xml/>")],
        );
        let report = analyze_package(&replace_only, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(
            report
                .context_hints
                .iter()
                .any(|hint| hint.contains("replace-only")),
            "{:?}",
            report.context_hints
        );

        let both = root.join("both.zip");
        write_zip_package(
            &both,
            &[
                ("Car/[Replace]/vehicles.meta", "<xml/>"),
                ("Car/[Add-On]/dlc.rpf", "PK"),
            ],
        );
        let report = analyze_package(&both, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(
            !report
                .context_hints
                .iter()
                .any(|hint| hint.contains("replace-only")),
            "a package shipping both deliveries needs no hint: {:?}",
            report.context_hints
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn naturalvision_style_parts_and_addon_pairs_are_classified()
    {
        // Real shape: NaturalVision Evolved (E:/Mods/Gta 5/Graphics): a
        // two-part installer where the parts are cumulative, and Optional
        // Add-Ons holding INSTALL/UNINSTALL .oiv pairs, with entry-level
        // choices such as trash density.
        let root = test_root("naturalvision_shape");
        fs::write(root.join("GTA5.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("nve.zip");
        write_zip_package(
            &package,
            &[
                ("NV Installer - PART ONE.oiv", "PK"),
                ("NV Installer - PART TWO.oiv", "PK"),
                (
                    "Optional Add-Ons/13. Darker Nights/INSTALL - Darker Nights.oiv",
                    "PK",
                ),
                (
                    "Optional Add-Ons/13. Darker Nights/UNINSTALL - Darker Nights.oiv",
                    "PK",
                ),
                (
                    "Optional Add-Ons/12. Trash Modifier/Default Trash Density/INSTALL - Default Trash Density.oiv",
                    "PK",
                ),
                (
                    "Optional Add-Ons/12. Trash Modifier/More Trash Density/INSTALL - More Trash Density.oiv",
                    "PK",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let payload = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
                .fixture("payload is listed")
        };
        let part_one = payload("PART ONE.oiv");
        let part_two = payload("PART TWO.oiv");
        assert_eq!(part_one.tool, "OpenIV");
        assert_eq!(part_two.tool, "OpenIV");
        assert!(
            part_one.choice_group.is_none() && part_two.choice_group.is_none(),
            "installer parts are cumulative, not a choice"
        );
        assert_eq!(payload("INSTALL - Darker Nights.oiv").tool, "OpenIV");
        assert_eq!(payload("UNINSTALL - Darker Nights.oiv").tool, "uninstall");
        assert_eq!(payload("INSTALL - Default Trash Density.oiv").tool, "OpenIV");
        assert_eq!(payload("INSTALL - More Trash Density.oiv").tool, "OpenIV");
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.contains("Default Trash Density"))
                && report
                    .option_groups
                    .iter()
                    .any(|option| option.contains("More Trash Density")),
            "the density folders are one level choice: {:?}",
            report.option_groups
        );
        assert!(
            report
                .option_groups
                .iter()
                .any(|option| option.contains("Optional Add-Ons")),
            "{:?}",
            report.option_groups
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    fn write_zip_package(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).fixture("the test fixture is created before this assertion reads it");
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, text) in entries
        {
            zip.start_file(*name, options).fixture("the test fixture is created before this assertion reads it");
            zip.write_all(text.as_bytes()).fixture("the test fixture is created before this assertion reads it");
        }
        zip.finish().fixture("the test fixture is created before this assertion reads it");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }

    #[test]
    fn drivev_style_package_separates_install_uninstall_and_destinations()
    {
        // Real shape: E:/Mods/Gta 5/gameplay/ab5ad3-DriveV 7.0 — an Install
        // and Uninstall OpenIV package, a FiveM resource folder, and Optional
        // Traffic Edits holding the game's originals under Uninstall/. The
        // readme gives the archive destination for the traffic files.
        let root = test_root("drivev_shape");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("drivev.zip");
        write_zip_package(
            &package,
            &[
                ("Install.oiv", "PK"),
                ("Uninstall.oiv", "PK"),
                ("FiveM/vehicles.meta", "<xml/>"),
                ("FiveM/__resource.lua", "resource"),
                ("Optional Traffic Edits/popcycle.dat", "traffic"),
                (
                    "Optional Traffic Edits/Uninstall/popcycle.dat",
                    "original",
                ),
                (
                    "Installation readme.txt",
                    "Optional Traffic Edits installation path : Mods/Update/update.rpf/common/data/
",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let payload = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
        };
        assert_eq!(
            payload("Install.oiv").map(|payload| payload.tool.as_str()),
            Some("OpenIV")
        );
        assert_eq!(
            payload("Uninstall.oiv").map(|payload| payload.tool.as_str()),
            Some("uninstall")
        );
        assert_eq!(
            payload("Optional Traffic Edits/popcycle.dat")
                .map(|payload| payload.tool.as_str()),
            Some("OpenIV"),
            "the readme-declared archive destination makes this an OpenIV step"
        );
        assert_eq!(
            payload("Optional Traffic Edits/Uninstall/popcycle.dat")
                .map(|payload| payload.tool.as_str()),
            Some("uninstall"),
            "the originals under Uninstall/ are removal steps"
        );
        assert!(report
            .option_groups
            .iter()
            .any(|option| option == "Optional Traffic Edits"));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn fluffy_modinfo_metadata_is_collected()
    {
        let root = test_root("fluffy_modinfo");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("dmc5-mod.zip");
        write_zip_package(
            &package,
            &[
                (
                    "PinkSherry/modinfo.ini",
                    "name: Pink Sherry
version: v1.0
author: Someone
screenshot: SS.png
",
                ),
                ("PinkSherry/natives/x64/test.tex", "texture"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let metadata = report
            .package_metadata
            .iter()
            .find(|metadata| metadata.format == "fluffy-modinfo")
            .expect("the Fluffy modinfo is package metadata");
        assert_eq!(metadata.name.as_deref(), Some("Pink Sherry"));
        assert_eq!(metadata.version.as_deref(), Some("v1.0"));
        assert_eq!(metadata.screenshot.as_deref(), Some("SS.png"));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn readme_archive_destination_becomes_an_openiv_step()
    {
        let root = test_root("readme_archive_destination");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("config.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Gameconfig Installation path : Mods/Update/update.rpf/common/data/ back up your gameconfig then change whichever you want.\n",
                ),
                ("Gta Config/For More Mods/2x traffic/gameconfig.xml", "<xml/>"),
                ("Gta Config/For More Mods/2x traffic/notes.txt", "notes"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let payload = report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with("gameconfig.xml"))
            .expect("the readme-named file is a manual step");
        assert_eq!(payload.tool, "OpenIV");
        assert!(
            payload.reason.contains("update.rpf/common/data"),
            "the readme destination is carried into the step: {}",
            payload.reason
        );
        let evidence = payload.readme_evidence.as_deref().unwrap_or_default();
        assert!(evidence.contains("README.txt"));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn sibling_installer_versions_share_a_choice_group()
    {
        let root = test_root("installer_choice_group");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("traffic.zip");
        write_zip_package(
            &package,
            &[
                (
                    "README.txt",
                    "Then in OpenIV go Tools->Package Installer and select one of the two mod versions to install.",
                ),
                ("Traffic/Realism Version.oiv", "oiv"),
                ("Traffic/Variety Version.oiv", "oiv"),
                ("Traffic/Setup Part One.oiv", "oiv"),
                ("Traffic/Setup Part Two.oiv", "oiv"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let group = |suffix: &str| {
            report
                .manual_payloads
                .iter()
                .find(|payload| payload.path.ends_with(suffix))
                .and_then(|payload| payload.choice_group.clone())
        };
        let realism = group("Realism Version.oiv");
        assert!(realism.is_some(), "the version pair is a choice");
        assert_eq!(realism, group("Variety Version.oiv"));
        assert!(
            group("Setup Part One.oiv").is_none(),
            "sequential installer parts are cumulative, not alternatives"
        );
        assert!(group("Setup Part Two.oiv").is_none());
        assert!(report
            .context_hints
            .iter()
            .any(|hint| hint.contains("alternative")));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    /// One fixture archive and the option-group suffixes it must offer.
    struct VersionOptionCase<'a>
    {
        root_name: &'a str,
        executable: &'a str,
        package: &'a str,
        entries: &'a [(&'a str, &'a str)],
        expected: &'a [&'a str],
    }

    /// Each fixture archive and the option-group suffixes it must offer.
    const SAMPLE_VERSION_OPTION_CASES: [VersionOptionCase<'static>; 2] = [
        VersionOptionCase {
            root_name: "enb_delivery_modes",
            executable: "GTAIV.exe",
            package: "enb.zip",
            entries: &[
                ("Injector version/Injector.ini", "config"),
                ("Injector version/enbseries.dll", "runtime"),
                ("Wrapper version/d3d9.dll", "runtime"),
            ],
            expected: &["Injector version", "Wrapper version"],
        },
        VersionOptionCase {
            root_name: "quality_tiers",
            executable: "gta_sa.exe",
            package: "graphics.zip",
            entries: &[
                ("SA DirectX/1 - High/d3d9.dll", "runtime"),
                ("SA DirectX/2 - Medium/d3d9.dll", "runtime"),
                ("SA DirectX/3 - Low/d3d9.dll", "runtime"),
            ],
            expected: &["1 - High", "3 - Low"],
        },
    ];

    #[test]
    fn version_folders_are_option_groups()
    {
        for case in SAMPLE_VERSION_OPTION_CASES
        {
            let root = test_root(case.root_name);
            fs::write(root.join(case.executable), b"exe")
                .expect("the test fixture is created before this assertion reads it");
            let package = root.join(case.package);
            write_zip_package(&package, case.entries);
            let report = analyze_package(&package, &root)
                .expect("the test fixture is created before this assertion reads it");
            let options = &report.option_groups;
            for suffix in case.expected
            {
                assert!(
                    options.iter().any(|group| group.ends_with(suffix)),
                    "{suffix}: {options:?}"
                );
            }
            remove_directory_if_exists(&root)
                .expect("the test fixture is created before this assertion reads it");
        }
    }

    #[test]
    fn architecture_folders_are_options()
    {
        let root = test_root("architecture_folders");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("dll-pack.zip");
        write_zip_package(
            &package,
            &[
                ("DXVK/x64/d3d9.dll", "runtime"),
                ("DXVK/x32/d3d9.dll", "runtime"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        // GTA IV is 32-bit: its own build is no choice, the other stays one.
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("x64")),
            "options: {options:?}"
        );
        assert!(
            !options.iter().any(|group| group.ends_with("x32")),
            "options: {options:?}"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn generic_folder_names_are_not_readme_evidence()
    {
        let root = test_root("evidence_precision");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("textures.zip");
        write_zip_package(
            &package,
            &[
                ("Main Files/pc/textures/coronas.wtd", "texture"),
                ("Readme.txt", "Optionals/Improvements/HD Blood Textures/Readme.txt: Better looking blood textures.\n"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let payload = report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with("coronas.wtd"))
            .expect("the texture is a manual payload");
        assert!(
            payload.readme_evidence.is_none(),
            "a generic folder name must not match prose: {:?}",
            payload.readme_evidence
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn episode_overlay_trees_are_not_alternatives()
    {
        let root = test_root("episode_overlays");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("console-hud.zip");
        write_zip_package(
            &package,
            &[
                ("update/common/data/hud.dat", "hud"),
                ("update/TBoGT/common/data/hud.dat", "hud"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report.option_groups.is_empty(),
            "base and episode overlays are cumulative, not choices: {:?}",
            report.option_groups
        );
        assert_eq!(report.install_candidates.len(), SAMPLE_TWO_02);
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn edition_folders_inside_an_option_are_one_choice_with_cumulative_episodes()
    {
        let root = test_root("edition_family");
        fs::write(root.join("GTAIV.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("extra.zip");
        write_zip_package(
            &package,
            &[
                ("Additional options/Filters/IV/pc/data/x.dat", "iv"),
                ("Additional options/Filters/EFLC/TLAD/common/data/x.dat", "tlad"),
                ("Additional options/Filters/EFLC/TBoGT/common/data/x.dat", "tbogt"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let has = |suffix: &str| {
            report
                .option_groups
                .iter()
                .any(|option| option.ends_with(suffix))
        };
        assert!(has("Filters/IV"), "{:?}", report.option_groups);
        assert!(has("Filters/EFLC"), "{:?}", report.option_groups);
        assert!(
            !report
                .option_groups
                .iter()
                .any(|option| option.contains("TLAD") || option.contains("TBoGT")),
            "episode trees inside an edition are cumulative: {:?}",
            report.option_groups
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn extensionless_file_names_are_not_readme_evidence()
    {
        let root = test_root("extensionless_evidence");
        fs::write(root.join("GTA5.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("sounds.zip");
        write_zip_package(
            &package,
            &[
                ("Mod/Sounds/WEAPONS", "audio"),
                ("Mod/Tool.asi", "plugin"),
                (
                    "Installation and Info.txt",
                    "SupremacyArms offers balanced weapons and new explosion sounds.\n",
                ),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let payload = report
            .manual_payloads
            .iter()
            .find(|payload| payload.path.ends_with("WEAPONS"))
            .expect("the extensionless file is a manual payload");
        assert!(
            payload.readme_evidence.is_none(),
            "an ordinary word is not evidence: {:?}",
            payload.readme_evidence
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_config_follows_a_script_with_an_author_suffix()
    {
        let root = test_root("script_config_prefix");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("cleo.zip");
        write_zip_package(
            &package,
            &[
                ("Interface/cleo/Enhance ParticleTXD (Junior_Djjr).cs", "script"),
                ("Interface/cleo/Enhance ParticleTXD.ini", "[Options]"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        assert!(
            report.install_candidates.iter().any(|candidate| candidate
                .file_paths
                .iter()
                .any(|path| path.ends_with("Enhance ParticleTXD.ini"))),
            "the script config is part of the plan"
        );
        assert!(
            !report
                .manual_payloads
                .iter()
                .any(|payload| payload.path.ends_with("Enhance ParticleTXD.ini")),
            "the script config is not a manual step"
        );
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_modloader_folder_phrase_still_names_the_tree()
    {
        let root = test_root("modloader_phrase");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("sounds.zip");
        write_zip_package(
            &package,
            &[
                ("to modloader/Vehicle Sounds/data/audio.dat", "audio"),
                ("to SA folder/gta_sa.exe", "exe"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(
            report.install_candidates.iter().any(|candidate| candidate
                .component_paths
                .contains(&Component::ModLoaderContent)),
            "the phrased folder is ModLoader content"
        );
        assert!(
            report
                .manual_payloads
                .iter()
                .any(|payload| payload.path.ends_with("gta_sa.exe")
                    && payload.tool == "game executable"),
            "the bundled executable is still a manual step"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

#[test]
    fn a_package_root_payload_leaves_an_unselected_option_out()
    {
        // A payload rooted at the package itself (`.`) never counted any
        // option as inside it, so one operation copied the whole tree: the
        // plan listed `Extras` as skipped and installed it anyway.
        let root = test_root("root_payload_option");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("cars.zip");
        write_zip_package(
            &package,
            &[
                ("data/handling.cfg", "base"),
                ("models/car.dff", "model"),
                ("Extras/data/handling.cfg", "extra"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");
        assert!(
            report.option_groups.iter().any(|group| group == "Extras"),
            "options: {:?}",
            report.option_groups
        );

        let plan = plan_without_includes(&report, &root);

        let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        assert_eq!(planned, SAMPLE_TWO_02, "{:#?}", describe_plan(&plan));
        let data = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("data"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("data is its own root: {:#?}", describe_plan(&plan)));
        assert!(
            data.target_root.ends_with("data"),
            "data keeps its folder: {}",
            data.target_root.display()
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_split_payload_with_an_option_inside_still_installs_its_main_files()
    {
        // MyMod/ holds a CLEO script and its text (two target kinds, so it is
        // installed file by file) beside an Optional/ folder. Holding an option
        // made the whole source count as optional, and every file of it,
        // the main script included, was skipped.
        let root = test_root("split_with_option");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("mymod.zip");
        write_zip_package(
            &package,
            &[
                ("MyMod/MyMod.cs", "script"),
                ("MyMod/MyMod.fxt", "text"),
                ("MyMod/Optional/extra.cs", "extra"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");
        let installs = |plan: &InstallPlan, path: &str| {
            return plan
                .operations
                .iter()
                .any(|operation| operation.source_root.eq_ignore_ascii_case(path));
        };
        let installs_option = |plan: &InstallPlan| {
            return plan.operations.iter().any(|operation| {
                operation
                    .source_root
                    .to_ascii_lowercase()
                    .starts_with("mymod/optional")
            });
        };

        let plan = plan_without_includes(&report, &root);

        assert!(installs(&plan, "MyMod/MyMod.cs"), "{:#?}", describe_plan(&plan));
        assert!(!installs_option(&plan), "{:#?}", describe_plan(&plan));
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::from(["MyMod/Optional".to_string()]),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let selected = build_install_plan(&report, &options);
        assert!(installs_option(&selected), "{:#?}", describe_plan(&selected));
        assert!(installs(&selected, "MyMod/MyMod.cs"), "{:#?}", describe_plan(&selected));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn choosing_a_texture_variant_keeps_the_files_every_variant_shares()
    {
        // HD/SD texture folders beside the car's model and data: choosing HD
        // installed only the HD folder and silently dropped car.dff and
        // vehicles.ide, which every variant needs.
        let root = test_root("variant_shared_files");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("mycar.zip");
        write_zip_package(
            &package,
            &[
                ("MyCar/models/car.dff", "model"),
                ("MyCar/data/vehicles.ide", "ide"),
                ("MyCar/textures/HD/car.txd", "hd"),
                ("MyCar/textures/SD/car.txd", "sd"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");
        assert!(
            report.option_groups.iter().any(|group| group == "MyCar/textures/HD"),
            "options: {:?}",
            report.option_groups
        );
        let mut options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        options.includes.insert("MyCar/textures/HD".to_string());

        let plan = build_install_plan(&report, &options);

        let sources: Vec<String> = plan
            .operations
            .iter()
            .map(|operation| operation.source_root.to_ascii_lowercase())
            .collect();
        let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        assert_eq!(planned, SAMPLE_THREE_02, "{:#?}", describe_plan(&plan));
        assert!(sources.iter().any(|source| source == "mycar/textures/hd"), "{sources:?}");
        assert!(!sources.iter().any(|source| source.contains("/sd")), "{sources:?}");
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_folder_split_off_around_an_option_keeps_its_own_folder()
    {
        // With an option beside it, a payload is split into its children, and
        // every child folder was sent to the payload's own target: the files
        // of `MyScript/MyScript/` landed directly in CLEO, not in CLEO/MyScript.
        let root = test_root("split_child_folder");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("myscript.zip");
        write_zip_package(
            &package,
            &[
                ("MyScript/MyScript.cs", "script"),
                ("MyScript/MyScript/data.dat", "data"),
                ("MyScript/Settings/hard.ini", "[x]"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");

        let plan = plan_without_includes(&report, &root);

        let child = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("MyScript/MyScript"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("the child folder is a root: {:#?} {:?}", describe_plan(&plan), report.option_groups));
        let script = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("MyScript/MyScript.cs"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("the script is a root: {:#?}", describe_plan(&plan)));
        assert_eq!(child.target_root, script.target_root.join("MyScript"));
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn hd_and_sd_versions_are_options()
    {
        let root = test_root("hd_sd_options");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("bottles.zip");
        write_zip_package(
            &package,
            &[
                ("Bottles/Mobile/HD Version/bottle.dff", "model"),
                ("Bottles/Mobile/SD Version/bottle.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("HD Version")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("SD Version")),
            "options: {options:?}"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn conditional_sentence_folders_are_options()
    {
        let root = test_root("conditional_folders");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        // A folder package lists its directories, which is what option
        // detection reads; a zip fixture in this test helper lists files only.
        let package = root.join("retexture");
        fs::create_dir_all(package.join("Willowfield/modloader/Willowfield"))
            .fixture("create payload dir");
        fs::write(
            package.join("Willowfield/modloader/Willowfield/ground.dff"),
            b"model",
        )
        .fixture("write payload");
        let conditional = package.join("Willowfield/If you also use 'Other Mod' add this");
        fs::create_dir_all(conditional.join("modloader/Extra"))
            .fixture("create conditional modloader dir");
        fs::write(conditional.join("modloader/Extra/ground.dff"), b"model")
            .fixture("write conditional payload");
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        let options = &report.option_groups;
        assert!(
            options
                .iter()
                .any(|group| group.contains("If you also use 'Other Mod' add this")),
            "options: {options:?}"
        );
        assert!(
            !options
                .iter()
                .any(|group| group.contains("modloader/Willowfield")),
            "the main payload is not an alternative: {options:?}"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn load_after_lines_name_their_target()
    {
        assert_eq!(
            super::load_after_target_from_line("load after Proper Fixes."),
            Some("Proper Fixes".to_string())
        );
        assert_eq!(
            super::load_after_target_from_line("priority after 'RoSA Project Evolved'"),
            Some("RoSA Project Evolved".to_string())
        );
        assert_eq!(
            super::load_after_target_from_line("this must load after the game"),
            None
        );
        assert_eq!(super::load_after_target_from_line("load after"), None);
        assert_eq!(
            super::load_after_target_from_line("load after all other mods, then start"),
            None
        );
    }

    #[test]
    fn load_before_lines_name_their_target()
    {
        assert_eq!(
            super::load_before_target_from_line("load before Proper Fixes."),
            Some("Proper Fixes".to_string())
        );
        assert_eq!(
            super::load_before_target_from_line("priority before 'RoSA Project Evolved'"),
            Some("RoSA Project Evolved".to_string())
        );
        assert_eq!(
            super::load_before_target_from_line("this must load before the game"),
            None
        );
        assert_eq!(super::load_before_target_from_line("load before"), None);
        // A phrase inside another word is not an ordering instruction.
        assert_eq!(
            super::load_before_target_from_line("download before running the game"),
            None
        );
        assert!(!super::has_load_before_marker("download before running the game"));
        assert!(super::has_load_before_marker("this loads before the rest"));
    }

    #[test]
    fn ordering_targets_prefer_the_marker_line()
    {
        // Two adjacent ordering sentences must not bleed into one another.
        assert_eq!(
            super::load_after_target_from_contexts(
                "load after proper fixes",
                "load after proper fixes load before overlay base"
            ),
            Some("proper fixes".to_string())
        );
        // A wrapped instruction still finds its name in the paragraph.
        assert_eq!(
            super::load_after_target_from_contexts("load after", "load after wrapped target"),
            Some("wrapped target".to_string())
        );
        assert_eq!(
            super::load_before_target_from_contexts("load before overlay base", "load before overlay base"),
            Some("overlay base".to_string())
        );
    }

    #[test]
    fn saints_row_loose_overrides_are_plan_content()
    {
        let root = test_root("sr3_loose_overrides");
        fs::write(root.join("SaintsRowTheThird.exe"), b"exe")
            .fixture("the test fixture is created before this assertion reads it");
        let package = root.join("nude.zip");
        write_zip_package(
            &package,
            &[
                ("Mod/customization.xtbl", "table"),
                (
                    "Mod/options/Waxed/customize_player.asm_pc",
                    "asm",
                ),
                (
                    "Mod/options/Pubic/customize_player.asm_pc",
                    "asm",
                ),
                ("Mod/Image.jpg", "image"),
            ],
        );
        let report = analyze_package(&package, &root)
            .fixture("the test fixture is created before this assertion reads it");
        assert!(
            report
                .install_candidates
                .iter()
                .any(|candidate| candidate.file_paths.iter().any(|path| path
                    == "Mod/customization.xtbl")),
            "the loose override is plan content"
        );
        let options = &report.option_groups;
        assert!(
            options.iter().any(|group| group.ends_with("Waxed")),
            "options: {options:?}"
        );
        assert!(
            options.iter().any(|group| group.ends_with("Pubic")),
            "options: {options:?}"
        );
        assert!(
            report
                .manual_payloads
                .iter()
                .all(|payload| !payload.path.contains("customization.xtbl")
                    && !payload.path.ends_with(".jpg")),
            "loose overrides and documentation are not manual steps"
        );
        remove_directory_if_exists(&root)
            .fixture("the test fixture is created before this assertion reads it");
    }

        /// Each operation as source -> target (files), for assertion messages.
    fn describe_plan(plan: &InstallPlan) -> Vec<String>
    {
        return plan
            .operations
            .iter()
            .map(|operation| format!("{} -> {} ({})", operation.source_root, operation.target_root.display(), operation.file_count))
            .collect();
    }

    fn plan_without_includes(report: &PackageReport, root: &Path) -> InstallPlan
    {
        let options = CommandOptions {
            game_root: root.to_path_buf(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        return build_install_plan(report, &options);
    }
    #[test]
    fn a_folder_routed_on_its_own_is_not_also_copied_by_the_package_root()
    {
        // A car pack with loose models and a CLEO spawner: the models make
        // the package root (`.`) a ModLoader root, and CLEO/ is routed to the
        // game's CLEO folder. The root copied its whole tree, CLEO/ included,
        // so the spawner was deployed twice and ran twice: once by CLEO and
        // once by ModLoader's CLEO support from the mod's folder.
        let root = test_root("root_payload_routed_child");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("carpack.zip");
        write_zip_package(
            &package,
            &[
                ("CLEO/spawner.cs", "script"),
                ("models/car.dff", "model"),
                ("models/car.txd", "texture"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");

        let plan = plan_without_includes(&report, &root);

        let planned: usize = plan.operations.iter().map(|operation| operation.file_count).sum();
        // literal: allow: the fixture value is the specimen under judgment
        assert_eq!(planned, 3, "each file is placed once: {:#?}", describe_plan(&plan));
        let cleo: Vec<&InstallOperation> = plan
            .operations
            .iter()
            .filter(|operation| {
                let source = normalize_path(&operation.source_root).to_ascii_lowercase();
                return source == "." || source == "cleo";
            })
            .collect();
        assert_eq!(cleo.len(), 1, "one root places the spawner: {:#?}", describe_plan(&plan));
        assert!(
            cleo[0].target_root.ends_with("CLEO"),
            "and it is the CLEO root: {}",
            cleo[0].target_root.display()
        );
        let models = plan
            .operations
            .iter()
            .find(|operation| operation.source_root.eq_ignore_ascii_case("models"))
            // a panic here is the test's failure signal, and a failed assertion has no caller to recover
            .unwrap_or_else(|| panic!("models is its own root: {:#?}", describe_plan(&plan)));
        assert!(
            models.target_root.ends_with(Path::new("modloader").join("carpack").join("models"))
                || models.target_root.to_string_lossy().to_ascii_lowercase().replace('\\', "/").ends_with("carpack/models"),
            "the models keep their place in the mod's folder: {}",
            models.target_root.display()
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }


    #[test]
    fn a_loader_folder_beside_an_option_is_planned_like_without_one()
    {
        // A package holding an option folder is split into its parts around
        // the option. A literal `modloader/` folder among them took the
        // place of a named mod folder (`modloader/<name>`), and working out
        // its destination indexed past the end of its path: the import
        // panicked.
        for wrapper in a_loader_folder_beside_an_option_is_planned_like_without_one_cases()
        {
            let root = test_root("loader_folder_beside_option");
            fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
            let package = root.join("pack.zip");
            let files = [
                format!("{wrapper}modloader/MyMod/z.dff"),
                format!("{wrapper}data/handling.cfg"),
                format!("{wrapper}Optional/CLEO/b.cs"),
            ];
            let entries: Vec<(&str, &str)> = files.iter().map(|file| (file.as_str(), "content")).collect();
            write_zip_package(&package, &entries);
            let report = analyze_package(&package, &root).fixture("analyze");

            let plan = plan_without_includes(&report, &root);

            let loader = plan
                .operations
                .iter()
                .find(|operation| normalize_path(&operation.source_root).ends_with("modloader/MyMod"))
                // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                .unwrap_or_else(|| panic!("the named mod folder is its own root: {:#?}", describe_plan(&plan)));
            assert!(
                loader.target_root.ends_with(Path::new("modloader").join("100_pack")),
                "it installs into the package's loader folder, as without an option: {}",
                loader.target_root.display()
            );
            remove_directory_if_exists(&root).fixture("remove fixture");
        }
    }


    /// Cases for `a_loader_folder_beside_an_option_is_planned_like_without_one`, declared apart from the logic that reads them.
    fn a_loader_folder_beside_an_option_is_planned_like_without_one_cases() -> Vec<&'static str>
    {
        return vec!["", "Wrapper/"];
    }
    #[test]
    fn a_selected_option_with_its_own_candidate_is_planned_once()
    {
        // An ASI mod in a wrapper folder with an Extras/ option of models:
        // the wrapper is the ASI payload (game root) and holds the option, so
        // the payload is split around it. The selected option went in as a
        // part of the payload, at the payload's target, while its own
        // candidate planned it into the mod's ModLoader folder: the models
        // were deployed twice, once loose in the game's own models/ folder.
        let root = test_root("option_with_own_candidate");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("pack.zip");
        write_zip_package(
            &package,
            &[
                ("Wrapper/x.asi", "plugin"),
                ("Wrapper/Extras/models/e.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root).fixture("analyze");
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::from(["Wrapper/Extras".to_string()]),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let plan = build_install_plan(&report, &options);

        let extras: Vec<&InstallOperation> = plan
            .operations
            .iter()
            .filter(|operation| normalize_path(&operation.source_root).eq_ignore_ascii_case("Wrapper/Extras"))
            .collect();
        assert_eq!(extras.len(), 1, "the option is planned once: {:#?}", describe_plan(&plan));
        assert!(
            extras[0].target_root.ends_with(Path::new("modloader").join("100_pack")),
            "by its own candidate: {}",
            extras[0].target_root.display()
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }

    #[test]
    fn a_zip_carrying_another_tools_manifest_json_still_imports()
    {
        // `manifest.json` is the manager's .wrap manifest name, but also a
        // common metadata file of other tools (a Thunderstore package's, for
        // one). Any package holding one had it read as a .wrap manifest and
        // was refused for declaring no install roots.
        let root = test_root("foreign_manifest_json");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("speedo.zip");
        write_zip_package(
            &package,
            &[
                ("CLEO/speedo.cs", "script"),
                ("manifest.json", r#"{"name": "Speedo", "version_number": "1.0.0", "dependencies": []}"#),
            ],
        );

        let report = analyze_package(&package, &root).fixture("a zip with a foreign manifest.json analyzes");

        let plan = plan_without_includes(&report, &root);
        assert!(
            plan.operations
                .iter()
                .any(|operation| operation.source_root.eq_ignore_ascii_case("CLEO")),
            "its content is planned as usual: {:#?}",
            describe_plan(&plan)
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }



    #[test]
    fn the_7zip_listing_header_never_becomes_a_package_entry()
    {
        // `7z l -slt` first describes the archive itself (`Path = <the path
        // it was given>`), then prints `----------` before the entries. For
        // a package path given relative (run from the package's folder) that
        // header path is relative too and must not become a phantom file.
        let transcript = the_7zip_listing_header_never_becomes_a_package_entry_cases();
        let mut fields = crate::model::ArchiveEntryFields::default();
        let mut entries = Vec::new();
        for line in transcript
        {
            super::parse_archive_listing_line(line, &mut fields, &mut entries);
        }
        fields.flush_into(&mut entries);
        let paths: Vec<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, vec!["readme.txt"]);
    }

    /// Cases for `the_7zip_listing_header_never_becomes_a_package_entry`, declared apart from the logic that reads them.
    fn the_7zip_listing_header_never_becomes_a_package_entry_cases() -> Vec<&'static str>
    {
        return vec!["7-Zip 23.01 (x64)", "", "Listing archive: docs.7z", "", "--", "Path = docs.7z", "Type = 7z", "Physical Size = 9", "", "----------", "Path = readme.txt", "Size = 5", "Folder = -", "",];
    }
    #[test]
    fn a_stale_readme_naming_an_absent_folder_is_not_applied()
    {
        let root = test_root("stale_readme_folder");
        fs::write(root.join("gta_sa.exe"), b"exe")
            .expect("the test fixture is created before this assertion reads it");
        let package = root.join("ehi.zip");
        write_zip_package(
            &package,
            &[
                (
                    "Readme.txt",
                    "Installation:\nExtract the folder \"EHI\" to your Modloader folder.\n",
                ),
                (
                    "Readme (original).txt",
                    "Installation:\nDrag all files from the \"GTA San Andreas\" folder to the root game folder.\n",
                ),
                ("EHI/CLEO/script.cs", "script"),
                ("EHI/map.dff", "model"),
            ],
        );
        let report = analyze_package(&package, &root)
            .expect("the test fixture is created before this assertion reads it");
        let stale = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("drag all files"))
            .expect("the stale sentence is recorded");
        assert!(
            stale.source.is_none() && stale.target.is_none(),
            "a folder from an older version is not borrowed from this package"
        );
        assert!(
            stale.confidence < crate::settings::readme_auto_confidence(),
            "the stale sentence is not auto-applied: {}",
            stale.confidence
        );
        let primary = report
            .readme_instructions
            .iter()
            .find(|instruction| instruction.text.to_ascii_lowercase().contains("extract the folder"))
            .expect("the current sentence is parsed");
        assert_eq!(primary.target.as_deref(), Some("modloader"));
        assert!(
            primary
                .source
                .as_deref()
                .is_some_and(|source| source.ends_with("EHI")),
            "the folder this package actually contains is the source: {:?}",
            primary.source
        );
        let options = CommandOptions {
            game_root: root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let plan = build_install_plan(&report, &options);
        assert!(
            plan.operations.iter().any(|operation| {
                operation.source_root.ends_with("EHI")
                    && operation.target_root.starts_with(root.join("modloader"))
            }),
            "the author's ModLoader placement stands: {:?}",
            plan.operations
                .iter()
                .map(|operation| (&operation.source_root, &operation.target_root))
                .collect::<Vec<_>>()
        );
        assert!(
            plan.operations
                .iter()
                .all(|operation| !operation.source_root.ends_with("EHI")
                    || operation.target_root != root),
            "the stale root placement is not applied"
        );
        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
}
