use crate::prelude::*;

/// Filename-token shapes used to recover a Nexus id or version.
const MIN_FILE_ID_DIGITS: usize = 9;
const MAX_VERSION_TOKEN_DIGITS: usize = 7;
const MAX_SHORT_TOKEN_DIGITS: usize = 2;
const MIN_WORD_CHARS: usize = 4;

/// One archive in Vortex's downloads tree, with the game bucket it came from
/// and the best-effort Nexus identity encoded in its Vortex/Nexus file name.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct VortexDownload
{
    pub(crate) game_id: String,
    pub(crate) file_name: String,
    pub(crate) path: String,
    pub(crate) bytes: u64,
    pub(crate) display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) nexus_mod_id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) nexus_domain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) page_url: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct VortexStatus
{
    pub(crate) root: String,
    pub(crate) downloads_root: String,
    pub(crate) exists: bool,
    pub(crate) downloads: usize,
    pub(crate) by_game: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct VortexImportEntry
{
    pub(crate) file: String,
    pub(crate) game_id: String,
    pub(crate) display_name: String,
    pub(crate) status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) mod_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct VortexImportReport
{
    pub(crate) imported: usize,
    pub(crate) skipped: usize,
    pub(crate) failed: usize,
    pub(crate) entries: Vec<VortexImportEntry>,
}

pub(crate) struct VortexImportOptions
{
    pub(crate) vortex_game: Option<String>,
    pub(crate) include_extensions: bool,
    pub(crate) dry_run: bool,
    pub(crate) fetch_metadata: bool,
    pub(crate) match_text: Option<String>,
}

impl Default for VortexImportOptions
{
    fn default() -> Self
    {
        return Self {
            vortex_game: None,
            include_extensions: false,
            dry_run: false,
            fetch_metadata: true,
            match_text: None,
        };
    }
}

/// Vortex keeps downloads under `%APPDATA%\Vortex\downloads`; tests can point
/// `VORTEX_DATA_ROOT` at a fixture.
pub(crate) fn vortex_data_root() -> Option<PathBuf>
{
    if let Some(root) = std::env::var_os("VORTEX_DATA_ROOT")
    {
        return Some(PathBuf::from(root));
    }
    let appdata = std::env::var_os("APPDATA")?;
    return Some(PathBuf::from(appdata).join("Vortex"));
}

pub(crate) fn vortex_downloads_root() -> Option<PathBuf>
{
    return vortex_data_root().map(|root| root.join("downloads"));
}

pub(crate) fn vortex_status() -> VortexStatus
{
    let Some(root) = vortex_data_root()
    else
    {
        return VortexStatus::default();
    };
    let downloads_root = root.join("downloads");
    let downloads = list_vortex_downloads(false).unwrap_or_default();
    let mut by_game = BTreeMap::new();
    for download in &downloads
    {
        *by_game.entry(download.game_id.clone()).or_insert(0) += 1;
    }
    return VortexStatus {
        root: root.display().to_string(),
        downloads_root: downloads_root.display().to_string(),
        exists: downloads_root.is_dir(),
        downloads: downloads.len(),
        by_game,
    };
}

/// Whether the Vortex downloads listing includes site-extension archives.
#[derive(Clone, Copy)]
enum ExtensionFilter
{
    Include,
    Exclude,
}

impl ExtensionFilter
{
    fn is_inclusive(self) -> bool
    {
        return matches!(self, ExtensionFilter::Include);
    }
}

/// Enumerate archives in the Vortex downloads tree. `site` holds Vortex
/// extensions, not game mods, and is skipped unless explicitly requested.
pub(crate) fn list_vortex_downloads(
    include_extensions: bool,
) -> Result<Vec<VortexDownload>, AppError>
{
    let Some(root) = vortex_downloads_root()
    else
    {
        return Ok(Vec::new());
    };
    return list_vortex_downloads_from(
        &root,
        if include_extensions
        {
            ExtensionFilter::Include
        }
        else
        {
            ExtensionFilter::Exclude
        },
    );
}

fn list_vortex_downloads_from(
    root: &Path,
    extensions: ExtensionFilter,
) -> Result<Vec<VortexDownload>, AppError>
{
    let include_extensions = extensions.is_inclusive();
    if !root.is_dir()
    {
        return Ok(Vec::new());
    }
    let mut downloads = Vec::new();
    for entry in fs::read_dir(root)?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_file()
        {
            if let Some(download) = vortex_download_from_file("", &path)
            {
                downloads.push(download);
            }
            continue;
        }
        let Some(game_id) = path.file_name().and_then(OsStr::to_str).map(str::to_string)
        else
        {
            continue;
        };
        if game_id.eq_ignore_ascii_case("site") && !include_extensions
        {
            continue;
        }
        for file in fs::read_dir(&path)?
        {
            let file = file?;
            if !file.path().is_file()
            {
                continue;
            }
            if let Some(download) = vortex_download_from_file(&game_id, &file.path())
            {
                downloads.push(download);
            }
        }
    }
    downloads.sort_by(|left, right| {
        left.game_id
            .cmp(&right.game_id)
            .then_with(|| left.display_name.cmp(&right.display_name))
            .then_with(|| left.file_name.cmp(&right.file_name))
    });
    return Ok(downloads);
}

