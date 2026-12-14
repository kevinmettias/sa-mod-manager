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
    let mut listing = FolderListing { root, visited: BTreeSet::new(), entries: Vec::new() };
    list_folder_entries_inner(root, &mut listing)?;
    listing.entries.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(listing.entries);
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
