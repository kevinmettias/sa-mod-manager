//! Imports selected Vortex downloads into a managed game root and reports each outcome.

use super::{
    Serialize, Path, AppError, vortex_downloads_root, ensure_gta_install, vortex_game_for_root,
    VortexDownload, list_vortex_downloads_from, ExtensionFilter, is_vortex_game_match,
    acquire_run_lock, normalize_path, package_id, state_directory, CommandOptions, BTreeSet,
    PathBuf, import_package_with_options, OptionSelection, RootRefresh, fs, read_mod_config_json,
    apply_vortex_display, VortexDisplayRequest,
};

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

pub(super) fn import_vortex_downloads_from(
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
    let domain = super::super::update_check::default_nexus_domain(game_root).map(str::to_string);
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
            report.skipped = report.skipped.saturating_add(1);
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
            report.imported = report.imported.saturating_add(1);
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
                report.failed = report.failed.saturating_add(1);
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
pub(super) struct VortexImportRecord<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) mod_id: &'a str,
    pub(super) download: VortexDownload,
    pub(super) domain: Option<&'a str>,
    pub(super) fetch_metadata: bool,
}

pub(super) fn existing_package_paths(game_root: &Path) -> BTreeSet<String>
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

pub(super) fn record_vortex_import(record: VortexImportRecord<'_>, report: &mut VortexImportReport)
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
    report.imported = report.imported.saturating_add(1);
}