fn vortex_download_from_file(game_id: &str, path: &Path) -> Option<VortexDownload>
{
    let file_name = path.file_name()?.to_str()?.to_string();
    if !is_vortex_archive(&file_name)
    {
        return None;
    }
    let bytes = fs::metadata(path).ok()?.len();
    let parsed = parse_vortex_file_name(&file_name);
    return Some(VortexDownload {
        game_id: game_id.to_string(),
        file_name,
        path: path.display().to_string(),
        bytes,
        display_name: parsed.display_name,
        version: parsed.version,
        nexus_mod_id: parsed.nexus_mod_id,
        nexus_domain: None,
        page_url: None,
    });
}

fn is_vortex_archive(file_name: &str) -> bool
{
    let lower = file_name.to_ascii_lowercase();
    return [
        ".zip", ".7z", ".rar", ".tar", ".tar.gz", ".tgz", ".tar.bz2", ".tbz2", ".tar.xz",
        ".txz",
    ]
    .iter()
    .any(|extension| lower.ends_with(extension));
}

struct ParsedVortexName
{
    display_name: String,
    version: Option<String>,
    nexus_mod_id: Option<u64>,
}

/// Vortex/Nexus download names are commonly
/// `<name>-<mod-id>-<version>-<timestamp>.<ext>`, but the mod name and version
/// may themselves contain hyphens. Pick the largest plausible numeric token as
/// the mod id and keep the rest as name/version, then let a hosted refresh
/// replace the guess with the real page metadata.
fn parse_vortex_file_name(file_name: &str) -> ParsedVortexName
{
    let stem = strip_archive_extension(file_name);
    let mut tokens: Vec<&str> = stem.split('-').map(str::trim).collect();
    if tokens
        .last()
        .is_some_and(|token| token.chars().all(|character| character.is_ascii_digit()) && token.len() >= MIN_FILE_ID_DIGITS)
    {
        tokens.pop();
    }
    let mut candidates: Vec<(usize, u64)> = Vec::new();
    for (index, token) in tokens.iter().enumerate()
    {
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if token.chars().all(|character| character.is_ascii_digit())
            && !token.is_empty()
            && token.len() <= MAX_VERSION_TOKEN_DIGITS
            && let Ok(value) = token.parse::<u64>()
        {
            candidates.push((index, value));
        }
    }
    let chosen = candidates
        .iter()
        .max_by_key(|(_, value)| *value)
        .copied();
    let Some((mod_index, mod_id)) = chosen
    else
    {
        return ParsedVortexName {
            display_name: humanize_mod_name(&stem),
            version: None,
            nexus_mod_id: None,
        };
    };
    let name_tokens: Vec<&str> = tokens[..mod_index].to_vec();
    let mut version_tokens: Vec<&str> = tokens[mod_index + 1..]
        .iter()
        .copied()
        .filter(|token| !token.is_empty())
        .collect();
    if version_tokens
        .first()
        .is_some_and(|token| token.eq_ignore_ascii_case("v"))
    {
        version_tokens.remove(0);
    }
    // A version written into the name (`Mod Loader v1.3.1-18-...`) belongs in
    // the version field, not the title.
    let mut name_text = name_tokens.join(" ");
    let mut trailing_version: Option<String> = None;
    if let Some(space) = name_text.rfind(' ')
    {
        let word = &name_text[space + 1..];
        if has_version_prefix(word)
        {
            trailing_version = Some(word.trim_start_matches(['v', 'V']).to_string());
            name_text.truncate(space);
        }
    }
    let name = humanize_mod_name(name_text.trim());
    let version = format_vortex_version(&version_tokens).or(trailing_version);
    return ParsedVortexName {
        display_name: if name.trim().is_empty() {
            humanize_mod_name(&stem)
        } else {
            name
        },
        version,
        nexus_mod_id: Some(mod_id),
    };
}

