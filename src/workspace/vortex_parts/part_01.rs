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
