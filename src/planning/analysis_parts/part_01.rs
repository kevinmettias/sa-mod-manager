/// Matching heuristics shared by the analysis parts.
const MATCH_MIN_WORD_CHARS: usize = 2;
const MATCH_MIN_WORDS: usize = 2;
const MATCH_MIN_MEMBERS: usize = 2;
const MATCH_MIN_PATH_PARTS: usize = 2;
const MATCH_MIN_EVIDENCE_CHARS: usize = 5;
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

fn package_entries(package: &Path) -> Result<Vec<PackageEntry>, AppError>
{
    if package.is_dir()
    {
        return list_folder_entries(package);
    }
    return list_archive_entries(package);
}

fn list_folder_entries(root: &Path) -> Result<Vec<PackageEntry>, AppError>
{
    let mut entries = Vec::new();
    list_folder_entries_inner(root, root, &mut entries)?;
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(entries);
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

/// Whether an option path strictly contains one of the package's candidate
/// sources, which would make the main payload optional.
fn is_candidate_ancestor(option: &str, candidate_sources: &[String]) -> bool
{
    let option_lower = normalize_path(option).to_ascii_lowercase();
    let prefix = format!("{option_lower}/");
    return candidate_sources.iter().any(|source| source.starts_with(&prefix));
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
    if !mentions_install_choices(&line)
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

fn mentions_install_choices(line: &str) -> bool
{
    return mentions_explicit_choice(line)
        || (line.contains("option") && (line.contains(" or ") || line.contains("choose")));
}

/// Cues that say "pick one" without relying on the word options alone.
fn mentions_explicit_choice(line: &str) -> bool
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
        if folder_is_not_a_choice(&path, known)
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
fn folder_is_not_a_choice(path: &str, known: &BTreeSet<String>) -> bool
{
    return known.contains(path)
        || is_documentation_path(path)
        || is_uninstall_path(path);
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
            if !claims_archive_content(&lower)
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

/// Whether the line names a folder that contains this file: a sentence that
/// says "transfer files from the anims folder … anim.img" claims every file
/// under `anims/`, not only the ones it names one by one.
fn names_containing_folder(line_lower: &str, path: &str) -> bool
{
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    return parts.iter().any(|folder| {
        let words = name_words(&folder.to_ascii_lowercase());
        return !words.is_empty()
            && has_line_token(LineNeedle { line: line_lower, needle: &words });
    });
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
        if !mentions_choice_marker(name, "")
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
    let phrases = adapter.placement_veto_phrases();
    if phrases.is_empty()
    {
        return;
    }
    let vetoed = report.readme_documents.iter().any(|document| {
        let lower = document.text.to_ascii_lowercase();
        phrases.iter().any(|phrase| lower.contains(phrase))
    });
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

fn collect_readme_documents(report: &mut PackageReport) -> Result<(), AppError>
{
    const MAX_README_BYTES: usize = 16 * 1024;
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
    for context in readme_line_contexts(&document.text)
    {
        let multi =
            readme_multi_folder_instructions(document, &context, inputs, &report.entries);
        if !multi.is_empty()
        {
            instructions.extend(multi);
            continue;
        }
        if let Some(instruction) = readme_instruction_from_line(document, &context, inputs, report)
        {
            instructions.push(instruction);
        }
    }
    return instructions;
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
            .any(|row| mentions_choice_marker(&row.name, &row.description));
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

fn mentions_choice_marker(name: &str, description: &str) -> bool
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