fn strip_archive_extension(file_name: &str) -> String
{
    let lower = file_name.to_ascii_lowercase();
    for extension in [".tar.gz", ".tar.bz2", ".tar.xz", ".tgz", ".tbz2", ".txz"]
    {
        if lower.ends_with(extension)
        {
            return file_name[..file_name.len() - extension.len()].to_string();
        }
    }
    return Path::new(file_name)
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or(file_name)
        .to_string();
}

fn has_version_prefix(token: &str) -> bool
{
    let mut characters = token.chars();
    let Some(first) = characters.next()
    else
    {
        return false;
    };
    return (first == 'v' || first == 'V') && characters.next().is_some_and(|next| next.is_ascii_digit());
}

fn format_vortex_version(tokens: &[&str]) -> Option<String>
{
    let tokens: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty()
    {
        return None;
    }
    let all_small_digits = tokens
        .iter()
        .all(|token| token.len() <= MAX_SHORT_TOKEN_DIGITS && token.chars().all(|character| character.is_ascii_digit()));
    let joined = if all_small_digits {
        tokens.join(".")
    }
    else
    {
        tokens.join("-")
    };
    let trimmed = joined.trim_matches(['-', '.']).to_string();
    return if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    };
}

/// The Vortex game bucket that corresponds to a manager game root. Vortex uses
/// short ids (`gta4`, `gta5`, `skyrimse`, ...); unknown buckets can still be
/// selected explicitly with `--vortex-game`.
pub(crate) fn vortex_game_for_root(game_root: &Path) -> Option<&'static str>
{
    let install = discover_install_at(game_root)?;
    return Some(match install.adapter
    {
        GameAdapterId::GtaSa => "gtasa",
        GameAdapterId::GtaIv => "gta4",
        GameAdapterId::GtaV => "gta5",
        GameAdapterId::SaintsRow2 => "saintsrow2",
        GameAdapterId::SaintsRow3 => "saintsrowthethird",
        GameAdapterId::SaintsRow3Remastered => "saintsrowthethirdremastered",
    });
}

pub(crate) fn is_vortex_game_match(download_game: &str, wanted: &str) -> bool
{
    return download_game.eq_ignore_ascii_case(wanted)
        || (wanted.eq_ignore_ascii_case("gtasa")
            && download_game.eq_ignore_ascii_case("grandtheftautosanandreas"));
}

/// Import selected Vortex downloads into a managed game root. The archive is
/// imported through the same analysis/plan pipeline as `import`, then the
/// Vortex filename's inferred name/version/Nexus id seed the display cache.
pub(crate) fn import_vortex_downloads(
    game_root: &Path,
    options: &VortexImportOptions,
) -> Result<VortexImportReport, AppError>
{
    let Some(downloads_root) = vortex_downloads_root()
    else
    {
        return Ok(VortexImportReport::default());
    };
    return import_vortex_downloads_from(&downloads_root, game_root, options);
}

fn import_vortex_downloads_from(
    downloads_root: &Path,
    game_root: &Path,
    options: &VortexImportOptions,
) -> Result<VortexImportReport, AppError>
{
    ensure_gta_install(game_root)?;
    let mapped_game = vortex_game_for_root(game_root);
    let wanted_game = options
        .vortex_game
        .clone()
        .or_else(|| mapped_game.map(str::to_string))
        .ok_or_else(|| {
            AppError::Usage(
                "this install has no known Vortex game id; pass --vortex-game <id>"
                    .to_string(),
            )
        })?;
    let downloads: Vec<VortexDownload> =
        list_vortex_downloads_from(
            downloads_root,
            if options.include_extensions
            {
                ExtensionFilter::Include
            }
            else
            {
                ExtensionFilter::Exclude
            },
        )?
        .into_iter()
        .filter(|download| is_vortex_game_match(&download.game_id, &wanted_game))
        .filter(|download| {
            options.match_text.as_deref().is_none_or(|needle| {
                download
                    .file_name
                    .to_ascii_lowercase()
                    .contains(&needle.to_ascii_lowercase())
            })
        })
        .collect();
    let mut report = VortexImportReport::default();
    if downloads.is_empty()
    {
        return Ok(report);
    }
    let _run_lock = if options.dry_run {
        None
    }
    else
    {
        Some(acquire_run_lock(game_root)?)
    };
    let existing = existing_package_paths(game_root);
    let domain = super::update_check::default_nexus_domain(game_root).map(str::to_string);
    for download in downloads
    {
        let normalized = normalize_path(&download.path).to_ascii_lowercase();
        let target_id = package_id(Path::new(&download.path));
        let already_imported = existing.contains(&normalized)
            || state_directory(game_root)
                .join("mods")
                .join(&target_id)
                .join("mod.json")
                .is_file();
        if already_imported
        {
            report.skipped += 1;
            report.entries.push(VortexImportEntry {
                file: download.file_name,
                game_id: download.game_id,
                display_name: download.display_name,
                status: "already imported".to_string(),
                mod_id: Some(target_id),
                error: None,
            });
            continue;
        }
        if options.dry_run
        {
            report.entries.push(VortexImportEntry {
                file: download.file_name,
                game_id: download.game_id,
                display_name: download.display_name,
                status: "would import".to_string(),
                mod_id: Some(target_id),
                error: None,
            });
            report.imported += 1;
            continue;
        }
        let options_for_import = CommandOptions {
            game_root: game_root.to_path_buf(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let package = PathBuf::from(&download.path);
        match import_package_with_options(
            &package,
            &options_for_import,
            OptionSelection::DeclaredOnly,
            RootRefresh::Keep,
        )
        {
            Ok(()) => record_vortex_import(
                VortexImportRecord {
                    game_root,
                    mod_id: &target_id,
                    download,
                    domain: domain.as_deref(),
                    fetch_metadata: options.fetch_metadata,
                },
                &mut report,
            ),
            Err(err) =>
            {
                report.failed += 1;
                report.entries.push(VortexImportEntry {
                    file: download.file_name,
                    game_id: download.game_id,
                    display_name: download.display_name,
                    status: "failed".to_string(),
                    mod_id: Some(target_id),
                    error: Some(err.to_string()),
                });
            }
        }
    }
    return Ok(report);
}

/// One successfully imported Vortex download and where its display comes from.
struct VortexImportRecord<'a>
{
    game_root: &'a Path,
    mod_id: &'a str,
    download: VortexDownload,
    domain: Option<&'a str>,
    fetch_metadata: bool,
}

fn existing_package_paths(game_root: &Path) -> BTreeSet<String>
{
    let mut paths = BTreeSet::new();
    let mods_root = state_directory(game_root).join("mods");
    let Ok(entries) = fs::read_dir(&mods_root)
    else
    {
        return paths;
    };
    for entry in entries.flatten()
    {
        let path = entry.path().join("mod.json");
        if let Ok(config) = read_mod_config_json(&path)
        {
            paths.insert(normalize_path(&config.package.display().to_string()).to_ascii_lowercase());
        }
    }
    return paths;
}

fn record_vortex_import(record: VortexImportRecord<'_>, report: &mut VortexImportReport)
{
    let display_result = apply_vortex_display(VortexDisplayRequest {
        game_root: record.game_root,
        mod_id: record.mod_id,
        download: &record.download,
        domain: record.domain,
        fetch_metadata: record.fetch_metadata,
    });
    report.entries.push(VortexImportEntry {
        file: record.download.file_name,
        game_id: record.download.game_id,
        display_name: record.download.display_name,
        status: "imported".to_string(),
        mod_id: Some(record.mod_id.to_string()),
        error: display_result.err().map(|err| err.to_string()),
    });
    report.imported += 1;
}

/// A Vortex download whose hosted presentation should be filled in.
struct VortexDisplayRequest<'a>
{
    game_root: &'a Path,
    mod_id: &'a str,
    download: &'a VortexDownload,
    domain: Option<&'a str>,
    fetch_metadata: bool,
}

fn apply_vortex_display(
    request: VortexDisplayRequest<'_>,
) -> Result<(), AppError>
{
    let VortexDisplayRequest {
        game_root,
        mod_id,
        download,
        domain,
        fetch_metadata,
    } = request;
    let state_root = state_directory(game_root);
    let config_path = state_root.join("mods").join(mod_id).join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let mut records = read_display_meta(&state_root);
    let current = records.get(mod_id).cloned().unwrap_or_default();
    let mut record = super::display_meta::local_record(&state_root, &config, Some(&current));
    record.title = Some(download.display_name.clone());
    record.version = download.version.clone().or(record.version);
    record.nexus_domain = domain.map(str::to_string);
    record.nexus_mod_id = download.nexus_mod_id;
    record.page_url = domain
        .zip(download.nexus_mod_id)
        .map(|(domain, id)| format!("https://www.nexusmods.com/{domain}/mods/{id}"));
    if fetch_metadata
        && let (Some(domain), Some(nexus_id)) = (domain, download.nexus_mod_id)
        && super::credentials::nexus_api_key().value.is_some()
    {
        match super::display_fetch::fetch_nexus_record(
            super::display_fetch::NexusRecordFetch {
                state_root: &state_root,
                config: &config,
                domain,
                mod_id: nexus_id,
                current: &record,
                force: true,
            },
        )
        {
            Ok(Some(hosted)) =>
            {
                record = reconcile_hosted_record(record, hosted, &download.display_name);
            }
            Ok(None) => {}
            Err(err) => log_warn!("Vortex metadata not fetched for {mod_id}: {err}"),
        }
    }
    records.insert(mod_id.to_string(), record);
    return write_display_meta(&state_root, &records);
}

/// The record a Vortex import keeps once the hosted record for the Nexus id
/// it guessed has been fetched. The id came from a filename heuristic, so
/// the hosted record is accepted only when its title still resembles the
/// download's title: a numeric version misread as a mod id must not replace
/// the mod with an unrelated page.
fn reconcile_hosted_record(
    record: ModDisplayRecord,
    hosted: ModDisplayRecord,
    download_name: &str,
) -> ModDisplayRecord
{
    if is_name_match(hosted.title.as_deref(), download_name)
    {
        return hosted;
    }
    log_warn!("Vortex metadata did not match `{download_name}`; keeping the local name");
    // The guessed id named another mod's page: keeping it would let a later
    // metadata refresh, which does not repeat this check, pull that page in.
    let mut record = record;
    record.nexus_mod_id = None;
    record.page_url = None;
    return record;
}

fn is_name_match(hosted: Option<&str>, local: &str) -> bool
{
    let Some(hosted) = hosted
    else
    {
        return false;
    };
    let normalize = |value: &str| -> String {
        value
            .chars()
            .filter(|character| character.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let hosted = normalize(hosted);
    let local = normalize(local);
    if hosted.is_empty() || local.is_empty()
    {
        return false;
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if hosted == local || hosted.contains(&local) || local.contains(&hosted)
    {
        return true;
    }
    // Multi-word names often differ by one word ("UE4SS" vs "Prepackaged UE4SS").
    return local
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.len() >= MIN_WORD_CHARS)
        .any(|word| hosted.contains(word));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the download filenames under judgment are what these name.
    const SAMPLE_FILE_ID: u64 = 2760;
    const SAMPLE_SECOND_ID: u64 = 18;
    const SAMPLE_THIRD_ID: u64 = 14;
    const SAMPLE_DOWNLOAD_ID: u64 = 10;
    const SAMPLE_RECORD_ID: u64 = 123;
    const SAMPLE_DOWNLOAD_COUNT: usize = 2;

    #[test]
    fn a_nexus_id_whose_page_names_another_mod_is_not_kept()
    {
        // The Nexus id is guessed from the file name. When its page named a
        // different mod, the import kept the local name but still saved the
        // guessed id and page URL, so the next metadata refresh pulled in
        // that unrelated mod's title, picture and description.
        let local = ModDisplayRecord {
            title: Some("My Car Pack".to_string()),
            nexus_domain: Some("gta5".to_string()),
            nexus_mod_id: Some(SAMPLE_RECORD_ID),
            page_url: Some(format!("https://www.nexusmods.com/gta5/mods/{SAMPLE_RECORD_ID}")),
            ..Default::default()
        };
        let hosted = ModDisplayRecord {
            title: Some("Completely Different Mod".to_string()),
            ..Default::default()
        };

        let kept = reconcile_hosted_record(local, hosted, "My Car Pack");

        assert_eq!(kept.title.as_deref(), Some("My Car Pack"));
        assert_eq!(kept.nexus_mod_id, None, "the rejected id is not kept");
        assert_eq!(kept.page_url, None, "nor its page");
    }

    #[test]
    fn parses_common_vortex_download_names()
    {
        let parsed = parse_vortex_file_name("REFramework-2760-v-1595-1699057950.zip");
        assert_eq!(parsed.display_name, "RE Framework");
        assert_eq!(parsed.nexus_mod_id, Some(SAMPLE_FILE_ID));
        assert_eq!(parsed.version.as_deref(), Some("1595"));

        let parsed =
            parse_vortex_file_name("Ninja Gaiden 2 Black - Mod Loader v1.3.1-18-v-1-3-1-1739338465.zip");
        assert_eq!(parsed.display_name, "Ninja Gaiden 2 Black Mod Loader");
        assert_eq!(parsed.nexus_mod_id, Some(SAMPLE_SECOND_ID));
        assert_eq!(parsed.version.as_deref(), Some("1.3.1")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

        let parsed = parse_vortex_file_name("Prepackaged UE4SS-14-1-0-1738032254.zip");
        assert_eq!(parsed.display_name, "Prepackaged UE4SS");
        assert_eq!(parsed.nexus_mod_id, Some(SAMPLE_THIRD_ID));
        assert_eq!(parsed.version.as_deref(), Some("1.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

        let parsed = parse_vortex_file_name("eternalmodinjector_df86c.zip");
        assert_eq!(parsed.nexus_mod_id, None);
        assert!(parsed.display_name.to_ascii_lowercase().contains("eternalmodinjector"));
    }

    #[test]
    fn hosted_names_are_only_accepted_when_they_resemble_the_download()
    {
        assert!(is_name_match(Some("RE Framework"), "RE Framework"));
        assert!(is_name_match(Some("REFramework"), "RE Framework"));
        assert!(is_name_match(Some("Prop Vehicles Project"), "Prop Vehicles Project"));
        assert!(!is_name_match(Some("Some Unrelated Mod"), "Prop Vehicles Project"));
        assert!(!is_name_match(None, "Prop Vehicles Project"));
    }

    #[test]
    fn lists_only_game_buckets_not_extensions_by_default()
    {
        let root = test_fixture("list");
        fs::create_dir_all(root.join("downloads").join("gta4")).fixture("create bucket");
        fs::create_dir_all(root.join("downloads").join("site")).fixture("create site");
        fs::write(root.join("downloads").join("gta4").join("Fix-10-1-1700000000.zip"), b"zip")
            .fixture("write download");
        fs::write(root.join("downloads").join("site").join("Extension 12 1 2026.zip"), b"zip")
            .fixture("write extension");
        let downloads =
            list_vortex_downloads_from(&root.join("downloads"), ExtensionFilter::Exclude).fixture("list");
        assert_eq!(downloads.len(), 1);
        assert_eq!(downloads[0].game_id, "gta4");
        assert_eq!(downloads[0].nexus_mod_id, Some(SAMPLE_DOWNLOAD_ID));
        let with_extensions =
            list_vortex_downloads_from(&root.join("downloads"), ExtensionFilter::Include).fixture("list extensions");
        assert_eq!(with_extensions.len(), SAMPLE_DOWNLOAD_COUNT);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn dry_run_selects_the_game_bucket_and_reports_the_filename_identity()
    {
        let root = test_fixture("dry_run");
        let downloads = root.join("downloads");
        fs::create_dir_all(downloads.join("gta4")).fixture("create bucket");
        fs::write(
            downloads
                .join("gta4")
                .join("Prop Vehicles Project-233008-1.4-1700000000.zip"),
            b"placeholder",
        )
        .fixture("write download");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let report = import_vortex_downloads_from(
            &downloads,
            &game_root,
            &VortexImportOptions {
                vortex_game: Some("gta4".to_string()),
                dry_run: true,
                fetch_metadata: false,
                ..Default::default()
            },
        )
        .fixture("dry run");
        assert_eq!(report.imported, 1);
        assert_eq!(report.entries[0].status, "would import");
        assert_eq!(report.entries[0].display_name, "Prop Vehicles Project");
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            report.entries[0].mod_id.as_deref(),
            Some("prop_vehicles_project-233008-1.4-1700000000")
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn imports_a_vortex_archive_and_seeds_its_display_name()
    {
        use std::io::Write;
        let root = test_fixture("import");
        let downloads = root.join("downloads");
        fs::create_dir_all(downloads.join("gta4")).fixture("create bucket");
        let archive = downloads
            .join("gta4")
            .join("Test Mod-123-1.0-1700000000.zip");
        let file = fs::File::create(&archive).fixture("create zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("modloader/TestMod/readme.txt", options)
            .fixture("start zip entry");
        zip.write_all(b"A test mod.").fixture("write zip entry");
        zip.start_file("modloader/TestMod/model.dff", options)
            .fixture("start zip model");
        zip.write_all(b"model").fixture("write zip model");
        zip.finish().fixture("finish zip");

        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let report = import_vortex_downloads_from(
            &downloads,
            &game_root,
            &VortexImportOptions {
                vortex_game: Some("gta4".to_string()),
                dry_run: false,
                fetch_metadata: false,
                ..Default::default()
            },
        )
        .fixture("import");
        assert_eq!(report.imported, 1, "{:?}", report.entries);
        assert_eq!(report.entries[0].display_name, "Test Mod");
        let state = state_directory(&game_root);
        let config_path = state.join("mods").join("test_mod-123-1.0-1700000000").join("mod.json");
        assert!(config_path.is_file(), "mod config written");
        let display = read_display_meta(&state);
        let record = display
            .get("test_mod-123-1.0-1700000000")
            .fixture("display record");
        assert_eq!(record.title.as_deref(), Some("Test Mod"));
        assert_eq!(record.version.as_deref(), Some("1.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(record.nexus_mod_id, Some(SAMPLE_RECORD_ID));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn test_fixture(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-vortex-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root).fixture("remove old fixture");
        }
        fs::create_dir_all(&root).fixture("create fixture");
        return root;
    }
}
