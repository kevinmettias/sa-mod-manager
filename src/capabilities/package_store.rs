//! Loading adapter packages from the installed and bundled roots: manifest
//! parsing, contract checks (MM-D20), typed lookup and content identity.

use crate::model::Severity;
use crate::prelude::*;
use sa_mod_manager_content_identity::{sha256_file, tree_digest, TreeFile};

/// The contract version this host implements.
pub(crate) const HOST_CONTRACT: &str = "1.0-draft";

const PACKAGE_MANIFEST_NAME: &str = "package.toml";

const KNOWN_ENVELOPE_KEYS: [&str; 7] = [
    "id",
    "version",
    "contract",
    "adapter",
    "capabilities",
    "depends",
    "compiled_adapter",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ContractStage
{
    Draft,
    Release,
}

/// A contract version: `MAJOR.MINOR`, where `-draft` sorts before the same
/// release.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ContractVersion
{
    major: u32,
    minor: u32,
    stage: ContractStage,
}

impl ContractVersion
{
    /// Parse `MAJOR.MINOR` or `MAJOR.MINOR-draft`.
    pub(crate) fn parse(text: &str) -> Result<Self, String>
    {
        let Some((major_text, rest)) = text.split_once('.') else
        {
            return Err(format!("`{text}` is not MAJOR.MINOR"));
        };
        let (minor_text, stage) = match rest.strip_suffix("-draft")
        {
            Some(minor) => (minor, ContractStage::Draft),
            None => (rest, ContractStage::Release),
        };
        let major = parse_version_part("major", major_text)?;
        let minor = parse_version_part("minor", minor_text)?;
        return Ok(Self { major, minor, stage });
    }
}

fn parse_version_part(label: &str, text: &str) -> Result<u32, String>
{
    if text.is_empty() || !text.chars().all(|character| character.is_ascii_digit())
    {
        return Err(format!("{label} `{text}` is not a number"));
    }
    return text
        .parse::<u32>()
        .map_err(|err| format!("{label} `{text}`: {err}"));
}

/// Which root a package was loaded from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PackageSourceKind
{
    Configured,
    Installed,
    Bundled,
}

/// A lower-precedence package with the same id that a record shadows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PackageShadow
{
    pub(crate) source: PackageSourceKind,
    pub(crate) source_root: PathBuf,
}

/// Package roots in precedence order: configured folders, then installed,
/// then bundled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackageRoots
{
    pub(crate) configured: Vec<PathBuf>,
    pub(crate) installed: PathBuf,
    pub(crate) bundled: PathBuf,
}

/// The validated contents of one loaded package.
/// How a package's game is recognized on disk: executable names relative to
/// the game root (or a nested root folder below a wrapper), as declared by the
/// `discovery` capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DiscoverySpec
{
    pub(crate) executables: Vec<String>,
    pub(crate) nested_roots: Vec<String>,
    /// Loader/proxy file names the game loads from its root; a package copy
    /// never overwrites one and process detection knows the executable names.
    pub(crate) loaders: Vec<String>,
    /// Folder markers that must also exist at the matched game root.
    pub(crate) directories: Vec<String>,
}

impl DiscoverySpec
{
    /// Whether `root` is this game's install: an executable is present either
    /// directly in `root` or inside one of the declared nested root folders.
    pub(crate) fn matches_root(&self, root: &Path) -> bool
    {
        return self.matched_install(root).is_some();
    }

    /// The actual game root and executable name when `root` (or one of its
    /// declared nested roots) contains a declared executable.
    pub(crate) fn matched_install(&self, root: &Path) -> Option<(PathBuf, String)>
    {
        for executable in &self.executables
        {
            if root.join(executable).is_file() && self.has_directory_markers(root)
            {
                return Some((root.to_path_buf(), executable.clone()));
            }
            for nested in &self.nested_roots
            {
                let nested_root = root.join(nested);
                if nested_root.join(executable).is_file() && self.has_directory_markers(&nested_root)
                {
                    return Some((nested_root, executable.clone()));
                }
            }
        }
        return None;
    }

    fn has_directory_markers(&self, root: &Path) -> bool
    {
        return self
            .directories
            .iter()
            .all(|directory| root.join(directory).is_dir());
    }
}

/// Where a package's game puts each kind of content, declared by the
/// `placement` capability as a destination map: target kind key -> relative
/// folder under the game root. `{package}` in a destination is replaced by the
/// installing package id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlacementSpec
{
    /// Placement strategy this policy executes (declared in
    /// `placement.toml`); execution dispatches on it and reporting reads it.
    // strategy-selection: strategy
    pub(crate) strategy: Option<crate::game::PlacementStrategy>,
    pub(crate) destinations: std::collections::BTreeMap<DestinationId, String>,
    /// Folder prefixes a package source may already carry as a game-tree path
    /// (`update/`, `common/`, ...); the tree is kept from that segment onward.
    pub(crate) overlay_folders: Vec<String>,
    /// Wrapper folder names that name the game itself and are stripped.
    pub(crate) root_aliases: Vec<String>,
    /// Readme phrases that name the install folder for this package.
    pub(crate) root_phrases: Vec<String>,
    /// Game-folder names readme placement treats as game directories beside
    /// the readme's named folders.
    pub(crate) game_directories: Vec<String>,
    /// Game asset folders a readme line may name as copy destinations or
    /// sources ("data", "models", ...).
    pub(crate) readme_asset_folders: Vec<String>,
    /// Readme target destinations by canonical word (`cleo`, `modloader`,
    /// `scripts`, `plugins`, `gta3_img`).
    pub(crate) readme_targets: std::collections::BTreeMap<DestinationId, String>,
    /// Readme target keys naming archive-folders whose contents install inside
    /// a package loader tree (`gta3_img` in the bundled package data).
    pub(crate) readme_archive_targets: Vec<String>,
    /// Whether an unrecognized top-level payload folder keeps its own name
    /// under the game root instead of flattening into it.
    pub(crate) keep_unknown_folders: bool,
    /// Whether a package source carrying a declared game-tree prefix
    /// (`update/...`, `Mods/...`) keeps that tree. False for a ModLoader game
    /// whose game-tree names are readme vocabulary rather than overlay roots.
    pub(crate) preserve_source_trees: bool,
    /// Runtime capabilities this package provides (for example a mod loader);
    /// destinations may require one through `runtime_requirements`.
    pub(crate) runtime_providers: Vec<String>,
    /// Destination key -> runtime capability it requires. A destination whose
    /// required runtime this package does not provide falls back to the
    /// package's direct-managed destination instead of claiming a runtime the
    /// game does not have.
    pub(crate) runtime_requirements: BTreeMap<DestinationId, String>,
    /// Destination key of the package's loader tree (for readme overlay
    /// placement), when the package declares one.
    pub(crate) loader_destination: Option<DestinationId>,
    /// Order in which destination kinds apply, lowest first.
    pub(crate) apply_order: Vec<DestinationId>,
    /// Legacy destination spelling aliases (`cleo_plugin` -> `cleo_plugins`).
    pub(crate) destination_aliases: BTreeMap<String, DestinationId>,
    /// Semantic role (`loader`, `script`, `scripts`, `plugins`) -> readme target key.
    pub(crate) readme_target_roles: BTreeMap<String, DestinationId>,
}

/// One package-defined content component: a recognition rule for a game's own
/// mod file kinds. Matching files become direct-managed content the package's
/// placement destination map routes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PackageComponentRule
{
    pub(crate) id: ComponentId,
    pub(crate) contains: Vec<String>,
    pub(crate) prefixes: Vec<String>,
    pub(crate) suffixes: Vec<String>,
    /// Package-selected placement route for this component (open id + report
    /// label); `None` means the rule only classifies content.
    #[serde(skip_serializing)]
    pub(crate) strategy: Option<TargetStrategy>,
    /// Whether the generic route detector creates a candidate for this rule.
    pub(crate) route: bool,
    /// Whether the candidate's source root is the top-level folder.
    pub(crate) top_root: bool,
    /// Whether route detection only accepts `contains` matches in the first
    /// path segment (a root folder), while classification may still match
    /// anywhere.
    pub(crate) root_only: bool,
    /// Engine-neutral semantic role this component plays in package policy
    /// (for example `plugin`, `script`, `loader`, `loader-content`). The host
    /// queries rules by role instead of naming a component family.
    pub(crate) role: Option<String>,
    /// Optional package-authored report note for the detected candidate.
    pub(crate) note: Option<String>,
}

impl PackageComponentRule
{
    /// Whether a lowercased package path matches this component rule with the
    /// same semantics built-in component rules use: `contains` at a path or
    /// stem boundary, a path prefix, or a file suffix.
    pub(crate) fn matches(&self, lower: &str) -> bool
    {
        if self.prefixes.iter().any(|prefix| lower.starts_with(prefix.as_str()))
        {
            return true;
        }
        if self.suffixes.iter().any(|suffix| lower.ends_with(suffix.as_str()))
        {
            return true;
        }
        for needle in &self.contains
        {
            if needle.is_empty()
            {
                continue;
            }
            for (position, _) in lower.char_indices()
            {
                let Some(rest) = lower.get(position..) else
                {
                    continue;
                };
                if rest.starts_with(needle.as_str()) && is_boundary(lower, position)
                {
                    return true;
                }
            }
        }
        return false;
    }
}

fn is_boundary(text: &str, position: usize) -> bool
{
    if position == 0
    {
        return true;
    }
    return !text
        .get(..position)
        .and_then(|prefix| prefix.chars().next_back())
        .map(|character| character.is_ascii_alphanumeric())
        .unwrap_or(false);
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct ComponentsSpec
{
    pub(crate) rules: Vec<PackageComponentRule>,
}

/// One path-vocabulary context hint a package declares in
/// `context-rules.toml`: any alias appearing in a package path adds the hint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ContextRuleSpec
{
    pub(crate) aliases: Vec<String>,
    pub(crate) hint: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct ContextRulesSpec
{
    pub(crate) rules: Vec<ContextRuleSpec>,
}

/// One detection-only runtime dependency a package declares in
/// `dependencies.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct DependencySpec
{
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) files: Vec<String>,
    pub(crate) folders: Vec<String>,
    pub(crate) optional: bool,
    pub(crate) required_by: Vec<String>,
    pub(crate) notes: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct DependenciesSpec
{
    pub(crate) dependencies: Vec<DependencySpec>,
}

/// One runtime-layer presence check a package declares in `infrastructure.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct InfrastructureCheckSpec
{
    pub(crate) label: String,
    pub(crate) path: String,
    /// Optional doctor finding severity (`error`, `warning` or `info`) when
    /// the check is missing.
    // typed-selection: missing_severity
    pub(crate) missing_severity: Option<Severity>,
}

/// The optional ASI-loader check: any installed marker proves the loader is
/// present, otherwise the checklist reports the default file as missing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct InfrastructureLoaderSpec
{
    pub(crate) label: String,
    pub(crate) default_path: String,
    pub(crate) markers: Vec<String>,
    pub(crate) provider_files: Vec<String>,
    pub(crate) requirement: String,
    pub(crate) search_folders: Vec<String>,
    pub(crate) missing_title: Option<String>,
}

/// One runtime library whose ASI a deployed mod kind needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InfrastructureRuntimeSpec
{
    pub(crate) name: String,
    pub(crate) asi: String,
    pub(crate) folder: String,
    // typed-selection: kind
    pub(crate) kind: RuntimeKind,
    /// CLEO plugin folder relative to `folder` when no placement destination
    /// overrides it.
    pub(crate) plugins_folder: Option<String>,
    /// CLEO modules folder relative to `folder` when no placement destination
    /// overrides it.
    pub(crate) modules_folder: Option<String>,
    /// Files relative to `folder` whose presence marks a CLEO5 install.
    pub(crate) cleo5_markers: Vec<String>,
    /// Bundled CLEO5 plugin file-name prefix.
    pub(crate) cleo5_plugin_prefix: Option<String>,
    /// Bundled CLEO5 plugin file extension (without dot).
    pub(crate) cleo5_plugin_extension: Option<String>,
    /// Legacy plugin file names the runtime refuses to load.
    pub(crate) blacklisted_plugins: Vec<String>,
    /// Config file relative to `folder` (for example `.cleo_config.ini`).
    pub(crate) config_file: Option<String>,
    /// Opcode database relative to `folder` (for example `.config/sa.json`).
    pub(crate) opcode_database: Option<String>,
    /// Text-key folder relative to `folder` when no placement destination
    /// overrides it.
    pub(crate) text_folder: Option<String>,
    /// Runtime save-data folder relative to `folder` when no placement
    /// destination overrides it.
    pub(crate) saves_folder: Option<String>,
    /// Plugin names the runtime ships, listed by the inventory checklist.
    pub(crate) bundled_plugins: Vec<String>,
    /// Runtime log file relative to `folder`.
    pub(crate) log_file: Option<String>,
    /// Runtime-owned files skipped from unmanaged overwrite reports.
    pub(crate) infrastructure_files: Vec<String>,
    /// Config keys whose values the runtime viewer highlights, with
    /// plain-language notes keyed by config key.
    pub(crate) config_highlights: std::collections::BTreeMap<String, String>,
    /// Script extension → runtime label for inventory output.
    pub(crate) script_version_labels: std::collections::BTreeMap<String, String>,
    /// Label used for a script extension without a specific version label.
    pub(crate) script_version_default: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct InfrastructureSpec
{
    pub(crate) checks: Vec<InfrastructureCheckSpec>,
    pub(crate) loader: Option<InfrastructureLoaderSpec>,
    pub(crate) runtimes: Vec<InfrastructureRuntimeSpec>,
    pub(crate) script_hooks: Vec<String>,
}

impl InfrastructureSpec
{
    /// The one declared runtime of `kind`. More than one claiming runtime is
    /// an ambiguity, not a first-runtime win.
    // multi-match-resolution: runtime kind lookup
    pub(crate) fn runtime_for_kind(&self, kind: RuntimeKind) -> Option<&InfrastructureRuntimeSpec>
    {
        let mut found: Option<&InfrastructureRuntimeSpec> = None;
        for runtime in &self.runtimes
        {
            if runtime.kind == kind
            {
                let ambiguous = found.is_some();
                if ambiguous
                {
                    return None;
                }
                found = Some(runtime);
            }
        }
        return found;
    }
}

/// One launchable variant a package declares: an edition or episode set with
/// its own executable names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct VariantSpec
{
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) executables: Vec<String>,
    pub(crate) optional_executables: Vec<String>,
    pub(crate) episodes: Vec<String>,
    pub(crate) episode_markers: Vec<VariantEpisodeMarker>,
    pub(crate) requires_file: Option<String>,
    pub(crate) marker_file: Option<String>,
    pub(crate) marker_contains: Option<String>,
    pub(crate) marker_lacks: Option<String>,
}

/// An episode variant selected by a folder present at the game root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct VariantEpisodeMarker
{
    pub(crate) label: String,
    pub(crate) folder: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct VariantsSpec
{
    pub(crate) variants: Vec<VariantSpec>,
}

/// One runtime requirement a package's game needs to load mods, checked at the
/// game root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct BootstrapCheckSpec
{
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    /// Alternative paths where any one satisfies the check (`path` itself is
    /// also accepted).
    pub(crate) alternatives: Vec<String>,
    pub(crate) required: bool,
    /// When set, the check only counts as required if this file contains the
    /// given text (case-insensitive).
    pub(crate) required_when_path: Option<String>,
    pub(crate) required_when_contains: Option<String>,
    pub(crate) directory: bool,
}

/// An executable whose large-address-aware PE flag a package's bootstrap
/// report checks. Present files get a check entry; absent files are skipped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct BootstrapLaaSpec
{
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    /// Detail shown when the executable is not large-address-aware.
    pub(crate) missing_detail: String,
}

/// A game executable a package's bootstrap report checks: the first present
/// alternative is inspected for its detected version and large-address-aware
/// PE flag, and `require_*` selects which of those the check demands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct BootstrapExecutableSpec
{
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) alternatives: Vec<String>,
    pub(crate) required: bool,
    pub(crate) require_laa: bool,
    pub(crate) require_cleo_supported_version: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct BootstrapSpec
{
    /// Bootstrap strategy this policy executes (declared in
    /// `bootstrap.toml`); execution dispatches on it and reporting reads it.
    // strategy-selection: strategy
    pub(crate) strategy: Option<crate::game::BootstrapStrategy>,
    pub(crate) executables: Vec<BootstrapExecutableSpec>,
    pub(crate) checks: Vec<BootstrapCheckSpec>,
    pub(crate) large_address_aware: Vec<BootstrapLaaSpec>,
}

/// A log file the package's game writes and a substring that marks a problem.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct DiagnosticsLogSpec
{
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) path: String,
    pub(crate) contains: String,
    // typed-selection: severity
    pub(crate) severity: Severity,
}

/// A runtime log a failed run's tail explains, with how many trailing lines to
/// keep. Declared by `diagnostics.toml` so last-run tails come from package
/// data rather than a compiled per-game table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct RuntimeLogSpec
{
    pub(crate) path: String,
    pub(crate) lines: usize,
}

/// Health checks and log findings a package declares for its game root;
/// `doctor` reports missing required checks as errors and optional ones as
/// warnings, and log matches at the declared severity. `runtime_logs` names
/// the loader/script-hook logs whose tails `last-run` prints.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct DiagnosticsSpec
{
    pub(crate) checks: Vec<BootstrapCheckSpec>,
    pub(crate) logs: Vec<DiagnosticsLogSpec>,
    pub(crate) runtime_logs: Vec<RuntimeLogSpec>,
}

/// The external executable codec contract version this host understands.
pub(crate) use sa_mod_manager_plugin_host::EXTERNAL_CODEC_CONTRACT;

/// A codec a package ships as an external module outside the host's compiled
/// implementations. The host validates the declaration and executes the module
/// in its WebAssembly sandbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ExternalCodecSpec
{
    pub(crate) id: CodecId,
    pub(crate) module: String,
    pub(crate) contract: String,
    /// Absolute path to the validated module file. Kept out of serialized
    /// package data; execution reads the module from this resolved location.
    #[serde(skip_serializing)]
    pub(crate) module_path: PathBuf,
}

/// A capability a package-declared codec module implements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BuiltinCodecCapability
{
    ItemNames,
    SourceIdentity,
    MapImage,
    DecryptSave,
    MarkerPositions,
}

/// A codec module a package declares active for its game, either as one exact
/// codec id or a codec-id family.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BuiltinCodecSpec
{
    Exact
    {
        id: CodecId,
        module: String,
        contract: String,
        module_path: PathBuf,
        capabilities: Vec<BuiltinCodecCapability>,
    },
    Family
    {
        namespace: String,
        suffix: String,
        module: String,
        contract: String,
        module_path: PathBuf,
        capabilities: Vec<BuiltinCodecCapability>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct CodecsSpec
{
    pub(crate) codecs: Vec<ExternalCodecSpec>,
    pub(crate) builtins: Vec<BuiltinCodecSpec>,
}

/// The external executable plugin contract version this host understands for
/// operations beyond codecs.
pub(crate) use sa_mod_manager_plugin_host::EXTERNAL_PLUGIN_CONTRACT;

/// An executable plugin module a package declares for named host operations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ExternalPluginSpec
{
    pub(crate) id: CodecId,
    pub(crate) module: String,
    pub(crate) contract: String,
    pub(crate) operations: Vec<String>,
    #[serde(skip_serializing)]
    pub(crate) module_path: PathBuf,
}

impl ExternalPluginSpec
{
    /// Whether this plugin declares the typed host operation it is asked to
    /// execute. Package declarations are validated against the same vocabulary
    /// so a manifest spelling and host dispatch cannot drift apart.
    pub(crate) fn declares_operation(
        &self,
        operation: crate::capabilities::PluginOperation,
    ) -> bool
    {
        return self
            .operations
            .iter()
            .any(|declared| return declared == operation.id());
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct PluginsSpec
{
    pub(crate) plugins: Vec<ExternalPluginSpec>,
}

/// A strategy a package contributes to a policy concern (`deployment`,
/// `launch`, `conflicts` or `load-order`), executed by one of the package's
/// plugins through the concern's operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ExternalStrategySpec
{
    pub(crate) id: StrategyId,
    pub(crate) concern: StrategyConcern,
    pub(crate) plugin: CodecId,
}

/// Package-contributed strategies declared in `strategies.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct StrategiesSpec
{
    pub(crate) strategies: Vec<ExternalStrategySpec>,
}

/// Package-shape classification rules declared in `shapes.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct ShapesSpec
{
    pub(crate) content_extensions: Vec<String>,
    pub(crate) rules: Vec<PackageShapeRule>,
}

/// Package-declared content categories from `categories.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct ContentCategoriesSpec
{
    pub(crate) rules: Vec<ContentCategoryRule>,
}

/// Ordering policy a package declares for its game's mods.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LoadOrderSpec
{
    /// `profile` orders by the profile's load order then id; `alphabetical`
    /// orders enabled mods by id alone.
    // strategy-selection: strategy
    pub(crate) strategy: crate::game::LoadOrderStrategy,
}

/// One runtime file an adopted profile keeps visible, labelled for the report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct AdoptBootstrapItem
{
    pub(crate) label: String,
    pub(crate) path: String,
}

/// How a package's live game folder is adopted in place: game-relative loose
/// folders and runtime files reported as already present.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct AdoptSpec
{
    /// `loose` (folder trees), `modloader` (ModLoader sandbox adoption) or
    /// `mods-tree` (a `Mods/` folder tree plus runtime patch content).
    // typed-selection: style
    pub(crate) style: Option<AdoptStyle>,
    /// Package shape written on an adopted local mod config.
    pub(crate) shape: Option<PackageShape>,
    pub(crate) folders: Vec<String>,
    /// Root folder names for a `mods-tree` layout (for example `Mods`, `mods`).
    pub(crate) mods_folders: Vec<String>,
    pub(crate) bootstrap: Vec<AdoptBootstrapItem>,
    /// Folder names that are a runtime patch's own core content rather than
    /// user mods.
    pub(crate) runtime_patch_names: Vec<String>,
    pub(crate) runtime_patch_prefixes: Vec<String>,
    /// ModLoader child folders adoption ignores as runtime content.
    pub(crate) ignored_folders: Vec<String>,
    /// Game-relative folders reported as bootstrap inventory when present.
    pub(crate) bootstrap_folders: Vec<String>,
    /// Root ASI file names reported as runtime bootstrap rather than user mods.
    pub(crate) runtime_files: Vec<String>,
    /// Game-relative direct edits listed by adoption without attribution.
    pub(crate) direct_paths: Vec<String>,
    /// Folder whose game-tree file list adoption counts (for example `CLEO`).
    pub(crate) counted_folder: Option<String>,
    /// Package-specific warnings reported by loose-folder adoption.
    pub(crate) warnings: Vec<String>,
}

/// A store launcher program a launch hands off to, identified by its program
/// name and a folder fragment that tells it apart from any other program of
/// the same name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PlatformLauncherSpec
{
    pub(crate) program: String,
    pub(crate) folder: String,
}

/// Launch behavior a package declares: game programs that play the game
/// themselves, game programs that hand off to a store launcher, and the store
/// launcher programs themselves.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct LaunchSpec
{
    /// Launch strategy this policy executes (declared in `launch.toml`);
    /// reporting and launch resolution read this same field.
    // strategy-selection: strategy
    pub(crate) strategy: Option<crate::game::LaunchStrategy>,
    pub(crate) direct_programs: Vec<String>,
    pub(crate) platform_launcher_games: Vec<String>,
    pub(crate) platform_launchers: Vec<PlatformLauncherSpec>,
}

/// Game metadata and external integration identifiers a package declares in
/// `game.toml`: a display name, a Nexus game domain and a Vortex game bucket.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct GameMetadataSpec
{
    pub(crate) name: Option<String>,
    pub(crate) nexus: Option<String>,
    pub(crate) vortex: Option<String>,
    pub(crate) vortex_aliases: Vec<String>,
    pub(crate) online_services: Option<bool>,
    pub(crate) offline_launch_args: Vec<String>,
    pub(crate) modloader_runtime: Option<bool>,
    pub(crate) placement_rules: Vec<String>,
    pub(crate) openiv_scaffold: Option<bool>,
    /// OpenIV `assembly.xml` package target name (`ui.openiv_target`).
    pub(crate) openiv_target: Option<String>,
    /// Human game name in the OpenIV scaffold README (`ui.openiv_game_name`).
    pub(crate) openiv_game_name: Option<String>,
    /// Content extensions packaged by default by an OpenIV export.
    pub(crate) openiv_extensions: Vec<String>,
    // typed-selection: doctor_profile
    pub(crate) doctor_profile: Option<DoctorProfile>,
}

/// An extension a package's game cannot install by copying, and the external
/// tool that applies it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ManualPayloadRuleSpec
{
    pub(crate) extensions: Vec<String>,
    pub(crate) tool: String,
    pub(crate) reason: String,
}

/// A game's add-on pack layout: packs copied under `official_folder` also need
/// listing in the game's pack list, so a copied pack stays a manual step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct AddonPacksSpec
{
    pub(crate) official_folder: String,
}

/// Asset family an extension belongs to (`texture`, `model`), for asset-level
/// composition and conflict grouping.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct AssetFamilySpec
{
    pub(crate) family: String,
    pub(crate) extensions: Vec<String>,
}

/// A content risk rule a package declares in `compatibility.toml`'s
/// `[[content.risk]]`: an entry name, suffix or substring that warrants a
/// warning in an analyzed package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct RiskRuleSpec
{
    pub(crate) id: String,
    pub(crate) names: Vec<String>,
    pub(crate) suffixes: Vec<String>,
    pub(crate) contains: Vec<String>,
    pub(crate) message: String,
}

impl RiskRuleSpec
{
    pub(crate) fn matches(&self, lower_path: &str, file_name: &str) -> bool
    {
        return self.names.iter().any(|name| name == file_name)
            || self.suffixes.iter().any(|suffix| lower_path.ends_with(suffix.as_str()))
            || self.contains.iter().any(|fragment| lower_path.contains(fragment.as_str()));
    }
}

/// Content-rule data a package declares in `compatibility.toml`'s `[content]`
/// table: how the game loads loose overrides, whose folders overlay it,
/// which folder names select a game edition and which extensions form an asset
/// family.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub(crate) struct ContentRulesSpec
{
    pub(crate) loose_overlay_folder: Option<String>,
    pub(crate) loose_game_folders: Vec<String>,
    pub(crate) loose_extensions: Vec<String>,
    pub(crate) game_directories_below_root_only: bool,
    pub(crate) variant_folders: Vec<String>,
    pub(crate) scripts_folder_root: bool,
    pub(crate) mods_folder_mod_root: bool,
    pub(crate) add_on_delivery_support: bool,
    pub(crate) is_64_bit: bool,
    pub(crate) asset_families: Vec<AssetFamilySpec>,
    pub(crate) modloader_overlay_folders: Vec<String>,
    pub(crate) user_data_suffixes: Vec<String>,
    pub(crate) user_data_names: Vec<String>,
    pub(crate) user_data_prefixes: Vec<String>,
    /// File names the game's ModLoader-style data mergers combine by record.
    pub(crate) mergeable_files: Vec<String>,
    /// File suffixes (for example `.ide`) merged by record in ModLoader folders.
    pub(crate) mergeable_suffixes: Vec<String>,
    /// Loader data files read by name without record merging.
    pub(crate) override_only_loader_data: Vec<String>,
    /// Game-relative folders mapped to the extensions (no leading dot) a
    /// vanilla baseline tracks inside them.
    pub(crate) baseline_folders: std::collections::BTreeMap<String, Vec<String>>,
    /// Package-declared content risk rules applied during package analysis.
    pub(crate) risk_rules: Vec<RiskRuleSpec>,
    /// Lowercased file-name fragments that identify a plugin config file.
    pub(crate) plugin_config_names: Vec<String>,
    /// Lowercased path suffixes that identify a main-script replacement.
    pub(crate) script_replacement_suffixes: Vec<String>,
    /// Lowercased game-relative archive folder holding model replacements.
    pub(crate) image_replacement_folder: Option<String>,
    /// Lowercased file suffixes (with leading dot) holding model replacements.
    pub(crate) image_replacement_suffixes: Vec<String>,
    /// Lowercased suffixes of wholesale archive files a package replaces.
    pub(crate) wholesale_archive_suffixes: Vec<String>,
    /// Container archive extensions (no leading dot) a game edits as archives.
    pub(crate) archive_extensions: Vec<String>,
    /// Model/texture/asset extensions the loader streams by resource name.
    pub(crate) streamed_asset_extensions: Vec<String>,
    /// Extensions safe to hardlink or clone into a copy-on-write environment.
    pub(crate) linkable_extensions: Vec<String>,
    /// Extensions the game or a tool may rewrite, always copied in an environment.
    pub(crate) copy_only_extensions: Vec<String>,
    /// Directories under a loader root that are the loader's own state, not user mods.
    pub(crate) loader_state_folders: Vec<String>,
}

/// Content compatibility and manual-step rules a package declares in
/// `compatibility.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct CompatibilitySpec
{
    pub(crate) manual_payloads: Vec<ManualPayloadRuleSpec>,
    pub(crate) installer_package_extensions: Vec<String>,
    pub(crate) tool_step_extensions: Vec<String>,
    pub(crate) content: ContentRulesSpec,
    pub(crate) addon_packs: Option<AddonPacksSpec>,
    pub(crate) compatibility_rules: Vec<CompatRuleSpec>,
}

/// A semantic compatibility rule a package declares in
/// `compatibility-rules.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CompatRuleSpec
{
    pub(crate) id: String,
    // typed-selection: kind
    pub(crate) kind: CompatRuleKind,
    #[serde(default)]
    pub(crate) when: Vec<String>,
    #[serde(default)]
    pub(crate) unless: Vec<String>,
    #[serde(default)]
    pub(crate) target: Vec<String>,
    #[serde(default)]
    pub(crate) file: Option<String>,
    #[serde(default)]
    pub(crate) requires: Option<String>,
    #[serde(default)]
    pub(crate) above: Option<String>,
    #[serde(default)]
    pub(crate) below: Option<String>,
    #[serde(default)]
    pub(crate) adapter: Option<String>,
    // typed-selection: severity
    pub(crate) severity: Severity,
    pub(crate) message: String,
    #[serde(default)]
    pub(crate) evidence: Vec<String>,
    #[serde(default)]
    pub(crate) fix: Option<CompatRuleFixSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CompatRuleFixSpec
{
    // typed-selection: kind
    pub(crate) kind: CompatRuleFixKind,
    #[serde(default)]
    pub(crate) file: Option<String>,
    #[serde(default)]
    pub(crate) above: Option<String>,
    #[serde(default)]
    pub(crate) below: Option<String>,
}

/// Loader vocabulary a package declares in `readme.toml`: how its readmes name
/// the loader, rule it out, or name an install without it.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub(crate) struct RuntimeStepSpec
{
    pub(crate) label: String,
    pub(crate) names: Vec<String>,
    pub(crate) files: Vec<String>,
}

/// One recognized package layout a package declares in `readme.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub(crate) struct LayoutRuleSpec
{
    pub(crate) id: String,
    pub(crate) all_components: Vec<String>,
    pub(crate) any_components: Vec<String>,
    pub(crate) path_folders: Vec<String>,
    pub(crate) any_segment_names: Vec<String>,
    pub(crate) file_prefix: Option<String>,
    pub(crate) file_suffix: Option<String>,
    pub(crate) numeric_rest_after_prefix: bool,
    pub(crate) text: String,
}

/// How a readme target word finds its package source: by mirrored game
/// folders, by source extensions, or by matching folder/file names.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub(crate) struct SourceHintSpec
{
    pub(crate) target: String,
    pub(crate) extensions: Vec<String>,
    pub(crate) names: Vec<String>,
    pub(crate) mirror_folders: Vec<String>,
    pub(crate) mention_phrases: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize)]
pub(crate) struct ReadmeSpec
{
    pub(crate) loader_names: Vec<String>,
    pub(crate) loader_veto_phrases: Vec<String>,
    pub(crate) loader_free_phrases: Vec<String>,
    pub(crate) runtime_steps: Vec<RuntimeStepSpec>,
    pub(crate) layouts: Vec<LayoutRuleSpec>,
    pub(crate) source_hints: Vec<SourceHintSpec>,
}

/// One content hazard detector a package declares for its game in
/// `hazards.toml`. Rules examine the profile's deploying content and the game
/// root; `message` is rendered with `{count}`, `{providers}` and `{sample}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HazardRuleSpec
{
    pub(crate) id: String,
    // typed-selection: kind
    pub(crate) kind: HazardRuleKind,
    pub(crate) message: String,
    pub(crate) path: Option<String>,
    pub(crate) prefix: Option<String>,
    pub(crate) suffix: Option<String>,
    pub(crate) loaders: Vec<String>,
    pub(crate) when_loaders_present: Vec<String>,
    pub(crate) folders: Vec<String>,
    pub(crate) marker_files: Vec<String>,
    pub(crate) marker_dirs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct HazardsSpec
{
    pub(crate) rules: Vec<HazardRuleSpec>,
}

/// How a run materializes files into the game folder, declared by
/// `deployment.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DeploymentSpec
{
    // strategy-selection: strategy
    pub(crate) strategy: crate::game::DeploymentStrategy,
}

/// How the game's loader resolves two mods sharing one asset, declared by
/// `conflicts.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConflictsSpec
{
    // strategy-selection: strategy
    pub(crate) strategy: crate::game::ConflictStrategy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LoadedPackage
{
    pub(crate) version: String,
    pub(crate) contract: String,
    /// The open game identity the package declares.
    pub(crate) game: GameId,
    /// Whether this package drives a compiled host adapter implementation.
    pub(crate) compiled_adapter: bool,
    pub(crate) capabilities: Vec<CapabilityId>,
    /// Package-defined capability files the host validates but leaves opaque
    /// for plugins and tools: capability id -> file name in the package folder.
    pub(crate) extension_capabilities: BTreeMap<CapabilityId, String>,
    pub(crate) metadata: Option<GameMetadataSpec>,
    pub(crate) readme: Option<ReadmeSpec>,
    pub(crate) compatibility: Option<CompatibilitySpec>,
    pub(crate) hazards: Option<HazardsSpec>,
    pub(crate) deployment: Option<DeploymentSpec>,
    pub(crate) conflicts: Option<ConflictsSpec>,
    pub(crate) discovery: Option<DiscoverySpec>,
    pub(crate) placement: Option<PlacementSpec>,
    pub(crate) saves: Option<SaveSpec>,
    pub(crate) components: Option<ComponentsSpec>,
    pub(crate) context_rules: Option<ContextRulesSpec>,
    pub(crate) dependencies: Option<DependenciesSpec>,
    pub(crate) infrastructure: Option<InfrastructureSpec>,
    pub(crate) variants: Option<VariantsSpec>,
    pub(crate) bootstrap: Option<BootstrapSpec>,
    pub(crate) diagnostics: Option<DiagnosticsSpec>,
    pub(crate) codecs: Option<CodecsSpec>,
    pub(crate) plugins: Option<PluginsSpec>,
    pub(crate) strategies: Option<StrategiesSpec>,
    pub(crate) shapes: Option<ShapesSpec>,
    pub(crate) content_categories: Option<ContentCategoriesSpec>,
    pub(crate) load_order: Option<LoadOrderSpec>,
    pub(crate) adopt: Option<AdoptSpec>,
    pub(crate) launch: Option<LaunchSpec>,
    pub(crate) depends: Vec<String>,
    pub(crate) content_identity: String,
}

impl LoadedPackage
{
    /// Whether the host has a compiled adapter for this package's open game
    /// id. False means the package is valid data for a game with no compiled
    /// adapter yet: it is merely not runnable here.
    pub(crate) fn is_compiled_adapter(&self) -> bool
    {
        return self.compiled_adapter;
    }
}

/// How a package candidate loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PackageOutcome
{
    Loaded(LoadedPackage),
    Rejected { reason: String },
    Skew { package_contract: String, host_contract: String },
}

/// One package candidate discovered under a root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackageRecord
{
    pub(crate) id: String,
    pub(crate) source: PackageSourceKind,
    pub(crate) source_root: PathBuf,
    pub(crate) directory: PathBuf,
    pub(crate) outcome: PackageOutcome,
    pub(crate) shadows: Vec<PackageShadow>,
}

/// The loaded package set, passed by value to the engines that use it.
#[derive(Clone, Debug, Default)]
pub(crate) struct PackageSet
{
    records: Vec<PackageRecord>,
    plugin_operations: std::sync::Arc<
        std::sync::OnceLock<BTreeMap<String, Global_Plugin_Choice>>,
    >,
}

impl PackageSet
{
    /// Every effective package record, sorted by package id.
    pub(crate) fn records(&self) -> &[PackageRecord]
    {
        return &self.records;
    }

    fn plugin_operation_catalog(&self) -> &BTreeMap<String, Global_Plugin_Choice>
    {
        return self
            .plugin_operations
            .get_or_init(|| return global_plugin_operation_catalog(self));
    }

    /// Find a loaded compiled-adapter package by its open game identity.
    /// There is no default package: a game with no loaded package, or with
    /// more than one loaded compiled package claiming it, returns `None`.
    #[cfg_attr(not(test), allow(dead_code))]
    // multi-match-resolution: compiled package lookup
    pub(crate) fn find(&self, game: &GameId) -> Option<&PackageRecord>
    {
        let mut found: Option<&PackageRecord> = None;
        for record in &self.records
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            if package.is_compiled_adapter() && package.game == *game
            {
                let ambiguous = found.is_some();
                if ambiguous
                {
                    return None;
                }
                found = Some(record);
            }
        }
        return found;
    }

    /// Loaded package ids in dependency order: a package follows everything it
    /// depends on. Ties are broken by id. `load_packages` rejects cycles, so
    /// every loaded package appears.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn dependency_order(&self) -> Vec<&PackageRecord>
    {
        let mut loaded: BTreeMap<&str, &PackageRecord> = BTreeMap::new();
        for record in &self.records
        {
            if matches!(record.outcome, PackageOutcome::Loaded(_))
            {
                loaded.insert(record.id.as_str(), record);
            }
        }
        let mut ordered: Vec<&PackageRecord> = Vec::new();
        let mut emitted: BTreeSet<&str> = BTreeSet::new();
        while ordered.len() < loaded.len()
        {
            let mut progressed = false;
            for (id, record) in &loaded
            {
                if emitted.contains(id)
                {
                    continue;
                }
                let PackageOutcome::Loaded(package) = &record.outcome else
                {
                    continue;
                };
                let ready = dependency_ids(&package.depends).into_iter().all(|dependency| {
                    return !loaded.contains_key(dependency.as_str())
                        || emitted.contains(dependency.as_str());
                });
                if ready
                {
                    ordered.push(record);
                    emitted.insert(id);
                    progressed = true;
                }
            }
            if !progressed
            {
                break;
            }
        }
        return ordered;
    }

    /// The loaded package by id with its dependency packages' additive
    /// capability data resolved: dependency `hazards` rules are merged under
    /// the package's own rules, which win on id collisions. Dependency
    /// packages are not games (no discovery spec), so they never resolve a
    /// root on their own.
    pub(crate) fn resolved(&self, id: &str) -> Option<LoadedPackage>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let mut resolved = package.clone();
        resolved.hazards = self.effective_hazards(id, &mut BTreeSet::new());
        resolved.launch = self.effective_launch(id, &mut BTreeSet::new());
        resolved.compatibility = self.effective_compatibility(id, &mut BTreeSet::new());
        resolved.placement = self.effective_placement(id, &mut BTreeSet::new());
        resolved.saves = self.effective_saves(id, &mut BTreeSet::new());
        let dependencies = self.dependency_precedence(id);
        merge_metadata_dependencies(&mut resolved, &dependencies);
        merge_readme_dependencies(&mut resolved, &dependencies);
        merge_bootstrap_dependencies(&mut resolved, &dependencies);
        merge_diagnostics_dependencies(&mut resolved, &dependencies);
        merge_adopt_dependencies(&mut resolved, &dependencies);
        merge_components_dependencies(&mut resolved, &dependencies);
        merge_context_rules_dependencies(&mut resolved, &dependencies);
        merge_dependencies_dependencies(&mut resolved, &dependencies);
        merge_infrastructure_dependencies(&mut resolved, &dependencies);
        merge_variants_dependencies(&mut resolved, &dependencies);
        merge_codecs_dependencies(&mut resolved, &dependencies);
        merge_plugins_dependencies(&mut resolved, &dependencies);
        merge_strategies_dependencies(&mut resolved, &dependencies);
        merge_scalar_policy_dependencies(&mut resolved, &dependencies);
        merge_discovery_dependencies(&mut resolved, &dependencies);
        return Some(resolved);
    }

    /// Dependency packages of `id` in precedence order: direct dependencies
    /// then their own dependencies, depth first, each loaded package once.
    fn dependency_precedence(&self, id: &str) -> Vec<LoadedPackage>
    {
        let mut ordered = Vec::new();
        let mut visited: BTreeSet<String> = BTreeSet::new();
        self.collect_dependency_packages(id, &mut visited, &mut ordered);
        return ordered;
    }

    fn collect_dependency_packages(
        &self,
        id: &str,
        visited: &mut BTreeSet<String>,
        ordered: &mut Vec<LoadedPackage>,
    )
    {
        let Some(record) = self.records.iter().find(|record| record.id == id) else
        {
            return;
        };
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return;
        };
        for dependency in dependency_ids(&package.depends)
        {
            if !visited.insert(dependency.clone())
            {
                continue;
            }
            let Some(dependency_record) = self.records.iter().find(|record| record.id == dependency)
            else
            {
                continue;
            };
            let PackageOutcome::Loaded(dependency_package) = &dependency_record.outcome else
            {
                continue;
            };
            ordered.push(dependency_package.clone());
            self.collect_dependency_packages(&dependency, visited, ordered);
        }
    }

    /// Dependency packages contribute additive save rules: fewer is more
    /// specific, so a dependency's folders or app id fill only fields the
    /// dependent package leaves empty, while suffixes, prefixes and snapshot
    /// inclusions are unioned.
    fn effective_saves(&self, id: &str, visiting: &mut BTreeSet<String>) -> Option<SaveSpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let declared = package.saves.is_some();
        let mut spec = package.saves.clone().unwrap_or_default();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_saves) = self.effective_saves(&dependency, visiting)
            {
                if spec.strategy.is_none()
                {
                    spec.strategy = dependency_saves.strategy.clone();
                }
                for folder in dependency_saves.documents_folders
                {
                    if !spec.documents_folders.contains(&folder)
                    {
                        spec.documents_folders.push(folder);
                    }
                }
                for (variant, folders) in dependency_saves.variant_documents_folders
                {
                    if spec
                        .variant_documents_folders
                        .iter()
                        .any(|(known, _)| *known == variant)
                    {
                        continue;
                    }
                    spec.variant_documents_folders.push((variant, folders));
                }
                if spec.local_app_data_folder.is_none()
                {
                    spec.local_app_data_folder = dependency_saves.local_app_data_folder;
                }
                if spec.steam_app_id.is_none()
                {
                    spec.steam_app_id = dependency_saves.steam_app_id;
                }
                for suffix in dependency_saves.suffixes
                {
                    if !spec.suffixes.contains(&suffix)
                    {
                        spec.suffixes.push(suffix);
                    }
                }
                for prefix in dependency_saves.digit_prefixes
                {
                    if !spec.digit_prefixes.contains(&prefix)
                    {
                        spec.digit_prefixes.push(prefix);
                    }
                }
                for pair in dependency_saves.digit_prefix_suffixes
                {
                    if !spec.digit_prefix_suffixes.contains(&pair)
                    {
                        spec.digit_prefix_suffixes.push(pair);
                    }
                }
                for file in dependency_saves.snapshot_extra_files
                {
                    if !spec.snapshot_extra_files.contains(&file)
                    {
                        spec.snapshot_extra_files.push(file);
                    }
                }
                for pattern in dependency_saves.snapshot_extra_patterns
                {
                    if !spec.snapshot_extra_patterns.contains(&pattern)
                    {
                        spec.snapshot_extra_patterns.push(pattern);
                    }
                }
                for directory in dependency_saves.snapshot_directories
                {
                    if !spec.snapshot_directories.contains(&directory)
                    {
                        spec.snapshot_directories.push(directory);
                    }
                }
                for file in dependency_saves.snapshot_exclude_files
                {
                    if !spec.snapshot_exclude_files.contains(&file)
                    {
                        spec.snapshot_exclude_files.push(file);
                    }
                }
                for pattern in dependency_saves.snapshot_exclude_patterns
                {
                    if !spec.snapshot_exclude_patterns.contains(&pattern)
                    {
                        spec.snapshot_exclude_patterns.push(pattern);
                    }
                }
                for folder in dependency_saves.game_tree_user_data_folders
                {
                    if !spec.game_tree_user_data_folders.contains(&folder)
                    {
                        spec.game_tree_user_data_folders.push(folder);
                    }
                }
                spec.recursive |= dependency_saves.recursive;
            }
            visiting.remove(&dependency);
        }
        let empty = spec.documents_folders.is_empty()
            && spec.variant_documents_folders.is_empty()
            && spec.local_app_data_folder.is_none()
            && spec.steam_app_id.is_none()
            && spec.suffixes.is_empty()
            && spec.digit_prefixes.is_empty()
            && spec.digit_prefix_suffixes.is_empty()
            && spec.snapshot_extra_files.is_empty()
            && spec.snapshot_extra_patterns.is_empty()
            && spec.snapshot_directories.is_empty()
            && spec.snapshot_exclude_files.is_empty()
            && spec.snapshot_exclude_patterns.is_empty()
            && spec.game_tree_user_data_folders.is_empty()
            && !spec.recursive;
        if !declared && empty
        {
            return None;
        }
        return Some(spec);
    }

    /// Dependency packages contribute placement destinations the dependent
    /// package does not map itself, plus extra overlay folders and wrapper
    /// aliases; the dependent package's own mapping wins on key collisions.
    fn effective_placement(
        &self,
        id: &str,
        visiting: &mut BTreeSet<String>,
    ) -> Option<PlacementSpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let declared = package.placement.is_some();
        let mut strategy = package
            .placement
            .as_ref()
            .and_then(|spec| spec.strategy.clone());
        let mut destinations = package
            .placement
            .as_ref()
            .map(|spec| spec.destinations.clone())
            .unwrap_or_default();
        let mut overlay_folders = package
            .placement
            .as_ref()
            .map(|spec| spec.overlay_folders.clone())
            .unwrap_or_default();
        let mut root_aliases = package
            .placement
            .as_ref()
            .map(|spec| spec.root_aliases.clone())
            .unwrap_or_default();
        let mut root_phrases = package
            .placement
            .as_ref()
            .map(|spec| spec.root_phrases.clone())
            .unwrap_or_default();
        let mut game_directories = package
            .placement
            .as_ref()
            .map(|spec| spec.game_directories.clone())
            .unwrap_or_default();
        let mut readme_asset_folders = package
            .placement
            .as_ref()
            .map(|spec| spec.readme_asset_folders.clone())
            .unwrap_or_default();
        let mut readme_targets = package
            .placement
            .as_ref()
            .map(|spec| spec.readme_targets.clone())
            .unwrap_or_default();
        let mut readme_archive_targets = package
            .placement
            .as_ref()
            .map(|spec| spec.readme_archive_targets.clone())
            .unwrap_or_default();
        let mut keep_unknown_folders = package
            .placement
            .as_ref()
            .is_some_and(|spec| spec.keep_unknown_folders);
        let mut preserve_source_trees = package
            .placement
            .as_ref()
            .is_none_or(|spec| spec.preserve_source_trees);
        let mut runtime_providers = package
            .placement
            .as_ref()
            .map(|spec| spec.runtime_providers.clone())
            .unwrap_or_default();
        let mut runtime_requirements = package
            .placement
            .as_ref()
            .map(|spec| spec.runtime_requirements.clone())
            .unwrap_or_default();
        let mut loader_destination = package
            .placement
            .as_ref()
            .and_then(|spec| spec.loader_destination.clone());
        let mut apply_order = package
            .placement
            .as_ref()
            .map(|spec| spec.apply_order.clone())
            .unwrap_or_default();
        let mut destination_aliases = package
            .placement
            .as_ref()
            .map(|spec| spec.destination_aliases.clone())
            .unwrap_or_default();
        let mut readme_target_roles = package
            .placement
            .as_ref()
            .map(|spec| spec.readme_target_roles.clone())
            .unwrap_or_default();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_placement) = self.effective_placement(&dependency, visiting)
            {
                if strategy.is_none()
                {
                    strategy = dependency_placement.strategy.clone();
                }
                for (destination, target) in dependency_placement.destinations
                {
                    destinations.entry(destination).or_insert(target);
                }
                for (alias, destination) in dependency_placement.destination_aliases
                {
                    destination_aliases.entry(alias).or_insert(destination);
                }
                for (role, key) in dependency_placement.readme_target_roles
                {
                    readme_target_roles.entry(role).or_insert(key);
                }
                for folder in dependency_placement.overlay_folders
                {
                    if !overlay_folders.contains(&folder)
                    {
                        overlay_folders.push(folder);
                    }
                }
                for alias in dependency_placement.root_aliases
                {
                    if !root_aliases.contains(&alias)
                    {
                        root_aliases.push(alias);
                    }
                }
                for phrase in dependency_placement.root_phrases
                {
                    if !root_phrases.contains(&phrase)
                    {
                        root_phrases.push(phrase);
                    }
                }
                for folder in dependency_placement.game_directories
                {
                    if !game_directories.contains(&folder)
                    {
                        game_directories.push(folder);
                    }
                }
                for folder in dependency_placement.readme_asset_folders
                {
                    if !readme_asset_folders.contains(&folder)
                    {
                        readme_asset_folders.push(folder);
                    }
                }
                for (key, target) in dependency_placement.readme_targets
                {
                    readme_targets.entry(key).or_insert(target);
                }
                for key in dependency_placement.readme_archive_targets
                {
                    if !readme_archive_targets.contains(&key)
                    {
                        readme_archive_targets.push(key);
                    }
                }
                keep_unknown_folders |= dependency_placement.keep_unknown_folders;
                preserve_source_trees &= dependency_placement.preserve_source_trees;
                for provider in dependency_placement.runtime_providers
                {
                    if !runtime_providers.contains(&provider)
                    {
                        runtime_providers.push(provider);
                    }
                }
                for (destination, requirement) in dependency_placement.runtime_requirements
                {
                    runtime_requirements.entry(destination).or_insert(requirement);
                }
                if loader_destination.is_none()
                {
                    loader_destination = dependency_placement.loader_destination;
                }
                if apply_order.is_empty() && !dependency_placement.apply_order.is_empty()
                {
                    apply_order = dependency_placement.apply_order;
                }
            }
            visiting.remove(&dependency);
        }
        if !declared
            && destinations.is_empty()
            && overlay_folders.is_empty()
            && root_aliases.is_empty()
            && root_phrases.is_empty()
            && game_directories.is_empty()
            && readme_asset_folders.is_empty()
            && readme_targets.is_empty()
            && readme_archive_targets.is_empty()
            && destination_aliases.is_empty()
            && readme_target_roles.is_empty()
            && !keep_unknown_folders
        {
            return None;
        }
        return Some(PlacementSpec {
            strategy,
            destinations,
            overlay_folders,
            root_aliases,
            root_phrases,
            game_directories,
            readme_asset_folders,
            readme_targets,
            readme_archive_targets,
            keep_unknown_folders,
            preserve_source_trees,
            runtime_providers,
            runtime_requirements,
            loader_destination,
            apply_order,
            destination_aliases,
            readme_target_roles,
        });
    }

    /// Dependency packages contribute additive compatibility rules: manual
    /// payload rules for extensions the dependent package has not claimed, and
    /// tool-step extension lists. Content flags and add-on layout remain the
    /// dependent package's own.
    fn effective_compatibility(
        &self,
        id: &str,
        visiting: &mut BTreeSet<String>,
    ) -> Option<CompatibilitySpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let declared = package.compatibility.is_some();
        let mut spec = package.compatibility.clone().unwrap_or_default();
        let mut seen_extensions: BTreeSet<String> = spec
            .manual_payloads
            .iter()
            .flat_map(|rule| rule.extensions.iter().cloned())
            .collect();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_spec) = self.effective_compatibility(&dependency, visiting)
            {
                for rule in dependency_spec.manual_payloads
                {
                    let extensions: Vec<String> = rule
                        .extensions
                        .into_iter()
                        .filter(|extension| seen_extensions.insert(extension.clone()))
                        .collect();
                    if extensions.is_empty()
                    {
                        continue;
                    }
                    spec.manual_payloads.push(ManualPayloadRuleSpec {
                        extensions,
                        tool: rule.tool,
                        reason: rule.reason,
                    });
                }
                for extension in dependency_spec.installer_package_extensions
                {
                    if !spec.installer_package_extensions.contains(&extension)
                    {
                        spec.installer_package_extensions.push(extension);
                    }
                }
                for extension in dependency_spec.tool_step_extensions
                {
                    if !spec.tool_step_extensions.contains(&extension)
                    {
                        spec.tool_step_extensions.push(extension);
                    }
                }
                for family in dependency_spec.content.asset_families
                {
                    if let Some(existing) = spec
                        .content
                        .asset_families
                        .iter_mut()
                        .find(|known| known.family == family.family)
                    {
                        for extension in family.extensions
                        {
                            if !existing.extensions.contains(&extension)
                            {
                                existing.extensions.push(extension);
                            }
                        }
                    }
                    else
                    {
                        spec.content.asset_families.push(family);
                    }
                }
                for rule in dependency_spec.compatibility_rules
                {
                    if !spec
                        .compatibility_rules
                        .iter()
                        .any(|known| known.id == rule.id)
                    {
                        spec.compatibility_rules.push(rule);
                    }
                }
                for rule in dependency_spec.content.risk_rules
                {
                    if !spec
                        .content
                        .risk_rules
                        .iter()
                        .any(|known| known.id == rule.id)
                    {
                        spec.content.risk_rules.push(rule);
                    }
                }
                for value in dependency_spec.content.plugin_config_names
                {
                    if !spec.content.plugin_config_names.contains(&value)
                    {
                        spec.content.plugin_config_names.push(value);
                    }
                }
                for value in dependency_spec.content.script_replacement_suffixes
                {
                    if !spec.content.script_replacement_suffixes.contains(&value)
                    {
                        spec.content.script_replacement_suffixes.push(value);
                    }
                }
                for value in dependency_spec.content.image_replacement_suffixes
                {
                    if !spec.content.image_replacement_suffixes.contains(&value)
                    {
                        spec.content.image_replacement_suffixes.push(value);
                    }
                }
                for value in dependency_spec.content.wholesale_archive_suffixes
                {
                    if !spec.content.wholesale_archive_suffixes.contains(&value)
                    {
                        spec.content.wholesale_archive_suffixes.push(value);
                    }
                }
                if spec.content.image_replacement_folder.is_none()
                {
                    spec.content.image_replacement_folder =
                        dependency_spec.content.image_replacement_folder;
                }
            }
            visiting.remove(&dependency);
        }
        if !declared
            && spec.manual_payloads.is_empty()
            && spec.installer_package_extensions.is_empty()
            && spec.tool_step_extensions.is_empty()
            && spec.content.asset_families.is_empty()
            && spec.content.risk_rules.is_empty()
            && spec.content.plugin_config_names.is_empty()
            && spec.content.script_replacement_suffixes.is_empty()
            && spec.content.image_replacement_suffixes.is_empty()
            && spec.content.wholesale_archive_suffixes.is_empty()
            && spec.content.archive_extensions.is_empty()
            && spec.content.streamed_asset_extensions.is_empty()
            && spec.content.linkable_extensions.is_empty()
            && spec.content.copy_only_extensions.is_empty()
            && spec.content.loader_state_folders.is_empty()
            && spec.content.image_replacement_folder.is_none()
            && spec.compatibility_rules.is_empty()
        {
            return None;
        }
        return Some(spec);
    }

    fn effective_launch(&self, id: &str, visiting: &mut BTreeSet<String>) -> Option<LaunchSpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let mut launch = package.launch.clone().unwrap_or_default();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_launch) = self.effective_launch(&dependency, visiting)
            {
                if launch.strategy.is_none()
                {
                    launch.strategy = dependency_launch.strategy.clone();
                }
                for program in dependency_launch.direct_programs
                {
                    if !launch.direct_programs.contains(&program)
                    {
                        launch.direct_programs.push(program);
                    }
                }
                for game in dependency_launch.platform_launcher_games
                {
                    if !launch.platform_launcher_games.contains(&game)
                    {
                        launch.platform_launcher_games.push(game);
                    }
                }
                for launcher in dependency_launch.platform_launchers
                {
                    let exists = launch.platform_launchers.iter().any(|known| {
                        known.program == launcher.program && known.folder == launcher.folder
                    });
                    if !exists
                    {
                        launch.platform_launchers.push(launcher);
                    }
                }
            }
            visiting.remove(&dependency);
        }
        if package.launch.is_none()
            && launch.direct_programs.is_empty()
            && launch.platform_launcher_games.is_empty()
            && launch.platform_launchers.is_empty()
        {
            return None;
        }
        return Some(launch);
    }

    fn effective_hazards(&self, id: &str, visiting: &mut BTreeSet<String>) -> Option<HazardsSpec>
    {
        let record = self.records.iter().find(|record| record.id == id)?;
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            return None;
        };
        let mut rules: Vec<HazardRuleSpec> = package
            .hazards
            .as_ref()
            .map(|spec| spec.rules.clone())
            .unwrap_or_default();
        let mut seen: BTreeSet<String> = rules.iter().map(|rule| rule.id.clone()).collect();
        for dependency in dependency_ids(&package.depends)
        {
            if !visiting.insert(dependency.clone())
            {
                continue;
            }
            if let Some(dependency_hazards) = self.effective_hazards(&dependency, visiting)
            {
                for rule in dependency_hazards.rules
                {
                    if seen.insert(rule.id.clone())
                    {
                        rules.push(rule);
                    }
                }
            }
            visiting.remove(&dependency);
        }
        if package.hazards.is_none() && rules.is_empty()
        {
            return None;
        }
        return Some(HazardsSpec { rules });
    }

    /// Find a loaded package by its open game id. More than one loaded
    /// package claiming the same game is ambiguous and returns `None`.
    #[cfg_attr(not(test), allow(dead_code))]
    // multi-match-resolution: package lookup by game
    pub(crate) fn find_by_game(&self, game: &GameId) -> Option<&PackageRecord>
    {
        let mut found: Option<&PackageRecord> = None;
        for record in &self.records
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            if &package.game == game
            {
                let ambiguous = found.is_some();
                if ambiguous
                {
                    return None;
                }
                found = Some(record);
            }
        }
        return found;
    }
}

fn merge_metadata_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.metadata.is_some();
    for dependency in dependencies
    {
        let Some(metadata) = &dependency.metadata else
        {
            continue;
        };
        let target = resolved.metadata.get_or_insert_with(GameMetadataSpec::default);
        if target.name.is_none()
        {
            target.name = metadata.name.clone();
        }
        if target.nexus.is_none()
        {
            target.nexus = metadata.nexus.clone();
        }
        if target.vortex.is_none()
        {
            target.vortex = metadata.vortex.clone();
        }
        for alias in &metadata.vortex_aliases
        {
            if !target.vortex_aliases.contains(alias)
            {
                target.vortex_aliases.push(alias.clone());
            }
        }
        if target.online_services.is_none()
        {
            target.online_services = metadata.online_services;
        }
        if target.modloader_runtime.is_none()
        {
            target.modloader_runtime = metadata.modloader_runtime;
        }
        if target.openiv_scaffold.is_none()
        {
            target.openiv_scaffold = metadata.openiv_scaffold;
        }
        if target.openiv_target.is_none()
        {
            target.openiv_target = metadata.openiv_target.clone();
        }
        if target.openiv_game_name.is_none()
        {
            target.openiv_game_name = metadata.openiv_game_name.clone();
        }
        for extension in &metadata.openiv_extensions
        {
            if !target.openiv_extensions.contains(extension)
            {
                target.openiv_extensions.push(extension.clone());
            }
        }
        if target.doctor_profile.is_none()
        {
            target.doctor_profile = metadata.doctor_profile.clone();
        }
        for argument in &metadata.offline_launch_args
        {
            if !target.offline_launch_args.contains(argument)
            {
                target.offline_launch_args.push(argument.clone());
            }
        }
        for rule in &metadata.placement_rules
        {
            if !target.placement_rules.contains(rule)
            {
                target.placement_rules.push(rule.clone());
            }
        }
    }
    if !declared
        && resolved.metadata.as_ref().is_some_and(|metadata| {
            metadata.name.is_none()
                && metadata.nexus.is_none()
                && metadata.vortex.is_none()
                && metadata.vortex_aliases.is_empty()
                && metadata.online_services.is_none()
                && metadata.modloader_runtime.is_none()
                && metadata.offline_launch_args.is_empty()
                && metadata.placement_rules.is_empty()
                && metadata.openiv_scaffold.is_none()
                && metadata.openiv_target.is_none()
                && metadata.openiv_game_name.is_none()
                && metadata.openiv_extensions.is_empty()
                && metadata.doctor_profile.is_none()
        })
    {
        resolved.metadata = None;
    }
}

fn merge_readme_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.readme.is_some();
    let mut spec = resolved.readme.take().unwrap_or_default();
    for dependency in dependencies
    {
        let Some(readme) = &dependency.readme else
        {
            continue;
        };
        for name in &readme.loader_names
        {
            if !spec.loader_names.contains(name)
            {
                spec.loader_names.push(name.clone());
            }
        }
        for phrase in &readme.loader_veto_phrases
        {
            if !spec.loader_veto_phrases.contains(phrase)
            {
                spec.loader_veto_phrases.push(phrase.clone());
            }
        }
        for phrase in &readme.loader_free_phrases
        {
            if !spec.loader_free_phrases.contains(phrase)
            {
                spec.loader_free_phrases.push(phrase.clone());
            }
        }
        for step in &readme.runtime_steps
        {
            if !spec.runtime_steps.contains(step)
            {
                spec.runtime_steps.push(step.clone());
            }
        }
        for layout in &readme.layouts
        {
            if !spec.layouts.contains(layout)
            {
                spec.layouts.push(layout.clone());
            }
        }
        for hint in &readme.source_hints
        {
            if !spec.source_hints.contains(hint)
            {
                spec.source_hints.push(hint.clone());
            }
        }
    }
    resolved.readme = (declared
        || !spec.loader_names.is_empty()
        || !spec.loader_veto_phrases.is_empty()
        || !spec.loader_free_phrases.is_empty()
        || !spec.runtime_steps.is_empty()
        || !spec.layouts.is_empty()
        || !spec.source_hints.is_empty())
    .then_some(spec);
}

fn merge_bootstrap_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.bootstrap.is_some();
    let mut spec = resolved.bootstrap.take().unwrap_or_default();
    let mut executable_ids: BTreeSet<String> =
        spec.executables.iter().map(|item| item.id.clone()).collect();
    let mut check_ids: BTreeSet<String> = spec.checks.iter().map(|item| item.id.clone()).collect();
    let mut laa_ids: BTreeSet<String> = spec
        .large_address_aware
        .iter()
        .map(|item| item.id.clone())
        .collect();
    for dependency in dependencies
    {
        let Some(bootstrap) = &dependency.bootstrap else
        {
            continue;
        };
        if spec.strategy.is_none()
        {
            spec.strategy = bootstrap.strategy.clone();
        }
        for executable in &bootstrap.executables
        {
            if executable_ids.insert(executable.id.clone())
            {
                spec.executables.push(executable.clone());
            }
        }
        for check in &bootstrap.checks
        {
            if check_ids.insert(check.id.clone())
            {
                spec.checks.push(check.clone());
            }
        }
        for laa in &bootstrap.large_address_aware
        {
            if laa_ids.insert(laa.id.clone())
            {
                spec.large_address_aware.push(laa.clone());
            }
        }
    }
    resolved.bootstrap = (declared
        || !spec.executables.is_empty()
        || !spec.checks.is_empty()
        || !spec.large_address_aware.is_empty())
    .then_some(spec);
}

fn merge_diagnostics_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.diagnostics.is_some();
    let mut spec = resolved.diagnostics.take().unwrap_or_default();
    let mut check_ids: BTreeSet<String> = spec.checks.iter().map(|item| item.id.clone()).collect();
    let mut log_ids: BTreeSet<String> = spec.logs.iter().map(|item| item.id.clone()).collect();
    let mut runtime_paths: BTreeSet<String> =
        spec.runtime_logs.iter().map(|item| item.path.clone()).collect();
    for dependency in dependencies
    {
        let Some(diagnostics) = &dependency.diagnostics else
        {
            continue;
        };
        for check in &diagnostics.checks
        {
            if check_ids.insert(check.id.clone())
            {
                spec.checks.push(check.clone());
            }
        }
        for log in &diagnostics.logs
        {
            if log_ids.insert(log.id.clone())
            {
                spec.logs.push(log.clone());
            }
        }
        for runtime_log in &diagnostics.runtime_logs
        {
            if runtime_paths.insert(runtime_log.path.clone())
            {
                spec.runtime_logs.push(runtime_log.clone());
            }
        }
    }
    resolved.diagnostics = (declared
        || !spec.checks.is_empty()
        || !spec.logs.is_empty()
        || !spec.runtime_logs.is_empty())
    .then_some(spec);
}

fn merge_adopt_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.adopt.is_some();
    let mut spec = resolved.adopt.take().unwrap_or_default();
    for dependency in dependencies
    {
        let Some(adopt) = &dependency.adopt else
        {
            continue;
        };
        if spec.style.is_none()
        {
            spec.style = adopt.style;
        }
        if spec.shape.is_none()
        {
            spec.shape = adopt.shape.clone();
        }
        for folder in &adopt.folders
        {
            if !spec.folders.contains(folder)
            {
                spec.folders.push(folder.clone());
            }
        }
        for folder in &adopt.mods_folders
        {
            if !spec.mods_folders.contains(folder)
            {
                spec.mods_folders.push(folder.clone());
            }
        }
        for item in &adopt.bootstrap
        {
            if !spec.bootstrap.iter().any(|known| known.path == item.path)
            {
                spec.bootstrap.push(item.clone());
            }
        }
        for name in &adopt.runtime_patch_names
        {
            if !spec.runtime_patch_names.contains(name)
            {
                spec.runtime_patch_names.push(name.clone());
            }
        }
        for prefix in &adopt.runtime_patch_prefixes
        {
            if !spec.runtime_patch_prefixes.contains(prefix)
            {
                spec.runtime_patch_prefixes.push(prefix.clone());
            }
        }
        for folder in &adopt.ignored_folders
        {
            if !spec.ignored_folders.contains(folder)
            {
                spec.ignored_folders.push(folder.clone());
            }
        }
        for folder in &adopt.bootstrap_folders
        {
            if !spec.bootstrap_folders.contains(folder)
            {
                spec.bootstrap_folders.push(folder.clone());
            }
        }
        for name in &adopt.runtime_files
        {
            if !spec.runtime_files.contains(name)
            {
                spec.runtime_files.push(name.clone());
            }
        }
        for path in &adopt.direct_paths
        {
            if !spec.direct_paths.contains(path)
            {
                spec.direct_paths.push(path.clone());
            }
        }
        if spec.counted_folder.is_none()
        {
            spec.counted_folder = adopt.counted_folder.clone();
        }
        for warning in &adopt.warnings
        {
            if !spec.warnings.contains(warning)
            {
                spec.warnings.push(warning.clone());
            }
        }
    }
    resolved.adopt = (declared
        || spec.style.is_some()
        || !spec.folders.is_empty()
        || !spec.mods_folders.is_empty()
        || !spec.bootstrap.is_empty()
        || !spec.runtime_patch_names.is_empty()
        || !spec.runtime_patch_prefixes.is_empty()
        || !spec.ignored_folders.is_empty()
        || !spec.bootstrap_folders.is_empty()
        || !spec.runtime_files.is_empty()
        || !spec.direct_paths.is_empty()
        || spec.counted_folder.is_some()
        || !spec.warnings.is_empty())
    .then_some(spec);
}

fn merge_components_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.components.is_some();
    let mut spec = resolved.components.take().unwrap_or_default();
    let mut ids: BTreeSet<ComponentId> =
        spec.rules.iter().map(|rule| rule.id.clone()).collect();
    for dependency in dependencies
    {
        let Some(components) = &dependency.components else
        {
            continue;
        };
        for rule in &components.rules
        {
            if ids.insert(rule.id.clone())
            {
                spec.rules.push(rule.clone());
            }
        }
    }
    resolved.components = (declared || !spec.rules.is_empty()).then_some(spec);
}

fn merge_context_rules_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.context_rules.is_some();
    let mut spec = resolved.context_rules.take().unwrap_or_default();
    for dependency in dependencies
    {
        let Some(context_rules) = &dependency.context_rules else
        {
            continue;
        };
        for rule in &context_rules.rules
        {
            if !spec.rules.contains(rule)
            {
                spec.rules.push(rule.clone());
            }
        }
    }
    resolved.context_rules = (declared || !spec.rules.is_empty()).then_some(spec);
}

fn merge_dependencies_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.dependencies.is_some();
    let mut spec = resolved.dependencies.take().unwrap_or_default();
    let mut ids: BTreeSet<String> = spec
        .dependencies
        .iter()
        .map(|dependency| dependency.id.clone())
        .collect();
    for dependency in dependencies
    {
        let Some(dependencies) = &dependency.dependencies else
        {
            continue;
        };
        for entry in &dependencies.dependencies
        {
            if ids.insert(entry.id.clone())
            {
                spec.dependencies.push(entry.clone());
            }
        }
    }
    resolved.dependencies =
        (declared || !spec.dependencies.is_empty()).then_some(spec);
}

fn merge_infrastructure_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.infrastructure.is_some();
    let mut spec = resolved.infrastructure.take().unwrap_or_default();
    for dependency in dependencies
    {
        let Some(infrastructure) = &dependency.infrastructure else
        {
            continue;
        };
        for check in &infrastructure.checks
        {
            if !spec.checks.contains(check)
            {
                spec.checks.push(check.clone());
            }
        }
        if spec.loader.is_none()
        {
            spec.loader = infrastructure.loader.clone();
        }
        for runtime in &infrastructure.runtimes
        {
            if !spec.runtimes.contains(runtime)
            {
                spec.runtimes.push(runtime.clone());
            }
        }
        for hook in &infrastructure.script_hooks
        {
            if !spec.script_hooks.contains(hook)
            {
                spec.script_hooks.push(hook.clone());
            }
        }
    }
    resolved.infrastructure = (declared
        || !spec.checks.is_empty()
        || spec.loader.is_some()
        || !spec.runtimes.is_empty()
        || !spec.script_hooks.is_empty())
    .then_some(spec);
}

fn merge_variants_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.variants.is_some();
    let mut spec = resolved.variants.take().unwrap_or_default();
    let mut ids: BTreeSet<String> = spec.variants.iter().map(|item| item.id.clone()).collect();
    for dependency in dependencies
    {
        let Some(variants) = &dependency.variants else
        {
            continue;
        };
        for variant in &variants.variants
        {
            if ids.insert(variant.id.clone())
            {
                spec.variants.push(variant.clone());
            }
        }
    }
    resolved.variants = (declared || !spec.variants.is_empty()).then_some(spec);
}

fn merge_codecs_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.codecs.is_some();
    let mut spec = resolved.codecs.take().unwrap_or_default();
    let mut ids: BTreeSet<CodecId> = spec.codecs.iter().map(|item| item.id.clone()).collect();
    for dependency in dependencies
    {
        let Some(codecs) = &dependency.codecs else
        {
            continue;
        };
        for codec in &codecs.codecs
        {
            if ids.insert(codec.id.clone())
            {
                spec.codecs.push(codec.clone());
            }
        }
        for builtin in &codecs.builtins
        {
            if !spec.builtins.contains(builtin)
            {
                spec.builtins.push(builtin.clone());
            }
        }
    }
    resolved.codecs =
        (declared || !spec.codecs.is_empty() || !spec.builtins.is_empty()).then_some(spec);
}

fn merge_plugins_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.plugins.is_some();
    let mut spec = resolved.plugins.take().unwrap_or_default();
    let mut ids: BTreeSet<CodecId> = spec.plugins.iter().map(|item| item.id.clone()).collect();
    for dependency in dependencies
    {
        let Some(plugins) = &dependency.plugins else
        {
            continue;
        };
        for plugin in &plugins.plugins
        {
            if ids.insert(plugin.id.clone())
            {
                spec.plugins.push(plugin.clone());
            }
        }
    }
    resolved.plugins = (declared || !spec.plugins.is_empty()).then_some(spec);
}

fn merge_strategies_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.strategies.is_some();
    let mut spec = resolved.strategies.take().unwrap_or_default();
    let mut keys: BTreeSet<(StrategyConcern, StrategyId)> = spec
        .strategies
        .iter()
        .map(|item| (item.concern, item.id.clone()))
        .collect();
    for dependency in dependencies
    {
        let Some(strategies) = &dependency.strategies else
        {
            continue;
        };
        for strategy in &strategies.strategies
        {
            if keys.insert((strategy.concern, strategy.id.clone()))
            {
                spec.strategies.push(strategy.clone());
            }
        }
    }
    resolved.strategies = (declared || !spec.strategies.is_empty()).then_some(spec);
}

fn merge_discovery_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.discovery.is_some();
    for dependency in dependencies
    {
        let Some(discovery) = &dependency.discovery else
        {
            continue;
        };
        let target = resolved.discovery.get_or_insert_with(|| DiscoverySpec {
            executables: Vec::new(),
            nested_roots: Vec::new(),
            loaders: Vec::new(),
            directories: Vec::new(),
        });
        for executable in &discovery.executables
        {
            if !target.executables.contains(executable)
            {
                target.executables.push(executable.clone());
            }
        }
        for nested in &discovery.nested_roots
        {
            if !target.nested_roots.contains(nested)
            {
                target.nested_roots.push(nested.clone());
            }
        }
        for loader in &discovery.loaders
        {
            if !target.loaders.contains(loader)
            {
                target.loaders.push(loader.clone());
            }
        }
        for directory in &discovery.directories
        {
            if !target.directories.contains(directory)
            {
                target.directories.push(directory.clone());
            }
        }
    }
    if !declared
        && resolved.discovery.as_ref().is_some_and(|discovery| {
            discovery.executables.is_empty()
                && discovery.nested_roots.is_empty()
                && discovery.loaders.is_empty()
                && discovery.directories.is_empty()
        })
    {
        resolved.discovery = None;
    }
}

fn merge_scalar_policy_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    if resolved.deployment.is_none()
    {
        resolved.deployment = dependencies
            .iter()
            .find_map(|dependency| dependency.deployment.clone());
    }
    if resolved.conflicts.is_none()
    {
        resolved.conflicts = dependencies
            .iter()
            .find_map(|dependency| dependency.conflicts.clone());
    }
    if resolved.load_order.is_none()
    {
        resolved.load_order = dependencies
            .iter()
            .find_map(|dependency| dependency.load_order.clone());
    }
}

enum ContractCheckFailure
{
    Rejected { reason: String },
    Skew { package_contract: String, host_contract: String },
}

#[derive(Clone, Debug)]
struct PackageLocation
{
    id: String,
    source: PackageSourceKind,
    source_root: PathBuf,
    directory: PathBuf,
}

impl PackageLocation
{
    fn record(self, outcome: PackageOutcome) -> PackageRecord
    {
        return PackageRecord {
            id: self.id,
            source: self.source,
            source_root: self.source_root,
            directory: self.directory,
            outcome,
            shadows: Vec::new(),
        };
    }

    fn rejected(self, reason: String) -> PackageRecord
    {
        return self.record(PackageOutcome::Rejected { reason });
    }
}

/// Load every package under configured, installed and bundled roots in
/// precedence order; a higher-precedence package shadows lower ones with the
/// same directory id.
pub(crate) fn load_packages(roots: &PackageRoots) -> Result<PackageSet, AppError>
{
    let host_version = ContractVersion::parse(HOST_CONTRACT)
        .map_err(|reason| AppError::Tool(format!("host contract `{HOST_CONTRACT}`: {reason}")))?;
    let mut records = BTreeMap::new();
    for root in &roots.configured
    {
        load_root(PackageSourceKind::Configured, root, host_version, &mut records)?;
    }
    load_root(PackageSourceKind::Installed, &roots.installed, host_version, &mut records)?;
    load_root(PackageSourceKind::Bundled, &roots.bundled, host_version, &mut records)?;
    resolve_dependencies(&mut records);
    resolve_strategy_declarations(&mut records);
    return Ok(PackageSet {
        records: records.into_values().collect(),
        plugin_operations: std::sync::Arc::new(std::sync::OnceLock::new()),
    });
}

/// One plugin claimed for a global operation or strategy, with the packages
/// that claim it. More than one distinct package is an ambiguity, never a
/// first-package win.
#[derive(Clone, Debug)]
struct Global_Plugin_Claim
{
    plugin: ExternalPluginSpec,
    owners: Vec<String>,
}

type Global_Plugin_Choice = Result<Global_Plugin_Claim, Vec<String>>;

/// Values the host builds from the loaded packages and passes to the
/// capabilities that need them, instead of process-wide static caches.
#[derive(Clone, Default)]
pub(crate) struct PackageCatalogs
{
    builtin_codecs: Vec<BuiltinCodecSpec>,
    strategy_plugins: BTreeMap<(StrategyConcern, StrategyId), Global_Plugin_Choice>,
}

impl PackageCatalogs
{
    /// Build the catalogues from a loaded package set.
    pub(crate) fn from_packages(packages: &PackageSet) -> Self
    {
        let mut builtin_codecs = Vec::new();
        for record in packages.records()
        {
            let Some(resolved) = packages.resolved(&record.id) else
            {
                continue;
            };
            let Some(spec) = resolved.codecs.as_ref() else
            {
                continue;
            };
            for builtin in &spec.builtins
            {
                if !builtin_codecs.contains(builtin)
                {
                    builtin_codecs.push(builtin.clone());
                }
            }
        }
        return Self {
            builtin_codecs,
            strategy_plugins: global_strategy_plugin_catalog(packages),
        };
    }

    /// Build the catalogues from the platform package roots; an unavailable
    /// root or load failure leaves them empty.
    pub(crate) fn from_platform() -> Self
    {
        let Ok(roots) = platform_package_roots() else
        {
            return Self::default();
        };
        let Ok(packages) = load_packages(&roots) else
        {
            return Self::default();
        };
        return Self::from_packages(&packages);
    }

    pub(crate) fn builtin_codecs(&self) -> &[BuiltinCodecSpec]
    {
        return &self.builtin_codecs;
    }
}

/// The package-declared plugin implementing `operation` in the loaded package
/// roots, independent of a game context. More than one loaded package
/// declaring the operation is an ambiguous resolution error.
// multi-match-resolution: global plugin operation resolution
pub(crate) fn global_plugin_for_operation(
    operation: &str,
) -> Result<Option<ExternalPluginSpec>, AppError>
{
    let Some(packages) = crate::game::platform_packages() else
    {
        return Ok(None);
    };
    return match packages.plugin_operation_catalog().get(operation)
    {
        None => Ok(None),
        Some(Ok(claim)) => Ok(Some(claim.plugin.clone())),
        Some(Err(owners)) => Err(ambiguous_plugin_error("plugin operation", operation, owners)),
    };
}

fn global_plugin_operation_catalog(packages: &PackageSet) -> BTreeMap<String, Global_Plugin_Choice>
{
    let mut catalog: BTreeMap<String, Global_Plugin_Choice> = BTreeMap::new();
    for record in packages.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        let Some(plugins) = &package.plugins else
        {
            continue;
        };
        for plugin in &plugins.plugins
        {
            for operation in &plugin.operations
            {
                let choice = catalog.entry(operation.clone()).or_insert_with(|| {
                    return Ok(Global_Plugin_Claim {
                        plugin: plugin.clone(),
                        owners: vec![record.id.clone()],
                    });
                });
                record_plugin_claim(choice, plugin, &record.id);
            }
        }
    }
    return catalog;
}

/// The package-contributed strategy plugin for `concern` and `strategy_id` in
/// the loaded package catalogues, independent of a game context. Used by
/// operations whose input (for example a save folder) is not a game root.
/// More than one loaded package declaring the strategy is an ambiguous
/// resolution error.
// multi-match-resolution: global strategy plugin resolution
pub(crate) fn global_strategy_plugin(
    concern: StrategyConcern,
    strategy_id: &StrategyId,
    catalogs: &PackageCatalogs,
) -> Result<Option<ExternalPluginSpec>, AppError>
{
    let key = (concern, strategy_id.clone());
    return match catalogs.strategy_plugins.get(&key)
    {
        None => Ok(None),
        Some(Ok(claim)) => Ok(Some(claim.plugin.clone())),
        Some(Err(owners)) => Err(ambiguous_plugin_error(
            &format!("{concern} strategy"),
            strategy_id.as_str(),
            owners,
        )),
    };
}

fn global_strategy_plugin_catalog(
    packages: &PackageSet,
) -> BTreeMap<(StrategyConcern, StrategyId), Global_Plugin_Choice>
{
    let mut catalog: BTreeMap<(StrategyConcern, StrategyId), Global_Plugin_Choice> =
        BTreeMap::new();
    for record in packages.records()
    {
        let PackageOutcome::Loaded(_) = &record.outcome else
        {
            continue;
        };
        let Some(resolved) = packages.resolved(&record.id) else
        {
            continue;
        };
        let Some(strategies) = &resolved.strategies else
        {
            continue;
        };
        let Some(plugins) = &resolved.plugins else
        {
            continue;
        };
        for strategy in &strategies.strategies
        {
            let Some(plugin) = plugins
                .plugins
                .iter()
                .find(|plugin| plugin.id == strategy.plugin)
            else
            {
                continue;
            };
            let key = (strategy.concern, strategy.id.clone());
            let choice = catalog.entry(key).or_insert_with(|| {
                return Ok(Global_Plugin_Claim {
                    plugin: plugin.clone(),
                    owners: vec![record.id.clone()],
                });
            });
            record_plugin_claim(choice, plugin, &record.id);
        }
    }
    return catalog;
}

fn record_plugin_claim(
    choice: &mut Global_Plugin_Choice,
    plugin: &ExternalPluginSpec,
    package_id: &str,
)
{
    match choice
    {
        Ok(claim) =>
        {
            if same_plugin(&claim.plugin, plugin)
            {
                if !claim.owners.iter().any(|owner| return owner == package_id)
                {
                    claim.owners.push(package_id.to_string());
                }
                return;
            }
            let mut owners = claim.owners.clone();
            if !owners.iter().any(|owner| return owner == package_id)
            {
                owners.push(package_id.to_string());
            }
            *choice = Err(owners);
        }
        Err(owners) =>
        {
            if !owners.iter().any(|owner| return owner == package_id)
            {
                owners.push(package_id.to_string());
            }
        }
    }
}

fn same_plugin(left: &ExternalPluginSpec, right: &ExternalPluginSpec) -> bool
{
    return left.id == right.id
        && left.module == right.module
        && left.contract == right.contract
        && left.module_path == right.module_path;
}

fn ambiguous_plugin_error(kind: &str, name: &str, owners: &[String]) -> AppError
{
    return AppError::Usage(format!(
        "{kind} `{name}` is ambiguous: more than one loaded package claims it ({})",
        owners.join(", ")
    ));
}

/// A loaded package version: numeric `MAJOR.MINOR` or `MAJOR.MINOR.PATCH`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PackageVersion
{
    major: u64,
    minor: u64,
    patch: u64,
}

impl PackageVersion
{
    fn parse(text: &str) -> Result<Self, String>
    {
        let parts: Vec<&str> = text.split('.').collect();
        if parts.len() < 2 || parts.len() > 3
        {
            return Err(format!("version `{text}` is not MAJOR.MINOR[.PATCH]"));
        }
        let mut numbers = [0u64; 3];
        for (index, part) in parts.iter().enumerate()
        {
            if part.is_empty() || !part.chars().all(|character| character.is_ascii_digit())
            {
                return Err(format!("version `{text}` has a non-numeric part `{part}`"));
            }
            let Ok(number) = part.parse::<u64>() else
            {
                return Err(format!("version `{text}` has an out-of-range part `{part}`"));
            };
            if index == 0
            {
                numbers[0] = number;
            }
            else if index == 1
            {
                numbers[1] = number;
            }
            else
            {
                numbers[2] = number;
            }
        }
        return Ok(Self {
            major: numbers[0],
            minor: numbers[1],
            patch: numbers[2],
        });
    }
}

#[derive(Clone, Copy)]
enum VersionOp
{
    GreaterOrEqual,
    Greater,
    LessOrEqual,
    Less,
    Equal,
}

impl VersionOp
{
    fn parse(text: &str) -> Option<Self>
    {
        // dispatch-table: allow: version requirement operator grammar
        return match text
        {
            ">=" => Some(VersionOp::GreaterOrEqual),
            ">" => Some(VersionOp::Greater),
            "<=" => Some(VersionOp::LessOrEqual),
            "<" => Some(VersionOp::Less),
            "=" => Some(VersionOp::Equal),
            _ => None,
        };
    }

    fn label(self) -> &'static str
    {
        return match self
        {
            VersionOp::GreaterOrEqual => ">=",
            VersionOp::Greater => ">",
            VersionOp::LessOrEqual => "<=",
            VersionOp::Less => "<",
            VersionOp::Equal => "=",
        };
    }

    fn accepts(self, actual: PackageVersion, required: PackageVersion) -> bool
    {
        return match self
        {
            VersionOp::GreaterOrEqual => actual >= required,
            VersionOp::Greater => actual > required,
            VersionOp::LessOrEqual => actual <= required,
            VersionOp::Less => actual < required,
            VersionOp::Equal => actual == required,
        };
    }
}

/// One `depends` entry: a package id, optionally followed by a version
/// requirement such as `renderware >= 1.2.0`.
struct PackageDependency
{
    id: String,
    requirement: Option<(VersionOp, PackageVersion, String)>,
}

fn parse_dependency(text: &str) -> Result<PackageDependency, String>
{
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let (id_text, requirement) = match tokens.as_slice()
    {
        [id] => (*id, None),
        [id, op, version] =>
        {
            let Some(op) = VersionOp::parse(*op) else
            {
                return Err(format!(
                    "dependency `{text}` has unknown version operator `{op}`"
                ));
            };
            let parsed_version = PackageVersion::parse(version)
                .map_err(|reason| format!("dependency `{text}`: {reason}"))?;
            (*id, Some((op, parsed_version, (*version).to_string())))
        }
        _ => return Err(format!("dependency `{text}` must be `id` or `id <op> <version>`")),
    };
    PackageId::parse(id_text)?;
    return Ok(PackageDependency {
        id: id_text.to_string(),
        requirement,
    });
}

fn dependency_ids(depends: &[String]) -> Vec<String>
{
    let mut ids = Vec::new();
    for text in depends
    {
        if let Ok(dependency) = parse_dependency(text)
        {
            ids.push(dependency.id);
        }
    }
    return ids;
}

/// Validate every loaded package's `depends`: the dependency must be loaded and
/// its version must satisfy each requirement. Packages left in a cycle (or
/// depending on one) are rejected rather than loaded half-resolved.
fn resolve_dependencies(records: &mut BTreeMap<String, PackageRecord>)
{
    let mut rejections: Vec<(String, String)> = Vec::new();
    for (id, record) in records.iter()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        for text in &package.depends
        {
            let dependency = match parse_dependency(text)
            {
                Ok(dependency) => dependency,
                Err(reason) =>
                {
                    rejections.push((id.clone(), reason));
                    continue;
                }
            };
            let Some(target) = records.get(&dependency.id) else
            {
                rejections.push((
                    id.clone(),
                    format!("depends on `{}`, which is not present", dependency.id),
                ));
                continue;
            };
            let PackageOutcome::Loaded(target_package) = &target.outcome else
            {
                rejections.push((
                    id.clone(),
                    format!("depends on `{}`, which did not load", dependency.id),
                ));
                continue;
            };
            if let Some((op, required, version_text)) = dependency.requirement
            {
                let actual = match PackageVersion::parse(&target_package.version)
                {
                    Ok(actual) => actual,
                    Err(reason) =>
                    {
                        rejections.push((
                            id.clone(),
                            format!("dependency `{}` has an invalid version: {reason}", dependency.id),
                        ));
                        continue;
                    }
                };
                if !op.accepts(actual, required)
                {
                    rejections.push((
                        id.clone(),
                        format!(
                            "depends on `{}` {} {}, but loaded version is `{}`",
                            dependency.id,
                            op.label(),
                            version_text,
                            target_package.version
                        ),
                    ));
                }
            }
        }
    }
    for (id, reason) in rejections
    {
        if let Some(record) = records.get_mut(&id)
        {
            record.outcome = PackageOutcome::Rejected { reason };
        }
    }
    // Anything still loaded whose dependencies cannot all be emitted is in a
    // dependency cycle; reject those packages too.
    loop
    {
        let mut remaining: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, record) in records.iter()
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            remaining.insert(id.clone(), dependency_ids(&package.depends));
        }
        let ordered = topological_ids(&remaining);
        if ordered.len() == remaining.len()
        {
            return;
        }
        let cycle_ids: Vec<String> = remaining
            .keys()
            .filter(|id| !ordered.contains(id))
            .cloned()
            .collect();
        for id in &cycle_ids
        {
            if let Some(record) = records.get_mut(id)
            {
                record.outcome = PackageOutcome::Rejected {
                    reason: format!(
                        "package dependency cycle among: {}",
                        cycle_ids.join(", ")
                    ),
                };
            }
        }
    }
}

/// Validate package-contributed strategies after dependencies resolve: every
/// declared strategy names a resolved plugin that declares the concern's
/// operation, and every custom strategy id a policy selects is declared for
/// that concern by the package or one of its dependencies. Unknown custom ids
/// are rejected here rather than reported without effect.
fn resolve_strategy_declarations(records: &mut BTreeMap<String, PackageRecord>)
{
    let resolved_set = PackageSet {
        records: records.values().cloned().collect(),
        plugin_operations: std::sync::Arc::new(std::sync::OnceLock::new()),
    };
    let mut game_owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (id, record) in records.iter()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        game_owners
            .entry(package.game.as_str().to_string())
            .or_default()
            .push(id.clone());
    }
    let mut builtin_claims: Vec<(String, BuiltinCodecSpec)> = Vec::new();
    let mut compatibility_rule_claims: Vec<(String, CompatRuleSpec)> = Vec::new();
    let mut component_claims: Vec<(String, PackageComponentRule)> = Vec::new();
    let mut dependency_claims: Vec<(String, DependencySpec)> = Vec::new();
    let mut plugin_claims: Vec<(String, ExternalPluginSpec)> = Vec::new();
    let mut strategy_claims: Vec<(String, StrategyConcern, StrategyId, CodecId)> = Vec::new();
    let mut shape_owners: BTreeMap<PackageShape, Vec<String>> = BTreeMap::new();
    let mut shape_pattern_claims: Vec<(String, PackageShape, &'static str, String)> = Vec::new();
    let mut category_owners: BTreeMap<ContentCategory, Vec<String>> = BTreeMap::new();
    let mut category_claims: Vec<(String, ContentCategory, &'static str, String)> = Vec::new();
    let mut fallback_shape_owners: Vec<String> = Vec::new();
    let mut fallback_category_owners: Vec<String> = Vec::new();
    for (id, record) in records.iter()
    {
        if !matches!(&record.outcome, PackageOutcome::Loaded(_))
        {
            continue;
        }
        let Some(resolved) = resolved_set.resolved(id) else
        {
            continue;
        };
        if let Some(dependencies) = &resolved.dependencies
        {
            for dependency in &dependencies.dependencies
            {
                dependency_claims.push((id.clone(), dependency.clone()));
            }
        }
        if let Some(plugins) = &resolved.plugins
        {
            for plugin in &plugins.plugins
            {
                plugin_claims.push((id.clone(), plugin.clone()));
            }
        }
        if let Some(strategies) = &resolved.strategies
        {
            for strategy in &strategies.strategies
            {
                strategy_claims.push((
                    id.clone(),
                    strategy.concern,
                    strategy.id.clone(),
                    strategy.plugin.clone(),
                ));
            }
        }
        if let Some(codecs) = &resolved.codecs
        {
            for builtin in &codecs.builtins
            {
                builtin_claims.push((id.clone(), builtin.clone()));
            }
        }
        if let Some(compatibility) = &resolved.compatibility
        {
            for rule in &compatibility.compatibility_rules
            {
                compatibility_rule_claims.push((id.clone(), rule.clone()));
            }
        }
        if resolved.discovery.is_none()
            && let Some(components) = &resolved.components
        {
            for rule in &components.rules
            {
                component_claims.push((id.clone(), rule.clone()));
            }
        }
        if let Some(shapes) = &resolved.shapes
        {
            for rule in &shapes.rules
            {
                shape_owners
                    .entry(rule.id.clone())
                    .or_default()
                    .push(id.clone());
                for (descriptor, value) in shape_rule_patterns(rule)
                {
                    shape_pattern_claims.push((
                        id.clone(),
                        rule.id.clone(),
                        descriptor,
                        value,
                    ));
                }
                if rule.kind == PackageShapeRuleKind::Fallback && !fallback_shape_owners.contains(id)
                {
                    fallback_shape_owners.push(id.clone());
                }
            }
        }
        if let Some(categories) = &resolved.content_categories
        {
            for rule in &categories.rules
            {
                category_owners
                    .entry(rule.id.clone())
                    .or_default()
                    .push(id.clone());
                for kind in &rule.match_kinds
                {
                    category_claims.push((
                        id.clone(),
                        rule.id.clone(),
                        "match kind",
                        kind.clone(),
                    ));
                }
                for role in &rule.match_roles
                {
                    category_claims.push((
                        id.clone(),
                        rule.id.clone(),
                        "match role",
                        role.clone(),
                    ));
                }
                for role in &rule.match_any_segment_roles
                {
                    category_claims.push((
                        id.clone(),
                        rule.id.clone(),
                        "match any segment role",
                        role.clone(),
                    ));
                }
                for extension in &rule.match_extensions
                {
                    category_claims.push((
                        id.clone(),
                        rule.id.clone(),
                        "match extension",
                        extension.clone(),
                    ));
                }
                for folder in &rule.match_folders
                {
                    category_claims.push((
                        id.clone(),
                        rule.id.clone(),
                        "match folder",
                        folder.clone(),
                    ));
                }
                if rule.viewer != ContentViewerKind::Grouped
                {
                    category_claims.push((
                        id.clone(),
                        rule.id.clone(),
                        "viewer",
                        rule.viewer.id().to_string(),
                    ));
                }
                if rule.fallback && !fallback_category_owners.contains(id)
                {
                    fallback_category_owners.push(id.clone());
                }
            }
        }
    }
    let mut builtin_reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for left_index in 0..builtin_claims.len()
    {
        for right_index in left_index.saturating_add(1)..builtin_claims.len()
        {
            let Some((left_owner, left_spec)) = builtin_claims.get(left_index) else
            {
                continue;
            };
            let Some((right_owner, right_spec)) = builtin_claims.get(right_index) else
            {
                continue;
            };
            if left_owner == right_owner || left_spec == right_spec
            {
                continue;
            }
            let Some(conflict) = builtin_codec_conflict(left_spec, right_spec) else
            {
                continue;
            };
            let reason = format!(
                "{conflict} (loaded packages `{left_owner}` and `{right_owner}`)"
            );
            for owner in [left_owner, right_owner]
            {
                let entry = builtin_reasons.entry(owner.clone()).or_default();
                if !entry.contains(&reason)
                {
                    entry.push(reason.clone());
                }
            }
        }
    }
    let mut compatibility_rule_reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for left_index in 0..compatibility_rule_claims.len()
    {
        for right_index in left_index.saturating_add(1)..compatibility_rule_claims.len()
        {
            let Some((left_owner, left_rule)) = compatibility_rule_claims.get(left_index) else
            {
                continue;
            };
            let Some((right_owner, right_rule)) = compatibility_rule_claims.get(right_index) else
            {
                continue;
            };
            if left_owner == right_owner
                || left_rule.id != right_rule.id
                || left_rule == right_rule
            {
                continue;
            }
            let reason = format!(
                "compatibility rule `{}` is claimed by more than one loaded package (`{left_owner}` and `{right_owner}`) with different definitions",
                left_rule.id
            );
            for owner in [left_owner, right_owner]
            {
                let entry = compatibility_rule_reasons.entry(owner.clone()).or_default();
                if !entry.contains(&reason)
                {
                    entry.push(reason.clone());
                }
            }
        }
    }
    let mut component_reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for left_index in 0..component_claims.len()
    {
        for right_index in left_index.saturating_add(1)..component_claims.len()
        {
            let Some((left_owner, left_rule)) = component_claims.get(left_index) else
            {
                continue;
            };
            let Some((right_owner, right_rule)) = component_claims.get(right_index) else
            {
                continue;
            };
            if left_owner == right_owner || left_rule == right_rule
            {
                continue;
            }
            let reason = if left_rule.id == right_rule.id
            {
                format!(
                    "component `{}` is claimed by more than one loaded package (`{left_owner}` and `{right_owner}`) with different definitions",
                    left_rule.id
                )
            }
            else if left_rule.role.is_some() && left_rule.role == right_rule.role
            {
                format!(
                    "component role `{}` is claimed by more than one loaded package (`{left_owner}` and `{right_owner}`)",
                    left_rule.role.as_deref().unwrap_or("")
                )
            }
            else
            {
                let mut conflict = None;
                for (left_descriptor, left_value) in component_rule_patterns(left_rule)
                {
                    for (right_descriptor, right_value) in component_rule_patterns(right_rule)
                    {
                        if left_descriptor == right_descriptor && left_value == right_value
                        {
                            conflict = Some(format!(
                                "component {left_descriptor} `{left_value}` is claimed by both `{}` and `{}` (loaded packages `{left_owner}` and `{right_owner}`)",
                                left_rule.id, right_rule.id
                            ));
                            break;
                        }
                    }
                    if conflict.is_some()
                    {
                        break;
                    }
                }
                let Some(reason) = conflict else
                {
                    continue;
                };
                reason
            };
            for owner in [left_owner, right_owner]
            {
                let entry = component_reasons.entry(owner.clone()).or_default();
                if !entry.contains(&reason)
                {
                    entry.push(reason.clone());
                }
            }
        }
    }
    let mut dependency_reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for left_index in 0..dependency_claims.len()
    {
        for right_index in left_index.saturating_add(1)..dependency_claims.len()
        {
            let Some((left_owner, left_dependency)) = dependency_claims.get(left_index) else
            {
                continue;
            };
            let Some((right_owner, right_dependency)) = dependency_claims.get(right_index) else
            {
                continue;
            };
            if left_owner == right_owner
                || left_dependency.id != right_dependency.id
                || left_dependency == right_dependency
            {
                continue;
            }
            let reason = format!(
                "dependency `{}` is claimed by more than one loaded package (`{left_owner}` and `{right_owner}`) with different definitions",
                left_dependency.id
            );
            for owner in [left_owner, right_owner]
            {
                let entry = dependency_reasons.entry(owner.clone()).or_default();
                if !entry.contains(&reason)
                {
                    entry.push(reason.clone());
                }
            }
        }
    }
    let mut category_claim_reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for left_index in 0..category_claims.len()
    {
        for right_index in left_index.saturating_add(1)..category_claims.len()
        {
            let Some((left_owner, left_category, left_descriptor, left_value)) =
                category_claims.get(left_index)
            else
            {
                continue;
            };
            let Some((right_owner, right_category, right_descriptor, right_value)) =
                category_claims.get(right_index)
            else
            {
                continue;
            };
            if left_owner == right_owner
                || left_descriptor != right_descriptor
                || left_value != right_value
            {
                continue;
            }
            let reason = format!(
                "content category {left_descriptor} `{left_value}` is claimed by both `{left_category}` and `{right_category}` (loaded packages `{left_owner}` and `{right_owner}`)"
            );
            for owner in [left_owner, right_owner]
            {
                let entry = category_claim_reasons.entry(owner.clone()).or_default();
                if !entry.contains(&reason)
                {
                    entry.push(reason.clone());
                }
            }
        }
    }
    let mut shape_pattern_reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for left_index in 0..shape_pattern_claims.len()
    {
        for right_index in left_index.saturating_add(1)..shape_pattern_claims.len()
        {
            let Some((left_owner, left_shape, left_descriptor, left_value)) =
                shape_pattern_claims.get(left_index)
            else
            {
                continue;
            };
            let Some((right_owner, right_shape, right_descriptor, right_value)) =
                shape_pattern_claims.get(right_index)
            else
            {
                continue;
            };
            if left_owner == right_owner
                || left_descriptor != right_descriptor
                || left_value != right_value
            {
                continue;
            }
            let reason = format!(
                "shape {left_descriptor} `{left_value}` is claimed by both `{left_shape}` and `{right_shape}` (loaded packages `{left_owner}` and `{right_owner}`)"
            );
            for owner in [left_owner, right_owner]
            {
                let entry = shape_pattern_reasons.entry(owner.clone()).or_default();
                if !entry.contains(&reason)
                {
                    entry.push(reason.clone());
                }
            }
        }
    }
    let mut plugin_reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for left_index in 0..plugin_claims.len()
    {
        for right_index in left_index.saturating_add(1)..plugin_claims.len()
        {
            let Some((left_owner, left_plugin)) = plugin_claims.get(left_index) else
            {
                continue;
            };
            let Some((right_owner, right_plugin)) = plugin_claims.get(right_index) else
            {
                continue;
            };
            if left_owner == right_owner
                || left_plugin.id != right_plugin.id
                || same_plugin(left_plugin, right_plugin)
            {
                continue;
            }
            let reason = format!(
                "plugin `{}` is claimed by more than one loaded package (`{left_owner}` and `{right_owner}`) with different implementations",
                left_plugin.id
            );
            for owner in [left_owner, right_owner]
            {
                let entry = plugin_reasons.entry(owner.clone()).or_default();
                if !entry.contains(&reason)
                {
                    entry.push(reason.clone());
                }
            }
        }
    }
    let mut strategy_reasons: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for left_index in 0..strategy_claims.len()
    {
        for right_index in left_index.saturating_add(1)..strategy_claims.len()
        {
            let Some((left_owner, left_concern, left_id, left_plugin)) =
                strategy_claims.get(left_index)
            else
            {
                continue;
            };
            let Some((right_owner, right_concern, right_id, right_plugin)) =
                strategy_claims.get(right_index)
            else
            {
                continue;
            };
            if left_owner == right_owner
                || left_concern != right_concern
                || left_id != right_id
                || left_plugin == right_plugin
            {
                continue;
            }
            let reason = format!(
                "strategy `{left_id}` for concern `{left_concern}` is claimed by more than one loaded package (`{left_owner}` and `{right_owner}`) with different plugins",
            );
            for owner in [left_owner, right_owner]
            {
                let entry = strategy_reasons.entry(owner.clone()).or_default();
                if !entry.contains(&reason)
                {
                    entry.push(reason.clone());
                }
            }
        }
    }
    let mut rejections: Vec<(String, String)> = Vec::new();
    for (id, record) in records.iter()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if let Some(owners) = game_owners.get(package.game.as_str())
            && owners.len() > 1
        {
            let others: Vec<&str> = owners
                .iter()
                .filter(|owner| return owner.as_str() != id.as_str())
                .map(String::as_str)
                .collect();
            let reason = format!(
                "game `{}` is claimed by more than one loaded package (also {})",
                package.game,
                others.join(", ")
            );
            rejections.push((id.clone(), reason));
            continue;
        }
        let Some(resolved) = resolved_set.resolved(id) else
        {
            continue;
        };
        let mut reasons: Vec<String> = builtin_reasons.remove(id).unwrap_or_default();
        if let Some(extra) = compatibility_rule_reasons.remove(id)
        {
            for reason in extra
            {
                if !reasons.contains(&reason)
                {
                    reasons.push(reason);
                }
            }
        }
        if let Some(extra) = component_reasons.remove(id)
        {
            for reason in extra
            {
                if !reasons.contains(&reason)
                {
                    reasons.push(reason);
                }
            }
        }
        if let Some(extra) = dependency_reasons.remove(id)
        {
            for reason in extra
            {
                if !reasons.contains(&reason)
                {
                    reasons.push(reason);
                }
            }
        }
        if let Some(extra) = category_claim_reasons.remove(id)
        {
            for reason in extra
            {
                if !reasons.contains(&reason)
                {
                    reasons.push(reason);
                }
            }
        }
        if let Some(extra) = shape_pattern_reasons.remove(id)
        {
            for reason in extra
            {
                if !reasons.contains(&reason)
                {
                    reasons.push(reason);
                }
            }
        }
        if let Some(extra) = plugin_reasons.remove(id)
        {
            for reason in extra
            {
                if !reasons.contains(&reason)
                {
                    reasons.push(reason);
                }
            }
        }
        if let Some(extra) = strategy_reasons.remove(id)
        {
            for reason in extra
            {
                if !reasons.contains(&reason)
                {
                    reasons.push(reason);
                }
            }
        }
        if let Some(saves) = &resolved.saves
        {
            let mut variant_owners: BTreeSet<String> = BTreeSet::new();
            for (variant, _) in &saves.variant_documents_folders
            {
                if !variant_owners.insert(variant.to_ascii_lowercase())
                {
                    reasons.push(format!(
                        "saves variant `{variant}` is declared more than once"
                    ));
                }
            }
        }
        if let Some(readme) = &resolved.readme
        {
            let mut name_owners: BTreeMap<&str, &str> = BTreeMap::new();
            for step in &readme.runtime_steps
            {
                for name in &step.names
                {
                    if let Some(other) = name_owners.insert(name.as_str(), step.label.as_str())
                    {
                        reasons.push(format!(
                            "readme runtime step name `{name}` is declared by both `{other}` and `{}`",
                            step.label
                        ));
                    }
                }
            }
            let mut hint_targets: BTreeSet<&str> = BTreeSet::new();
            for hint in &readme.source_hints
            {
                if !hint_targets.insert(hint.target.as_str())
                {
                    reasons.push(format!(
                        "readme source_hint target `{}` is declared more than once",
                        hint.target
                    ));
                }
            }
            let mut layout_ids: BTreeSet<&str> = BTreeSet::new();
            for layout in &readme.layouts
            {
                if !layout_ids.insert(layout.id.as_str())
                {
                    reasons.push(format!(
                        "readme layout id `{}` is declared more than once",
                        layout.id
                    ));
                }
            }
        }
        if let Some(shapes) = &resolved.shapes
        {
            for rule in &shapes.rules
            {
                if let Some(owners) = shape_owners.get(&rule.id)
                    && owners.len() > 1
                {
                    reasons.push(format!(
                        "shape `{}` is claimed by more than one loaded package ({})",
                        rule.id,
                        owners.join(", ")
                    ));
                }
            }
            if shapes
                .rules
                .iter()
                .any(|rule| return rule.kind == PackageShapeRuleKind::Fallback)
                && fallback_shape_owners.len() > 1
            {
                reasons.push(format!(
                    "fallback shape is declared by more than one loaded package ({})",
                    fallback_shape_owners.join(", ")
                ));
            }
        }
        if let Some(categories) = &resolved.content_categories
        {
            for rule in &categories.rules
            {
                if let Some(owners) = category_owners.get(&rule.id)
                    && owners.len() > 1
                {
                    reasons.push(format!(
                        "content category `{}` is claimed by more than one loaded package ({})",
                        rule.id,
                        owners.join(", ")
                    ));
                }
            }
            if categories.rules.iter().any(|rule| return rule.fallback)
                && fallback_category_owners.len() > 1
            {
                reasons.push(format!(
                    "fallback category is declared by more than one loaded package ({})",
                    fallback_category_owners.join(", ")
                ));
            }
        }
        if let Some(codecs) = &resolved.codecs
        {
            for left_index in 0..codecs.builtins.len()
            {
                for right_index in left_index.saturating_add(1)..codecs.builtins.len()
                {
                    let Some(left_spec) = codecs.builtins.get(left_index) else
                    {
                        continue;
                    };
                    let Some(right_spec) = codecs.builtins.get(right_index) else
                    {
                        continue;
                    };
                    if left_spec == right_spec
                    {
                        continue;
                    }
                    if let Some(conflict) = builtin_codec_conflict(left_spec, right_spec)
                    {
                        reasons.push(conflict);
                    }
                }
            }
        }
        if let Some(plugins) = &resolved.plugins
        {
            let mut owners: BTreeMap<&str, &str> = BTreeMap::new();
            for plugin in &plugins.plugins
            {
                for operation in &plugin.operations
                {
                    if let Some(other) = owners.insert(operation.as_str(), plugin.id.as_str())
                    {
                        reasons.push(format!(
                            "plugin operation `{operation}` is declared by both `{other}` and `{}`",
                            plugin.id
                        ));
                    }
                }
            }
        }
        if let Some(infrastructure) = &resolved.infrastructure
        {
            let mut runtime_owners: BTreeMap<&str, &str> = BTreeMap::new();
            for runtime in &infrastructure.runtimes
            {
                if let Some(other) = runtime_owners.insert(runtime.kind.id(), runtime.name.as_str())
                {
                    reasons.push(format!(
                        "runtime kind `{}` is declared by both `{other}` and `{}`",
                        runtime.kind.id(),
                        runtime.name
                    ));
                }
            }
        }
        if let Some(compatibility) = &resolved.compatibility
        {
            let mut families: BTreeSet<&str> = BTreeSet::new();
            let mut extension_owners: BTreeMap<&str, &str> = BTreeMap::new();
            for family in &compatibility.content.asset_families
            {
                if !families.insert(family.family.as_str())
                {
                    reasons.push(format!(
                        "asset family `{}` is declared more than once",
                        family.family
                    ));
                }
                for extension in &family.extensions
                {
                    if let Some(other) = extension_owners.insert(extension.as_str(), family.family.as_str())
                    {
                        reasons.push(format!(
                            "asset family extension `{extension}` is declared by both `{other}` and `{}`",
                            family.family
                        ));
                    }
                }
            }
        }
        if let Some(spec) = &package.strategies
        {
            for strategy in &spec.strategies
            {
                let plugin = resolved
                    .plugins
                    .as_ref()
                    .and_then(|plugins| {
                        plugins
                            .plugins
                            .iter()
                            .find(|plugin| plugin.id == strategy.plugin)
                    });
                let Some(plugin) = plugin else
                {
                    reasons.push(format!(
                        "strategy `{}` for concern `{}` references plugin `{}`, which is not declared",
                        strategy.id, strategy.concern, strategy.plugin
                    ));
                    continue;
                };
                let operation = strategy.concern.operation();
                if !plugin.operations.iter().any(|item| item == operation)
                {
                    reasons.push(format!(
                        "strategy `{}` for concern `{}` requires plugin `{}` operation `{operation}`",
                        strategy.id, strategy.concern, strategy.plugin
                    ));
                }
            }
        }
        if let Some(deployment) = &resolved.deployment
        {
            if let crate::game::DeploymentStrategy::Custom(strategy_id) = &deployment.strategy
                && let Some(reason) = missing_custom_strategy(
                    &resolved,
                    StrategyConcern::Deployment,
                    "deployment",
                    strategy_id,
                )
            {
                reasons.push(reason);
            }
        }
        if let Some(launch) = &resolved.launch
            && let Some(crate::game::LaunchStrategy::Custom(strategy_id)) = &launch.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Launch,
                "launch",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(conflicts) = &resolved.conflicts
            && let crate::game::ConflictStrategy::Custom(strategy_id) = &conflicts.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Conflicts,
                "conflicts",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(load_order) = &resolved.load_order
            && let crate::game::LoadOrderStrategy::Custom(strategy_id) = &load_order.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::LoadOrder,
                "load-order",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(placement) = &resolved.placement
            && let Some(crate::game::PlacementStrategy::Custom(strategy_id)) = &placement.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Placement,
                "placement",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(saves) = &resolved.saves
            && let Some(crate::game::SaveStrategy::Custom(strategy_id)) = &saves.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Saves,
                "saves",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if let Some(bootstrap) = &resolved.bootstrap
            && let Some(crate::game::BootstrapStrategy::Custom(strategy_id)) = &bootstrap.strategy
            && let Some(reason) = missing_custom_strategy(
                &resolved,
                StrategyConcern::Bootstrap,
                "bootstrap",
                strategy_id,
            )
        {
            reasons.push(reason);
        }
        if !reasons.is_empty()
        {
            rejections.push((id.clone(), reasons.join("; ")));
        }
    }
    for (id, reason) in rejections
    {
        if let Some(record) = records.get_mut(&id)
        {
            record.outcome = PackageOutcome::Rejected { reason };
        }
    }
}

fn builtin_codec_conflict(left: &BuiltinCodecSpec, right: &BuiltinCodecSpec) -> Option<String>
{
    return match (left, right)
    {
        (
            BuiltinCodecSpec::Exact { id: left_id, .. },
            BuiltinCodecSpec::Exact { id: right_id, .. },
        ) if left_id == right_id =>
        {
            Some(format!(
                "codec `{left_id}` is claimed by two different implementations"
            ))
        }
        (
            BuiltinCodecSpec::Exact { id, .. },
            BuiltinCodecSpec::Family {
                namespace, suffix, ..
            },
        )
        | (
            BuiltinCodecSpec::Family {
                namespace, suffix, ..
            },
            BuiltinCodecSpec::Exact { id, .. },
        ) if id.namespace() == namespace.as_str()
            && id.name().ends_with(suffix.as_str())
            && id.name().len() > suffix.len() =>
        {
            Some(format!(
                "codec `{id}` and family `{namespace}.*{suffix}` claim the same codec"
            ))
        }
        (
            BuiltinCodecSpec::Family {
                namespace: left_namespace,
                suffix: left_suffix,
                ..
            },
            BuiltinCodecSpec::Family {
                namespace: right_namespace,
                suffix: right_suffix,
                ..
            },
        ) if left_namespace == right_namespace
            && (left_suffix.ends_with(right_suffix.as_str())
                || right_suffix.ends_with(left_suffix.as_str())) =>
        {
            Some(format!(
                "codec families `{left_namespace}.*{left_suffix}` and `{right_namespace}.*{right_suffix}` overlap"
            ))
        }
        _ => None,
    };
}

fn missing_custom_strategy(
    resolved: &LoadedPackage,
    concern: StrategyConcern,
    section: &str,
    // strategy-text: allow: the policy parser already validated this id as a StrategyId before storing it in the typed strategy enum's Custom variant
    strategy_id: &str,
) -> Option<String>
{
    let declared = resolved.strategies.as_ref().is_some_and(|spec| {
        spec.strategies.iter().any(|strategy| {
            strategy.concern == concern && strategy.id.as_str() == strategy_id
        })
    });
    if declared
    {
        return None;
    }
    let mut known: Vec<&str> = match concern
    {
        StrategyConcern::Deployment => crate::game::DeploymentStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::Launch => crate::game::LaunchStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::Conflicts => crate::game::ConflictStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::LoadOrder => crate::game::LoadOrderStrategy::ALL
            .iter()
            .map(|strategy| strategy.policy_id())
            .collect(),
        StrategyConcern::Placement => crate::game::PlacementStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::Saves => crate::game::SaveStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::Bootstrap => crate::game::BootstrapStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
    };
    if let Some(spec) = &resolved.strategies
    {
        for strategy in &spec.strategies
        {
            if strategy.concern == concern
            {
                known.push(strategy.id.as_str());
            }
        }
    }
    return Some(format!(
        "`{section}` strategy `{strategy_id}` is not supported (known strategies: {})",
        known.join(", ")
    ));
}

fn topological_ids(graph: &BTreeMap<String, Vec<String>>) -> Vec<String>
{
    let mut ordered: Vec<String> = Vec::new();
    let mut emitted: BTreeSet<String> = BTreeSet::new();
    while ordered.len() < graph.len()
    {
        let mut progressed = false;
        for (id, dependencies) in graph
        {
            if emitted.contains(id)
            {
                continue;
            }
            let ready = dependencies
                .iter()
                .all(|dependency| !graph.contains_key(dependency) || emitted.contains(dependency));
            if ready
            {
                ordered.push(id.clone());
                emitted.insert(id.clone());
                progressed = true;
            }
        }
        if !progressed
        {
            break;
        }
    }
    return ordered;
}

fn load_root(
    source: PackageSourceKind,
    root: &Path,
    host_version: ContractVersion,
    records: &mut BTreeMap<String, PackageRecord>,
) -> Result<(), AppError>
{
    for (id, directory) in list_package_directories(root)?
    {
        let location = PackageLocation {
            id: id.clone(),
            source,
            source_root: root.to_path_buf(),
            directory,
        };
        let record = load_package_record(location, host_version);
        match records.entry(id)
        {
            std::collections::btree_map::Entry::Vacant(entry) =>
            {
                entry.insert(record);
            }
            std::collections::btree_map::Entry::Occupied(mut entry) =>
            {
                entry.get_mut().shadows.push(PackageShadow {
                    source,
                    source_root: root.to_path_buf(),
                });
            }
        }
    }
    return Ok(());
}

fn load_package_record(location: PackageLocation, host_version: ContractVersion) -> PackageRecord
{
    let table = match parse_manifest(&location)
    {
        Ok(table) => table,
        Err(reason) => return location.rejected(reason),
    };
    match check_contract(&table, host_version)
    {
        Ok(()) => {}
        Err(ContractCheckFailure::Rejected { reason }) => return location.rejected(reason),
        Err(ContractCheckFailure::Skew {
            package_contract,
            host_contract,
        }) =>
        {
            return location.record(PackageOutcome::Skew {
                package_contract,
                host_contract,
            });
        }
    }
    return match parse_loaded_package(&location, &table)
    {
        Ok(package) => location.record(PackageOutcome::Loaded(package)),
        Err(reason) => location.rejected(reason),
    };
}

fn parse_manifest(location: &PackageLocation) -> Result<toml::Table, String>
{
    let manifest_path = location.directory.join(PACKAGE_MANIFEST_NAME);
    let text = fs::read_to_string(&manifest_path)
        .map_err(|err| format!("read {}: {err}", manifest_path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", manifest_path.display()))?;
    let toml::Value::Table(table) = parsed else
    {
        return Err(format!("{} is not a TOML table", manifest_path.display()));
    };
    return Ok(table);
}

fn check_contract(table: &toml::Table, host_version: ContractVersion) -> Result<(), ContractCheckFailure>
{
    let Some(contract_text) = table.get("contract").and_then(toml::Value::as_str) else
    {
        return Err(ContractCheckFailure::Rejected {
            reason: "field `contract` must be a string".to_string(),
        });
    };
    let package_version = ContractVersion::parse(contract_text).map_err(|reason| {
        ContractCheckFailure::Rejected {
            reason: format!("invalid contract `{contract_text}`: {reason}"),
        }
    })?;
    if package_version > host_version
    {
        return Err(ContractCheckFailure::Skew {
            package_contract: contract_text.to_string(),
            host_contract: HOST_CONTRACT.to_string(),
        });
    }
    if package_version == host_version
    {
        for key in table.keys()
        {
            if !KNOWN_ENVELOPE_KEYS.contains(&key.as_str())
            {
                return Err(ContractCheckFailure::Rejected {
                    reason: format!("unknown key `{key}` under contract {HOST_CONTRACT}"),
                });
            }
        }
    }
    return Ok(());
}

fn optional_bool_flag(table: &toml::Table, key: &str) -> Result<bool, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(false);
    };
    let Some(flag) = value.as_bool() else
    {
        return Err(format!("field `{key}` must be a boolean"));
    };
    return Ok(flag);
}

fn parse_loaded_package(location: &PackageLocation, table: &toml::Table) -> Result<LoadedPackage, String>
{
    let id = required_text(table, "id")?;
    if id != location.id
    {
        return Err(format!(
            "package id `{id}` does not match its directory `{}`",
            location.id
        ));
    }
    PackageId::parse(id)?;
    let version = required_text(table, "version")?.to_string();
    let contract = required_text(table, "contract")?.to_string();
    let game_text = required_text(table, "adapter")?;
    let game = GameId::parse(game_text)?;
    let compiled_adapter = optional_bool_flag(table, "compiled_adapter")?;
    let capability_texts = string_list(table, "capabilities")?;
    let mut capabilities = Vec::with_capacity(capability_texts.len());
    for capability in &capability_texts
    {
        capabilities.push(CapabilityId::parse(capability)?);
    }
    let extension_capabilities =
        capability_files::validate_capability_files(&location.directory, &capabilities)?;
    let metadata = if capabilities.iter().any(|capability| capability.as_str() == "game")
    {
        Some(parse_game_metadata_spec(&location.directory.join("game.toml"))?)
    }
    else
    {
        None
    };
    let readme = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "readme")
    {
        Some(parse_readme_spec(&location.directory.join("readme.toml"))?)
    }
    else
    {
        None
    };
    let mut compatibility = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "compatibility")
    {
        Some(parse_compatibility_spec(
            &location.directory.join("compatibility.toml"),
        )?)
    }
    else
    {
        None
    };
    if capabilities
        .iter()
        .any(|capability| capability.as_str() == "compatibility-rules")
    {
        let rules = parse_compatibility_rules_file(
            &location.directory.join("compatibility-rules.json"),
        )?;
        compatibility
            .get_or_insert_with(CompatibilitySpec::default)
            .compatibility_rules = rules;
    }
    let hazards = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "hazards")
    {
        Some(parse_hazards_spec(&location.directory.join("hazards.toml"))?)
    }
    else
    {
        None
    };
    let deployment = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "deployment")
    {
        Some(parse_deployment_spec(
            &location.directory.join("deployment.toml"),
        )?)
    }
    else
    {
        None
    };
    let conflicts = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "conflicts")
    {
        Some(parse_conflicts_spec(
            &location.directory.join("conflicts.toml"),
        )?)
    }
    else
    {
        None
    };
    let discovery = if capabilities.iter().any(|capability| capability.as_str() == "discovery")
    {
        Some(parse_discovery_spec(&location.directory.join("discovery.toml"))?)
    }
    else
    {
        None
    };
    let placement = if capabilities.iter().any(|capability| capability.as_str() == "placement")
    {
        Some(parse_placement_spec(&location.directory.join("placement.toml"))?)
    }
    else
    {
        None
    };
    let saves = if capabilities.iter().any(|capability| capability.as_str() == "saves")
    {
        Some(parse_saves_spec(&location.directory.join("saves.toml"))?)
    }
    else
    {
        None
    };
    let components = if capabilities.iter().any(|capability| capability.as_str() == "components")
    {
        Some(parse_components_spec(&location.directory.join("components.toml"))?)
    }
    else
    {
        None
    };
    let context_rules = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "context-rules")
    {
        Some(parse_context_rules_spec(
            &location.directory.join("context-rules.toml"),
        )?)
    }
    else
    {
        None
    };
    let dependencies = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "dependencies")
    {
        Some(parse_dependencies_spec(
            &location.directory.join("dependencies.toml"),
        )?)
    }
    else
    {
        None
    };
    let infrastructure = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "infrastructure")
    {
        Some(parse_infrastructure_spec(
            &location.directory.join("infrastructure.toml"),
        )?)
    }
    else
    {
        None
    };
    let variants = if capabilities.iter().any(|capability| capability.as_str() == "variants")
    {
        Some(parse_variants_spec(&location.directory.join("variants.toml"))?)
    }
    else
    {
        None
    };
    let bootstrap = if capabilities.iter().any(|capability| capability.as_str() == "bootstrap")
    {
        Some(parse_bootstrap_spec(&location.directory.join("bootstrap.toml"))?)
    }
    else
    {
        None
    };
    let diagnostics = if capabilities.iter().any(|capability| capability.as_str() == "diagnostics")
    {
        Some(parse_diagnostics_spec(&location.directory.join("diagnostics.toml"))?)
    }
    else
    {
        None
    };
    let codecs = if capabilities.iter().any(|capability| capability.as_str() == "codecs")
    {
        Some(parse_codecs_spec(&location.directory, &location.directory.join("codecs.toml"))?)
    }
    else
    {
        None
    };
    let plugins = if capabilities.iter().any(|capability| capability.as_str() == "plugins")
    {
        Some(parse_plugins_spec(&location.directory, &location.directory.join("plugins.toml"))?)
    }
    else
    {
        None
    };
    let strategies = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "strategies")
    {
        Some(parse_strategies_spec(
            &location.directory.join("strategies.toml"),
        )?)
    }
    else
    {
        None
    };
    let shapes = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "package-shapes")
    {
        Some(parse_shapes_spec(&location.directory.join("shapes.toml"))?)
    }
    else
    {
        None
    };
    let content_categories = if capabilities
        .iter()
        .any(|capability| capability.as_str() == "content-categories")
    {
        Some(parse_content_categories_spec(
            &location.directory.join("categories.toml"),
        )?)
    }
    else
    {
        None
    };
    let load_order = if capabilities.iter().any(|capability| capability.as_str() == "load-order")
    {
        Some(parse_load_order_spec(&location.directory.join("load-order.toml"))?)
    }
    else
    {
        None
    };
    let adopt = if capabilities.iter().any(|capability| capability.as_str() == "adopt")
    {
        Some(parse_adopt_spec(&location.directory.join("adopt.toml"))?)
    }
    else
    {
        None
    };
    let launch = if capabilities.iter().any(|capability| capability.as_str() == "launch")
    {
        Some(parse_launch_spec(&location.directory.join("launch.toml"))?)
    }
    else
    {
        None
    };
    let depends = optional_string_list(table, "depends")?;
    let content_identity = package_content_identity(&location.directory)
        .map_err(|reason| format!("content identity: {reason}"))?;
    return Ok(LoadedPackage {
        version,
        contract,
        game,
        compiled_adapter,
        capabilities,
        extension_capabilities,
        metadata,
        readme,
        compatibility,
        hazards,
        deployment,
        conflicts,
        discovery,
        placement,
        saves,
        components,
        context_rules,
        dependencies,
        infrastructure,
        variants,
        bootstrap,
        diagnostics,
        codecs,
        plugins,
        strategies,
        shapes,
        content_categories,
        load_order,
        adopt,
        launch,
        depends,
        content_identity,
    });
}

fn optional_extension_vocabulary(table: &toml::Table, path: &Path, key: &str) -> Result<Vec<String>, String>
{
    let mut extensions = Vec::new();
    for value in optional_string_list(table, key)?
    {
        let normalized = value.trim().trim_start_matches('.').to_ascii_lowercase();
        if normalized.is_empty()
            || normalized.contains('/')
            || normalized.contains('\\')
            || !normalized.chars().all(|character| return character.is_ascii_alphanumeric() || character == '_' || character == '-')
        {
            return Err(format!(
                "{} content `{key}` entry `{value}` must be a file extension without path separators",
                path.display()
            ));
        }
        if !extensions.contains(&normalized)
        {
            extensions.push(normalized);
        }
    }
    return Ok(extensions);
}

fn optional_content_patterns(
    table: &toml::Table,
    path: &Path,
    key: &str,
) -> Result<Vec<String>, String>
{
    let mut patterns = Vec::new();
    for value in optional_string_list(table, key)?
    {
        let lower = value.trim().to_ascii_lowercase();
        if lower.is_empty() || lower.contains('/') || lower.contains('\\')
        {
            return Err(format!(
                "{} content `{key}` entry `{value}` must be a file name or suffix",
                path.display()
            ));
        }
        if !patterns.contains(&lower)
        {
            patterns.push(lower);
        }
    }
    return Ok(patterns);
}

fn parse_compatibility_spec(path: &Path) -> Result<CompatibilitySpec, String>
{
    let root = parse_toml_table(path)?;
    let mut manual_payloads = Vec::new();
    let mut seen_extensions: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    if let Some(entries) = root.get("manual_payload")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `manual_payload` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(table) = entry.as_table() else
            {
                return Err(format!("{} manual_payload entries must be tables", path.display()));
            };
            let extensions = optional_string_list(table, "extensions")?;
            if extensions.is_empty()
            {
                return Err(format!("{} manual_payload must declare extensions", path.display()));
            }
            let mut normalized = Vec::with_capacity(extensions.len());
            for extension in extensions
            {
                let lower = extension.trim_start_matches('.').to_ascii_lowercase();
                if lower.is_empty()
                    || lower.len() > 24
                    || !lower
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
                {
                    return Err(format!(
                        "{} manual_payload extension `{extension}` is not a file extension",
                        path.display()
                    ));
                }
                if !seen_extensions.insert(lower.clone())
                {
                    return Err(format!(
                        "{} manual_payload extension `{lower}` is declared twice",
                        path.display()
                    ));
                }
                normalized.push(lower);
            }
            let tool = required_text(table, "tool")?.trim().to_string();
            if tool.is_empty()
            {
                return Err(format!("{} manual_payload tool must not be empty", path.display()));
            }
            let reason = required_text(table, "reason")?.trim().to_string();
            if reason.is_empty()
            {
                return Err(format!("{} manual_payload reason must not be empty", path.display()));
            }
            manual_payloads.push(ManualPayloadRuleSpec {
                extensions: normalized,
                tool,
                reason,
            });
        }
    }
    let mut installer_package_extensions = Vec::new();
    let mut tool_step_extensions = Vec::new();
    if let Some(value) = root.get("tool_steps")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `tool_steps` must be a table", path.display()));
        };
        for (key, target) in [
            ("installer_extensions", &mut installer_package_extensions),
            ("tool_step_extensions", &mut tool_step_extensions),
        ]
        {
            for extension in optional_string_list(table, key)?
            {
                let lower = extension.trim_start_matches('.').to_ascii_lowercase();
                if lower.is_empty()
                    || lower.len() > 24
                    || !lower
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
                {
                    return Err(format!(
                        "{} {key} entry `{extension}` is not a file extension",
                        path.display()
                    ));
                }
                target.push(lower);
            }
        }
    }
    let content = if let Some(value) = root.get("content")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `content` must be a table", path.display()));
        };
        let loose_overlay_folder = match table.get("loose_overlay_folder")
        {
            None => None,
            Some(value) =>
            {
                let Some(folder) = value.as_str() else
                {
                    return Err(format!(
                        "{} field `content.loose_overlay_folder` must be a string",
                        path.display()
                    ));
                };
                let trimmed = folder.trim_matches('/');
                if trimmed.is_empty()
                    || trimmed.split('/').any(|part| part.is_empty() || part == ".." || part == ".")
                {
                    return Err(format!(
                        "{} content loose_overlay_folder `{folder}` must be a relative folder",
                        path.display()
                    ));
                }
                Some(trimmed.to_string())
            }
        };
        let loose_game_folders = parse_relative_folders(table, "loose_game_folders", path)?;
        let mut loose_extensions = Vec::new();
        for extension in optional_string_list(table, "loose_extensions")?
        {
            let lower = extension.trim_start_matches('.').to_ascii_lowercase();
            if lower.is_empty()
                || lower.len() > 24
                || !lower
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
            {
                return Err(format!(
                    "{} content loose extension `{extension}` is not a file extension",
                    path.display()
                ));
            }
            loose_extensions.push(lower);
        }
        let bool_field = |key: &str| -> Result<bool, String> {
            table.get(key).map_or(Ok(false), |value| {
                value.as_bool().ok_or_else(|| {
                    format!("{} field `content.{key}` must be a boolean", path.display())
                })
            })
        };
        let game_directories_below_root_only = bool_field("game_directories_below_root_only")?;
        let scripts_folder_root = bool_field("scripts_folder_root")?;
        let mods_folder_mod_root = bool_field("mods_folder_mod_root")?;
        let add_on_delivery_support = bool_field("add_on_delivery_support")?;
        let is_64_bit = bool_field("is_64_bit")?;
        let mut variant_folders = Vec::new();
        for folder in optional_string_list(table, "variant_folders")?
        {
            validate_discovery_name("variant folder", &folder)?;
            variant_folders.push(folder.to_ascii_lowercase());
        }
        let mut modloader_overlay_folders = Vec::new();
        // domain-vocabulary: allow: package policy schema field name
        for folder in optional_string_list(table, "modloader_overlay_folders")?
        {
            // domain-vocabulary: allow: package policy schema field name
            validate_discovery_name("modloader overlay folder", &folder)?;
            modloader_overlay_folders.push(folder.to_ascii_lowercase());
        }
        let mut user_data_suffixes = Vec::new();
        for suffix in optional_string_list(table, "user_data_suffixes")?
        {
            let lower = suffix.to_ascii_lowercase();
            if !lower.starts_with('.') || lower.len() < 2 || lower.contains('/') || lower.contains('\\')
            {
                return Err(format!(
                    "{} content user_data_suffix `{suffix}` must be a file suffix like `.set`",
                    path.display()
                ));
            }
            user_data_suffixes.push(lower);
        }
        let mut user_data_names = Vec::new();
        for name in optional_string_list(table, "user_data_names")?
        {
            validate_discovery_name("user data file", &name)?;
            user_data_names.push(name.to_ascii_lowercase());
        }
        let mut user_data_prefixes = Vec::new();
        for prefix in optional_string_list(table, "user_data_prefixes")?
        {
            if prefix.is_empty()
                || prefix.len() > 64
                || !prefix
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-' || character == '.')
            {
                return Err(format!(
                    "{} content user_data_prefix `{prefix}` is not a file prefix",
                    path.display()
                ));
            }
            user_data_prefixes.push(prefix.to_ascii_lowercase());
        }
        let mut mergeable_files = Vec::new();
        for name in optional_string_list(table, "mergeable_files")?
        {
            validate_discovery_name("mergeable resource file", &name)?;
            mergeable_files.push(name.to_ascii_lowercase());
        }
        let mut mergeable_suffixes = Vec::new();
        for suffix in optional_string_list(table, "mergeable_suffixes")?
        {
            let lower = suffix.to_ascii_lowercase();
            if !lower.starts_with('.') || lower.len() < 2 || lower.contains('/') || lower.contains('\\')
            {
                return Err(format!(
                    "{} content mergeable_suffix `{suffix}` must be a file suffix like `.ide`",
                    path.display()
                ));
            }
            mergeable_suffixes.push(lower);
        }
        let mut override_only_loader_data = Vec::new();
        for name in optional_string_list(table, "override_only_loader_data")?
        {
            validate_discovery_name("override-only loader data file", &name)?;
            override_only_loader_data.push(name.to_ascii_lowercase());
        }
        let mut baseline_folders = std::collections::BTreeMap::new();
        let mut seen_baseline_folders: BTreeSet<String> = BTreeSet::new();
        if let Some(value) = table.get("baseline")
        {
            let Some(baseline) = value.as_table() else
            {
                return Err(format!("{} field `content.baseline` must be a table", path.display()));
            };
            for (folder, extensions) in baseline
            {
                validate_folder_name("baseline folder", folder)?;
                if !seen_baseline_folders.insert(folder.to_ascii_lowercase())
                {
                    return Err(format!(
                        "{} content.baseline folder `{folder}` is declared more than once",
                        path.display()
                    ));
                }
                let Some(extensions) = extensions.as_array() else
                {
                    return Err(format!(
                        "{} content.baseline `{folder}` must be an array of extensions",
                        path.display()
                    ));
                };
                let mut normalized = Vec::new();
                for extension in extensions
                {
                    let Some(extension) = extension.as_str() else
                    {
                        return Err(format!(
                            "{} content.baseline `{folder}` extensions must be strings",
                            path.display()
                        ));
                    };
                    let lower = extension.trim_start_matches('.').to_ascii_lowercase();
                    if lower.is_empty()
                        || lower.len() > 24
                        || !lower.chars().all(|character| {
                            character.is_ascii_alphanumeric() || character == '_' || character == '-'
                        })
                    {
                        return Err(format!(
                            "{} content baseline extension `{extension}` is not a file extension",
                            path.display()
                        ));
                    }
                    if !normalized.contains(&lower)
                    {
                        normalized.push(lower);
                    }
                }
                baseline_folders.insert(folder.clone(), normalized);
            }
        }
        let mut asset_families = Vec::new();
        let mut seen_asset_families: BTreeSet<String> = BTreeSet::new();
        let mut asset_extension_owners: BTreeMap<String, String> = BTreeMap::new();
        if let Some(entries) = table.get("asset_family")
        {
            let Some(entries) = entries.as_array() else
            {
                return Err(format!(
                    "{} field `content.asset_family` must be an array of tables",
                    path.display()
                ));
            };
            for entry in entries
            {
                let Some(entry) = entry.as_table() else
                {
                    return Err(format!(
                        "{} content.asset_family entries must be tables",
                        path.display()
                    ));
                };
                let family = required_text(entry, "family")?.trim().to_ascii_lowercase();
                if family.is_empty()
                    || !family
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
                {
                    return Err(format!(
                        "{} asset family `{family}` is not a short identifier",
                        path.display()
                    ));
                }
                if !seen_asset_families.insert(family.clone())
                {
                    return Err(format!(
                        "{} asset family `{family}` is declared twice",
                        path.display()
                    ));
                }
                let mut extensions = Vec::new();
                for extension in optional_string_list(entry, "extensions")?
                {
                    let lower = extension.trim_start_matches('.').to_ascii_lowercase();
                    if lower.is_empty()
                        || lower.len() > 24
                        || !lower
                            .chars()
                            .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
                    {
                        return Err(format!(
                            "{} asset family extension `{extension}` is not a file extension",
                            path.display()
                        ));
                    }
                    if let Some(other) = asset_extension_owners.get(&lower)
                    {
                        return Err(format!(
                            "{} asset family extension `{lower}` is declared by both `{other}` and `{family}`",
                            path.display()
                        ));
                    }
                    asset_extension_owners.insert(lower.clone(), family.clone());
                    extensions.push(lower);
                }
                if extensions.is_empty()
                {
                    return Err(format!(
                        "{} asset family `{family}` must declare extensions",
                        path.display()
                    ));
                }
                asset_families.push(AssetFamilySpec { family, extensions });
            }
        }
        let mut risk_rules = Vec::new();
        if let Some(entries) = table.get("risk")
        {
            let Some(entries) = entries.as_array() else
            {
                return Err(format!(
                    "{} field `content.risk` must be an array of tables",
                    path.display()
                ));
            };
            let mut seen_ids: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            for entry in entries
            {
                let Some(entry) = entry.as_table() else
                {
                    return Err(format!(
                        "{} content.risk entries must be tables",
                        path.display()
                    ));
                };
                let id = required_text(entry, "id")?.trim().to_string();
                if id.is_empty()
                    || !id
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
                {
                    return Err(format!(
                        "{} content risk `{id}` is not a short identifier",
                        path.display()
                    ));
                }
                if !seen_ids.insert(id.clone())
                {
                    return Err(format!(
                        "{} content risk `{id}` is declared twice",
                        path.display()
                    ));
                }
                let message = required_text(entry, "message")?.trim().to_string();
                if message.is_empty()
                {
                    return Err(format!(
                        "{} content risk `{id}` must declare a message",
                        path.display()
                    ));
                }
                let names: Vec<String> = optional_string_list(entry, "names")?
                    .into_iter()
                    .map(|name| name.trim().to_ascii_lowercase())
                    .filter(|name| !name.is_empty())
                    .collect();
                let suffixes: Vec<String> = optional_string_list(entry, "suffixes")?
                    .into_iter()
                    .map(|suffix| suffix.trim().to_ascii_lowercase())
                    .filter(|suffix| !suffix.is_empty())
                    .collect();
                let contains: Vec<String> = optional_string_list(entry, "contains")?
                    .into_iter()
                    .map(|fragment| fragment.trim().to_ascii_lowercase())
                    .filter(|fragment| !fragment.is_empty())
                    .collect();
                if names.is_empty() && suffixes.is_empty() && contains.is_empty()
                {
                    return Err(format!(
                        "{} content risk `{id}` must declare names, suffixes or contains",
                        path.display()
                    ));
                }
                risk_rules.push(RiskRuleSpec {
                    id,
                    names,
                    suffixes,
                    contains,
                    message,
                });
            }
        }
        let plugin_config_names = optional_content_patterns(table, path, "plugin_config_names")?;
        let script_replacement_suffixes =
            optional_content_patterns(table, path, "script_replacement_suffixes")?;
        let image_replacement_suffixes =
            optional_content_patterns(table, path, "image_replacement_suffixes")?;
        let wholesale_archive_suffixes =
            optional_content_patterns(table, path, "wholesale_archive_suffixes")?;
        let archive_extensions = optional_extension_vocabulary(table, path, "archive_extensions")?;
        let streamed_asset_extensions =
            optional_extension_vocabulary(table, path, "streamed_asset_extensions")?;
        let linkable_extensions =
            optional_extension_vocabulary(table, path, "linkable_extensions")?;
        let copy_only_extensions =
            optional_extension_vocabulary(table, path, "copy_only_extensions")?;
        let mut loader_state_folders = Vec::new();
        for folder in optional_string_list(table, "loader_state_folders")?
        {
            validate_folder_name("loader state folder", &folder)?;
            loader_state_folders.push(folder.to_ascii_lowercase());
        }
        let image_replacement_folder = match table.get("image_replacement_folder")
        {
            None => None,
            Some(value) =>
            {
                let Some(folder) = value.as_str() else
                {
                    return Err(format!(
                        "{} field `content.image_replacement_folder` must be a string",
                        path.display()
                    ));
                };
                let trimmed = folder.replace('\\', "/");
                let trimmed = trimmed.trim_matches('/').to_ascii_lowercase();
                if trimmed.is_empty()
                    || trimmed
                        .split('/')
                        .any(|part| part.is_empty() || part == ".." || part == ".")
                {
                    return Err(format!(
                        "{} content image_replacement_folder `{folder}` must be a relative folder",
                        path.display()
                    ));
                }
                Some(trimmed)
            }
        };
        ContentRulesSpec {
            loose_overlay_folder,
            loose_game_folders,
            loose_extensions,
            game_directories_below_root_only,
            variant_folders,
            scripts_folder_root,
            mods_folder_mod_root,
            add_on_delivery_support,
            is_64_bit,
            asset_families,
            modloader_overlay_folders,
            user_data_suffixes,
            user_data_names,
            user_data_prefixes,
            mergeable_files,
            mergeable_suffixes,
            override_only_loader_data,
            baseline_folders,
            risk_rules,
            plugin_config_names,
            script_replacement_suffixes,
            image_replacement_folder,
            image_replacement_suffixes,
            wholesale_archive_suffixes,
            archive_extensions,
            streamed_asset_extensions,
            linkable_extensions,
            copy_only_extensions,
            loader_state_folders,
        }
    }
    else
    {
        ContentRulesSpec::default()
    };
    let addon_packs = if let Some(value) = root.get("addon_packs")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `addon_packs` must be a table", path.display()));
        };
        let official_folder = required_text(table, "official_folder")?
            .replace('\\', "/")
            .trim_matches('/')
            .to_string();
        if official_folder.is_empty()
            || official_folder.split('/').any(|part| part.is_empty() || part == ".." || part == ".")
        {
            return Err(format!(
                "{} addon_packs official_folder must be a relative game folder",
                path.display()
            ));
        }
        Some(AddonPacksSpec { official_folder })
    }
    else
    {
        None
    };
    if manual_payloads.is_empty()
        && installer_package_extensions.is_empty()
        && tool_step_extensions.is_empty()
        && content == ContentRulesSpec::default()
        && addon_packs.is_none()
    {
        return Err(format!(
            "{} declares no manual payload rules, tool steps, content rules or add-on pack layout",
            path.display()
        ));
    }
    return Ok(CompatibilitySpec {
        manual_payloads,
        installer_package_extensions,
        tool_step_extensions,
        content,
        addon_packs,
        compatibility_rules: Vec::new(),
    });
}

fn parse_compatibility_rules_file(path: &Path) -> Result<Vec<CompatRuleSpec>, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: CompatibilityRulesFile = serde_json::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for rule in &parsed.rules
    {
        if rule.id.trim().is_empty()
        {
            return Err(format!("{} has a compatibility rule with an empty id", path.display()));
        }
        if !seen.insert(rule.id.clone())
        {
            return Err(format!("{} declares compatibility rule `{}` twice", path.display(), rule.id));
        }
        if rule.message.trim().is_empty()
        {
            return Err(format!(
                "{} compatibility rule `{}` needs a message",
                path.display(),
                rule.id
            ));
        }
    }
    return Ok(parsed.rules);
}

#[derive(Deserialize)]
struct CompatibilityRulesFile
{
    #[serde(default)]
    rules: Vec<CompatRuleSpec>,
}

fn parse_readme_spec(path: &Path) -> Result<ReadmeSpec, String>
{
    let root = parse_toml_table(path)?;
    let Some(table) = root.get("loader").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [loader] table", path.display()));
    };
    let read_spec = |key: &str| -> Result<Vec<String>, String> {
        let mut entries = Vec::new();
        for phrase in optional_string_list(table, key)?
        {
            let lower = phrase.trim().to_lowercase();
            if lower.is_empty()
            {
                return Err(format!("{} field `loader.{key}` has an empty phrase", path.display()));
            }
            entries.push(lower);
        }
        return Ok(entries);
    };
    let loader_names = read_spec("names")?;
    let loader_veto_phrases = read_spec("veto_phrases")?;
    let loader_free_phrases = read_spec("free_phrases")?;
    let mut runtime_steps = Vec::new();
    if let Some(entries) = root.get("runtime_step")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `runtime_step` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(step) = entry.as_table() else
            {
                return Err(format!("{} runtime_step entries must be tables", path.display()));
            };
            let label = required_text(step, "label")?.trim().to_string();
            let mut names = Vec::new();
            for name in optional_string_list(step, "names")?
            {
                let trimmed = name.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!("{} runtime_step name must not be empty", path.display()));
                }
                names.push(trimmed);
            }
            let mut files = Vec::new();
            for file in optional_string_list(step, "files")?
            {
                let trimmed = file.trim().to_string();
                if trimmed.is_empty()
                {
                    return Err(format!("{} runtime_step file must not be empty", path.display()));
                }
                files.push(trimmed);
            }
            if label.is_empty() || names.is_empty() || files.is_empty()
            {
                return Err(format!(
                    "{} runtime_step needs label, names and files",
                    path.display()
                ));
            }
            runtime_steps.push(RuntimeStepSpec { label, names, files });
        }
    }
    let mut layouts = Vec::new();
    let mut layout_ids: BTreeSet<String> = BTreeSet::new();
    if let Some(entries) = root.get("layout")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `layout` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(rule) = entry.as_table() else
            {
                return Err(format!("{} layout entries must be tables", path.display()));
            };
            let id = required_text(rule, "id")?.trim().to_string();
            if id.is_empty()
                || !id
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
            {
                return Err(format!("{} layout id `{id}` is not a short identifier", path.display()));
            }
            if !layout_ids.insert(id.clone())
            {
                return Err(format!(
                    "{} layout id `{id}` is declared more than once",
                    path.display()
                ));
            }
            let all_components = optional_string_list(rule, "all_components")?;
            let any_components = optional_string_list(rule, "any_components")?;
            for component in all_components.iter().chain(any_components.iter())
            {
                if ComponentId::parse(component).is_err()
                {
                    return Err(format!(
                        "{} layout `{id}` component `{component}` is not a component id",
                        path.display()
                    ));
                }
            }
            let mut path_folders = Vec::new();
            for folder in optional_string_list(rule, "path_folders")?
            {
                validate_folder_name("layout path folder", &folder)?;
                path_folders.push(folder.to_ascii_lowercase());
            }
            let mut any_segment_names = Vec::new();
            for name in optional_string_list(rule, "any_segment_names")?
            {
                let lower = name.trim().to_ascii_lowercase();
                if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                {
                    return Err(format!(
                        "{} layout `{id}` segment name `{name}` must be one path segment",
                        path.display()
                    ));
                }
                any_segment_names.push(lower);
            }
            let file_prefix = match rule.get("file_prefix")
            {
                None => None,
                Some(value) =>
                {
                    let Some(text) = value.as_str() else
                    {
                        return Err(format!(
                            "{} layout `{id}` file_prefix must be a string",
                            path.display()
                        ));
                    };
                    let lower = text.trim().to_ascii_lowercase();
                    if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                    {
                        return Err(format!(
                            "{} layout `{id}` file_prefix must be a file name prefix",
                            path.display()
                        ));
                    }
                    Some(lower)
                }
            };
            let file_suffix = match rule.get("file_suffix")
            {
                None => None,
                Some(value) =>
                {
                    let Some(text) = value.as_str() else
                    {
                        return Err(format!(
                            "{} layout `{id}` file_suffix must be a string",
                            path.display()
                        ));
                    };
                    let lower = text.trim().to_ascii_lowercase();
                    if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                    {
                        return Err(format!(
                            "{} layout `{id}` file_suffix must be a file name suffix",
                            path.display()
                        ));
                    }
                    Some(lower)
                }
            };
            let numeric_rest_after_prefix =
                optional_bool_flag(rule, "numeric_rest_after_prefix")?;
            if numeric_rest_after_prefix && (file_prefix.is_none() || file_suffix.is_none())
            {
                return Err(format!(
                    "{} layout `{id}` numeric_rest_after_prefix requires file_prefix and file_suffix",
                    path.display()
                ));
            }
            let text = required_text(rule, "text")?.trim().to_string();
            if text.is_empty()
            {
                return Err(format!("{} layout `{id}` text must not be empty", path.display()));
            }
            let has_selector = !all_components.is_empty()
                || !any_components.is_empty()
                || !path_folders.is_empty()
                || !any_segment_names.is_empty()
                || file_prefix.is_some()
                || file_suffix.is_some();
            if !has_selector
            {
                return Err(format!("{} layout `{id}` declares no selector", path.display()));
            }
            layouts.push(LayoutRuleSpec {
                id,
                all_components,
                any_components,
                path_folders,
                any_segment_names,
                file_prefix,
                file_suffix,
                numeric_rest_after_prefix,
                text,
            });
        }
    }
    let mut source_hints = Vec::new();
    let mut source_hint_targets: BTreeSet<String> = BTreeSet::new();
    if let Some(entries) = root.get("source_hint")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!(
                "{} field `source_hint` must be an array of tables",
                path.display()
            ));
        };
        for entry in entries
        {
            let Some(hint) = entry.as_table() else
            {
                return Err(format!(
                    "{} source_hint entries must be tables",
                    path.display()
                ));
            };
            let target = required_text(hint, "target")?
                .trim()
                .replace('\\', "/")
                .to_ascii_lowercase();
            if target.is_empty()
            {
                return Err(format!(
                    "{} source_hint target must not be empty",
                    path.display()
                ));
            }
            let mut extensions = Vec::new();
            for extension in optional_string_list(hint, "extensions")?
            {
                let trimmed = extension.trim().trim_start_matches('.').to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!(
                        "{} source_hint `{target}` extension must not be empty",
                        path.display()
                    ));
                }
                extensions.push(trimmed);
            }
            let mut names = Vec::new();
            for name in optional_string_list(hint, "names")?
            {
                let trimmed = name.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!(
                        "{} source_hint `{target}` name must not be empty",
                        path.display()
                    ));
                }
                names.push(trimmed);
            }
            let mut mirror_folders = Vec::new();
            for folder in optional_string_list(hint, "mirror_folders")?
            {
                validate_folder_name("source hint mirror folder", &folder)?;
                mirror_folders.push(folder.to_ascii_lowercase());
            }
            let mut mention_phrases = Vec::new();
            for phrase in optional_string_list(hint, "mention_phrases")?
            {
                let trimmed = phrase.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!(
                        "{} source_hint `{target}` mention phrase must not be empty",
                        path.display()
                    ));
                }
                mention_phrases.push(trimmed);
            }
            if extensions.is_empty()
                && names.is_empty()
                && mirror_folders.is_empty()
                && mention_phrases.is_empty()
            {
                return Err(format!(
                    "{} source_hint `{target}` declares no extensions, names, mirror folders or mention phrases",
                    path.display()
                ));
            }
            if !source_hint_targets.insert(target.clone())
            {
                return Err(format!(
                    "{} source_hint target `{target}` is declared more than once",
                    path.display()
                ));
            }
            source_hints.push(SourceHintSpec {
                target,
                extensions,
                names,
                mirror_folders,
                mention_phrases,
            });
        }
    }
    if loader_names.is_empty()
        && loader_veto_phrases.is_empty()
        && loader_free_phrases.is_empty()
        && runtime_steps.is_empty()
        && layouts.is_empty()
        && source_hints.is_empty()
    {
        return Err(format!(
            "{} readme capability declares no loader vocabulary, runtime steps, layouts or source hints",
            path.display()
        ));
    }
    return Ok(ReadmeSpec {
        loader_names,
        loader_veto_phrases,
        loader_free_phrases,
        runtime_steps,
        layouts,
        source_hints,
    });
}

fn parse_deployment_spec(path: &Path) -> Result<DeploymentSpec, String>
{
    let root = parse_toml_table(path)?;
    let Some(table) = root.get("deployment").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [deployment] table", path.display()));
    };
    let strategy = required_extensible_strategy(
        table,
        "deployment",
        &crate::game::DeploymentStrategy::ALL,
        crate::game::DeploymentStrategy::id,
        crate::game::DeploymentStrategy::Custom,
    )?;
    return Ok(DeploymentSpec { strategy });
}

fn parse_conflicts_spec(path: &Path) -> Result<ConflictsSpec, String>
{
    let root = parse_toml_table(path)?;
    let Some(table) = root.get("conflicts").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [conflicts] table", path.display()));
    };
    let strategy = required_extensible_strategy(
        table,
        "conflicts",
        &crate::game::ConflictStrategy::ALL,
        crate::game::ConflictStrategy::id,
        crate::game::ConflictStrategy::Custom,
    )?;
    return Ok(ConflictsSpec { strategy });
}

fn optional_hazard_text(
    table: &toml::Table,
    id: &str,
    key: &str,
) -> Result<Option<String>, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(None);
    };
    let Some(text) = value.as_str() else
    {
        return Err(format!("hazard rule `{id}` field `{key}` must be a string"));
    };
    return Ok(Some(text.replace('\\', "/")));
}

fn parse_hazards_spec(path: &Path) -> Result<HazardsSpec, String>
{
    let root = parse_toml_table(path)?;
    let entries = match root.get("rule")
    {
        None => return Ok(HazardsSpec { rules: Vec::new() }),
        Some(value) =>
        {
            let Some(entries) = value.as_array() else
            {
                return Err(format!("{} field `rule` must be an array of tables", path.display()));
            };
            entries
        }
    };
    let mut rules = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a rule that is not a table", path.display()));
        };
        let id = required_text(table, "id")?.to_string();
        PackageId::parse(&id).map_err(|reason| format!("hazard rule id: {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("hazard rule `{id}` is declared twice"));
        }
        let kind_text = required_text(table, "kind")?;
        let Some(kind) = HazardRuleKind::from_id(kind_text) else
        {
            return Err(format!("hazard rule `{id}` has unknown kind `{kind_text}`"));
        };
        let message = required_text(table, "message")?.to_string();
        if message.trim().is_empty()
        {
            return Err(format!("hazard rule `{id}` has an empty message"));
        }
        let path = optional_hazard_text(table, &id, "path")?;
        if let Some(relative) = &path
        {
            validate_relative_destination("hazard rule path", relative)?;
            if relative.trim_matches('/').is_empty() || relative.trim_matches('/') == "."
            {
                return Err(format!("hazard rule `{id}` path must name a file"));
            }
        }
        let prefix = optional_hazard_text(table, &id, "prefix")?;
        if let Some(prefix) = &prefix
        {
            validate_relative_destination("hazard rule prefix", prefix)?;
            if prefix.is_empty()
            {
                return Err(format!("hazard rule `{id}` prefix must not be empty"));
            }
        }
        let suffix = optional_hazard_text(table, &id, "suffix")?;
        if let Some(suffix) = &suffix
            && suffix.is_empty()
        {
            return Err(format!("hazard rule `{id}` suffix must not be empty"));
        }
        let list_field = |key: &str| -> Result<Vec<String>, String> {
            let mut values = Vec::new();
            for value in optional_string_list(table, key)?
            {
                let normalized = value.replace('\\', "/");
                validate_relative_destination("hazard rule entry", &normalized)?;
                if normalized.trim_matches('/').is_empty() || normalized.trim_matches('/') == "."
                {
                    return Err(format!(
                        "hazard rule `{id}` field `{key}` must name a file or folder"
                    ));
                }
                values.push(normalized);
            }
            return Ok(values);
        };
        let loaders = list_field("loaders")?;
        let when_loaders_present = list_field("when_loaders_present")?;
        let marker_files = list_field("marker_files")?;
        let marker_dirs = list_field("marker_dirs")?;
        let mut folders = Vec::new();
        for folder in optional_string_list(table, "folders")?
        {
            let normalized = folder.replace('\\', "/");
            let trimmed = normalized.trim_end_matches('/');
            if !trimmed.is_empty()
            {
                validate_relative_destination("hazard rule folder", trimmed)?;
            }
            folders.push(trimmed.to_string());
        }
        match kind
        {
            HazardRuleKind::ProvidersFile | HazardRuleKind::ReplacedFile =>
            {
                if path.is_none()
                {
                    return Err(format!("hazard rule `{id}` kind `{}` requires `path`", kind.id()));
                }
            }
            HazardRuleKind::ReplacedSuffix =>
            {
                if suffix.is_none()
                {
                    return Err(format!("hazard rule `{id}` kind `{}` requires `suffix`", kind.id()));
                }
            }
            HazardRuleKind::MissingLoader =>
            {
                if prefix.is_some() == suffix.is_some()
                {
                    return Err(format!(
                        "hazard rule `{id}` kind `missing-loader` requires exactly one of `prefix` and `suffix`"
                    ));
                }
                if loaders.is_empty()
                {
                    return Err(format!(
                        "hazard rule `{id}` kind `missing-loader` requires `loaders`"
                    ));
                }
            }
            HazardRuleKind::DuplicateLoaders =>
            {
                if loaders.len() < 2
                {
                    return Err(format!(
                        "hazard rule `{id}` kind `duplicate-loaders` requires two or more `loaders`"
                    ));
                }
            }
            HazardRuleKind::LayeredOverlay =>
            {
                if prefix.is_none()
                {
                    return Err(format!("hazard rule `{id}` kind `{}` requires `prefix`", kind.id()));
                }
            }
            HazardRuleKind::FolderRequiresPatch =>
            {
                if prefix.is_none()
                {
                    return Err(format!("hazard rule `{id}` kind `{}` requires `prefix`", kind.id()));
                }
                if marker_files.is_empty() && marker_dirs.is_empty()
                {
                    return Err(format!(
                        "hazard rule `{id}` kind `{}` requires `marker_files` or `marker_dirs`",
                        kind.id()
                    ));
                }
            }
        }
        rules.push(HazardRuleSpec {
            id,
            kind,
            message,
            path,
            prefix,
            suffix,
            loaders,
            when_loaders_present,
            folders,
            marker_files,
            marker_dirs,
        });
    }
    return Ok(HazardsSpec { rules });
}

fn parse_relative_folders(
    table: &toml::Table,
    key: &str,
    path: &Path,
) -> Result<Vec<String>, String>
{
    let mut folders = Vec::new();
    for folder in optional_string_list(table, key)?
    {
        let trimmed = folder.trim_matches('/');
        if trimmed.is_empty()
            || trimmed.split('/').any(|part| part.is_empty() || part == ".." || part == ".")
        {
            return Err(format!(
                "{} field `{key}` folder `{folder}` must be a relative folder",
                path.display()
            ));
        }
        folders.push(trimmed.to_string());
    }
    Ok(folders)
}

fn parse_game_metadata_spec(path: &Path) -> Result<GameMetadataSpec, String>
{
    let root = parse_toml_table(path)?;
    let mut spec = GameMetadataSpec::default();
    if let Some(game) = root.get("game")
    {
        let Some(table) = game.as_table() else
        {
            return Err(format!("{} field `game` must be a table", path.display()));
        };
        if let Some(name) = table.get("name")
        {
            let Some(text) = name.as_str() else
            {
                return Err(format!("{} field `game.name` must be a string", path.display()));
            };
            let trimmed = text.trim();
            if trimmed.is_empty()
            {
                return Err(format!("{} field `game.name` must not be empty", path.display()));
            }
            spec.name = Some(trimmed.to_string());
        }
        // domain-vocabulary: allow: package policy schema field name
        if let Some(runtime) = table.get("modloader_runtime")
        {
            let Some(value) = runtime.as_bool() else
            {
                return Err(format!(
                    // domain-vocabulary: allow: package policy schema field name
                    "{} field `game.modloader_runtime` must be a boolean",
                    path.display()
                ));
            };
            spec.modloader_runtime = Some(value);
        }
    }
    if let Some(integrations) = root.get("integrations")
    {
        let Some(table) = integrations.as_table() else
        {
            return Err(format!("{} field `integrations` must be a table", path.display()));
        };
        for (key, field) in [("nexus", &mut spec.nexus), ("vortex", &mut spec.vortex)]
        {
            let Some(value) = table.get(key) else
            {
                continue;
            };
            let Some(text) = value.as_str() else
            {
                return Err(format!("{} field `integrations.{key}` must be a string", path.display()));
            };
            let trimmed = text.trim();
            if trimmed.is_empty()
                || trimmed.len() > 64
                || !trimmed
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
            {
                return Err(format!(
                    "{} integration `{key}` value `{text}` must be a short identifier",
                    path.display()
                ));
            }
            *field = Some(trimmed.to_string());
        }
        for alias in optional_string_list(table, "vortex_aliases")?
        {
            let trimmed = alias.trim();
            if trimmed.is_empty()
                || trimmed.len() > 64
                || !trimmed
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
            {
                return Err(format!(
                    "{} integration `vortex_aliases` entry `{alias}` must be a short identifier",
                    path.display()
                ));
            }
            if !spec.vortex_aliases.iter().any(|known| return known.eq_ignore_ascii_case(trimmed))
            {
                spec.vortex_aliases.push(trimmed.to_string());
            }
        }
    }
    if let Some(online) = root.get("online")
    {
        let Some(table) = online.as_table() else
        {
            return Err(format!("{} field `online` must be a table", path.display()));
        };
        if let Some(services) = table.get("services")
        {
            let Some(value) = services.as_bool() else
            {
                return Err(format!(
                    "{} field `online.services` must be a boolean",
                    path.display()
                ));
            };
            spec.online_services = Some(value);
        }
        for argument in optional_string_list(table, "offline_launch_args")?
        {
            let trimmed = argument.trim();
            if trimmed.is_empty()
            {
                return Err(format!(
                    "{} field `online.offline_launch_args` has an empty argument",
                    path.display()
                ));
            }
            spec.offline_launch_args.push(trimmed.to_string());
        }
    }
    if let Some(ui) = root.get("ui")
    {
        let Some(table) = ui.as_table() else
        {
            return Err(format!("{} field `ui` must be a table", path.display()));
        };
        if let Some(scaffold) = table.get("openiv_scaffold")
        {
            let Some(value) = scaffold.as_bool() else
            {
                return Err(format!(
                    "{} field `ui.openiv_scaffold` must be a boolean",
                    path.display()
                ));
            };
            spec.openiv_scaffold = Some(value);
        }
        if let Some(target) = table.get("openiv_target")
        {
            let Some(text) = target.as_str() else
            {
                return Err(format!(
                    "{} field `ui.openiv_target` must be a string",
                    path.display()
                ));
            };
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.chars().any(char::is_control)
            {
                return Err(format!(
                    "{} field `ui.openiv_target` must be a non-empty single line",
                    path.display()
                ));
            }
            spec.openiv_target = Some(trimmed.to_string());
        }
        if let Some(game_name) = table.get("openiv_game_name")
        {
            let Some(text) = game_name.as_str() else
            {
                return Err(format!(
                    "{} field `ui.openiv_game_name` must be a string",
                    path.display()
                ));
            };
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.chars().any(char::is_control)
            {
                return Err(format!(
                    "{} field `ui.openiv_game_name` must be a non-empty single line",
                    path.display()
                ));
            }
            spec.openiv_game_name = Some(trimmed.to_string());
        }
        for extension in optional_string_list(table, "openiv_extensions")?
        {
            let lower = extension.trim().trim_start_matches('.').to_ascii_lowercase();
            if lower.is_empty()
                || !lower
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
            {
                return Err(format!(
                    "{} field `ui.openiv_extensions` entry `{extension}` is not a file extension",
                    path.display()
                ));
            }
            if !spec.openiv_extensions.contains(&lower)
            {
                spec.openiv_extensions.push(lower);
            }
        }
        for rule in optional_string_list(table, "placement_rules")?
        {
            let trimmed = rule.trim();
            if trimmed.is_empty()
            {
                return Err(format!(
                    "{} field `ui.placement_rules` has an empty rule",
                    path.display()
                ));
            }
            spec.placement_rules.push(trimmed.to_string());
        }
        if let Some(profile) = table.get("doctor_profile")
        {
            let Some(text) = profile.as_str() else
            {
                return Err(format!(
                    "{} field `ui.doctor_profile` must be a string",
                    path.display()
                ));
            };
            let trimmed = text.trim();
            let selected = DoctorProfile::parse(trimmed)
                .map_err(|reason| format!("{} field `ui.doctor_profile`: {reason}", path.display()))?;
            spec.doctor_profile = Some(selected);
        }
    }
    if root.contains_key("strategies")
    {
        return Err(format!(
            "{} field `strategies` is not supported: declare each strategy id in the policy file that executes it (placement.toml, deployment.toml, load-order.toml, conflicts.toml, launch.toml, saves.toml, bootstrap.toml)",
            path.display()
        ));
    }
    if spec.name.is_none()
        && spec.nexus.is_none()
        && spec.vortex.is_none()
        && spec.online_services.is_none()
        && spec.offline_launch_args.is_empty()
        && spec.modloader_runtime.is_none()
        && spec.placement_rules.is_empty()
        && spec.openiv_scaffold.is_none()
        && spec.openiv_target.is_none()
        && spec.openiv_game_name.is_none()
        && spec.openiv_extensions.is_empty()
        && spec.doctor_profile.is_none()
    {
        return Err(format!(
            "{} declares no game metadata, integrations, runtime or online policy",
            path.display()
        ));
    }
    return Ok(spec);
}

fn parse_discovery_spec(path: &Path) -> Result<DiscoverySpec, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let toml::Value::Table(root) = parsed else
    {
        return Err(format!("{} is not a TOML table", path.display()));
    };
    let Some(table) = root.get("discovery").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [discovery] table", path.display()));
    };
    let executables = string_list(table, "executables")?;
    for executable in &executables
    {
        validate_discovery_name("executable", executable)?;
    }
    let nested_roots = optional_string_list(table, "nested_roots")?;
    for nested in &nested_roots
    {
        validate_discovery_name("nested root", nested)?;
    }
    let loaders = optional_string_list(table, "loaders")?;
    for loader in &loaders
    {
        validate_discovery_name("loader", loader)?;
    }
    if executables.is_empty() && loaders.is_empty()
    {
        return Err(
            "discovery must name at least one executable or loader".to_string(),
        );
    }
    let directories = optional_string_list(table, "directories")?;
    for directory in &directories
    {
        validate_discovery_name("directory marker", directory)?;
    }
    return Ok(DiscoverySpec {
        executables,
        nested_roots,
        loaders,
        directories,
    });
}

fn parse_placement_spec(path: &Path) -> Result<PlacementSpec, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let toml::Value::Table(root) = parsed else
    {
        return Err(format!("{} is not a TOML table", path.display()));
    };
    let Some(destinations) = root.get("destinations").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [destinations] table", path.display()));
    };
    let strategy = Some(
        parse_extensible_strategy(
            &root,
            "placement",
            &crate::game::PlacementStrategy::ALL,
            crate::game::PlacementStrategy::id,
            crate::game::PlacementStrategy::Custom,
        )?
        .unwrap_or(crate::game::PlacementStrategy::DestinationMap),
    );
    let runtime_providers = optional_string_list(&root, "runtime_providers")?;
    for provider in &runtime_providers
    {
        if provider.is_empty()
            || provider.len() > 64
            || !provider
                .chars()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        {
            return Err(format!(
                "runtime provider `{provider}` must be a lowercase identifier"
            ));
        }
    }
    let loader_destination = match root.get("loader_destination")
    {
        None => None,
        Some(value) =>
        {
            let Some(text) = value.as_str() else
            {
                return Err(format!(
                    "{} field `loader_destination` must be a string",
                    path.display()
                ));
            };
            Some(
                DestinationId::parse(text)
                    .map_err(|reason| format!("loader destination: {reason}"))?,
            )
        }
    };
    let mut apply_order = Vec::new();
    for entry in optional_string_list(&root, "apply_order")?
    {
        let id = DestinationId::parse(&entry)
            .map_err(|reason| format!("apply order destination: {reason}"))?;
        if apply_order.contains(&id)
        {
            return Err(format!("apply order lists `{entry}` twice"));
        }
        apply_order.push(id);
    }
    let mut runtime_requirements = BTreeMap::new();
    if let Some(value) = root.get("runtime_requirements")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!(
                "{} field `runtime_requirements` must be a table",
                path.display()
            ));
        };
        for (destination, requirement) in table
        {
            let destination_id = DestinationId::parse(destination)
                .map_err(|reason| format!("runtime requirement destination: {reason}"))?;
            let Some(requirement) = requirement.as_str() else
            {
                return Err(format!(
                    "runtime requirement for `{destination}` must be a string"
                ));
            };
            if requirement.is_empty()
                || requirement.len() > 64
                || !requirement
                    .chars()
                    .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
            {
                return Err(format!(
                    "runtime requirement `{requirement}` for `{destination}` must be a lowercase identifier"
                ));
            }
            runtime_requirements.insert(destination_id, requirement.to_string());
        }
    }
    let mut map = std::collections::BTreeMap::new();
    for (kind, value) in destinations
    {
        let Some(destination) = value.as_str() else
        {
            return Err(format!("destination for `{kind}` must be a string"));
        };
        let destination_id = DestinationId::parse(kind)
            .map_err(|reason| format!("destination key: {reason}"))?;
        validate_relative_destination(kind, destination)?;
        map.insert(destination_id, destination.replace('\\', "/"));
    }
    let mut preserve_source_trees = true;
    let (overlay_folders, root_aliases) = match root.get("overlay").and_then(toml::Value::as_table)
    {
        Some(overlay) =>
        {
            let folders = optional_string_list(overlay, "folders")?;
            for folder in &folders
            {
                validate_folder_name("overlay folder", folder)?;
            }
            let aliases = optional_string_list(overlay, "root_aliases")?;
            for alias in &aliases
            {
                validate_folder_name("root alias", alias)?;
            }
            if let Some(value) = overlay.get("preserve_source_trees")
            {
                let Some(enabled) = value.as_bool() else
                {
                    return Err("field `overlay.preserve_source_trees` must be a boolean".to_string());
                };
                preserve_source_trees = enabled;
            }
            (folders, aliases)
        }
        None => (Vec::new(), Vec::new()),
    };
    let mut root_phrases = optional_string_list(&root, "root_phrases")?;
    for phrase in &mut root_phrases
    {
        let trimmed = phrase.trim().to_ascii_lowercase();
        if trimmed.is_empty()
        {
            return Err("root phrase must not be empty".to_string());
        }
        *phrase = trimmed;
    }
    let mut readme_archive_targets = optional_string_list(&root, "readme_archive_targets")?;
    let keep_unknown_folders = match root.get("keep_unknown_folders")
    {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or_else(|| "field `keep_unknown_folders` must be a boolean".to_string())?,
    };
    let game_directories = optional_string_list(&root, "game_directories")?;
    for folder in &game_directories
    {
        validate_folder_name("game directory", folder)?;
    }
    let readme_asset_folders = optional_string_list(&root, "readme_asset_folders")?;
    for folder in &readme_asset_folders
    {
        validate_folder_name("readme asset folder", folder)?;
    }
    let mut readme_targets = std::collections::BTreeMap::new();
    if let Some(value) = root.get("readme_targets")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `readme_targets` must be a table", path.display()));
        };
        for (key, value) in table
        {
            let Some(target) = value.as_str() else
            {
                return Err(format!("readme target `{key}` must be a string"));
            };
            let key = DestinationId::parse(key)
                .map_err(|reason| format!("readme target key: {reason}"))?;
            validate_relative_destination("readme target", target)?;
            readme_targets.insert(key, target.replace('\\', "/"));
        }
    }
    for key in &mut readme_archive_targets
    {
        let normalized = key.to_ascii_lowercase();
        let Ok(id) = DestinationId::parse(&normalized) else
        {
            return Err(format!("readme archive target `{key}` is not a valid target key"));
        };
        if !readme_targets.contains_key(&id)
        {
            return Err(format!(
                "readme archive target `{key}` must name a declared readme target"
            ));
        }
        *key = normalized;
    }
    let mut destination_aliases = BTreeMap::new();
    if let Some(value) = root.get("aliases")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `aliases` must be a table", path.display()));
        };
        for (alias, target) in table
        {
            let normalized = alias.trim().to_ascii_lowercase().replace('\\', "/");
            if normalized.is_empty()
            {
                return Err(format!("{} destination alias must not be empty", path.display()));
            }
            let Some(target) = target.as_str() else
            {
                return Err(format!(
                    "destination alias `{alias}` must name a destination string"
                ));
            };
            let target = DestinationId::parse(target.trim())
                .map_err(|reason| format!("destination alias `{alias}`: {reason}"))?;
            if destination_aliases.contains_key(&normalized)
            {
                return Err(format!(
                    "{} destination alias `{normalized}` is declared more than once",
                    path.display()
                ));
            }
            destination_aliases.insert(normalized, target);
        }
    }
    let mut readme_target_roles = BTreeMap::new();
    if let Some(value) = root.get("readme_roles")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!(
                "{} field `readme_roles` must be a table",
                path.display()
            ));
        };
        for (role, key) in table
        {
            let role = role.trim().to_ascii_lowercase();
            if role.is_empty()
            {
                return Err(format!("{} readme role must not be empty", path.display()));
            }
            let Some(key) = key.as_str() else
            {
                return Err(format!(
                    "readme role `{role}` must name a readme target key"
                ));
            };
            let key = DestinationId::parse(key.trim()).map_err(|reason| {
                return format!("readme role `{role}`: {reason}");
            })?;
            if !readme_targets.contains_key(&key)
            {
                return Err(format!(
                    "readme role `{role}` target `{key}` must name a declared readme target"
                ));
            }
            if readme_target_roles.contains_key(&role)
            {
                return Err(format!(
                    "{} readme role `{role}` is declared more than once",
                    path.display()
                ));
            }
            readme_target_roles.insert(role, key);
        }
    }
    return Ok(PlacementSpec {
        strategy,
        destinations: map,
        overlay_folders,
        root_aliases,
        root_phrases,
        game_directories,
        readme_asset_folders,
        readme_targets,
        readme_archive_targets,
        keep_unknown_folders,
        preserve_source_trees,
        runtime_providers,
        runtime_requirements,
        loader_destination,
        apply_order,
        destination_aliases,
        readme_target_roles,
    });
}

pub(crate) fn validate_folder_name(kind: &str, name: &str) -> Result<(), String>
{
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
    {
        return Err(format!("{kind} `{name}` must be one folder name"));
    }
    return Ok(());
}

/// A placement destination is a relative folder under the game root: it may be
/// empty or `.` for the root itself, but never absolute or containing `..`.
pub(crate) fn validate_relative_destination(kind: &str, destination: &str) -> Result<(), String>
{
    let normalized = destination.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains(':')
    {
        return Err(format!(
            "destination `{destination}` for `{kind}` must be relative to the game root"
        ));
    }
    for segment in normalized.split('/')
    {
        if segment == ".."
        {
            return Err(format!(
                "destination `{destination}` for `{kind}` must stay inside the game root"
            ));
        }
    }
    return Ok(());
}

fn parse_saves_spec(path: &Path) -> Result<SaveSpec, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let toml::Value::Table(root) = parsed else
    {
        return Err(format!("{} is not a TOML table", path.display()));
    };
    let Some(table) = root.get("saves").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [saves] table", path.display()));
    };
    let strategy = Some(
        parse_extensible_strategy(
            table,
            "saves",
            &crate::game::SaveStrategy::ALL,
            crate::game::SaveStrategy::id,
            crate::game::SaveStrategy::Custom,
        )?
        .unwrap_or(crate::game::SaveStrategy::RuleScan),
    );
    let documents_folders = if table.contains_key("documents_folders")
    {
        parse_folder_list(table, "documents_folders")?
    }
    else
    {
        Vec::new()
    };
    let mut variant_documents_folders = Vec::new();
    let mut variant_owners: BTreeSet<String> = BTreeSet::new();
    if let Some(entries) = table.get("variant")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err("field `variant` must be an array of tables".to_string());
        };
        for entry in entries
        {
            let Some(entry) = entry.as_table() else
            {
                return Err("saves.variant entries must be tables".to_string());
            };
            let variant = required_text(entry, "variant")?.to_string();
            let normalized = variant.to_ascii_lowercase();
            if !variant_owners.insert(normalized)
            {
                return Err(format!("saves variant `{variant}` is declared more than once"));
            }
            let folders = parse_folder_list(entry, "folders")?;
            variant_documents_folders.push((variant, folders));
        }
    }
    let local_app_data_folder = if table.contains_key("local_app_data_folder")
    {
        Some(parse_folder_segments(
            "local_app_data_folder",
            table.get("local_app_data_folder"),
        )?)
    }
    else
    {
        None
    };
    let steam_app_id = if table.contains_key("steam_app_id")
    {
        let Some(value) = table.get("steam_app_id").and_then(toml::Value::as_str) else
        {
            return Err("field `steam_app_id` must be a string".to_string());
        };
        if value.is_empty() || !value.chars().all(|character| character.is_ascii_digit())
        {
            return Err(format!("steam_app_id `{value}` is not a number"));
        }
        Some(value.to_string())
    }
    else
    {
        None
    };
    let suffixes = optional_string_list(table, "suffixes")?;
    for suffix in &suffixes
    {
        if !suffix.starts_with('.') || suffix.len() < 2 || suffix.contains('/') || suffix.contains('\\')
        {
            return Err(format!("save suffix `{suffix}` must be a file extension like `.sv7`"));
        }
    }
    let digit_prefixes = optional_string_list(table, "digit_prefixes")?;
    for prefix in &digit_prefixes
    {
        if prefix.is_empty()
            || !prefix
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
        {
            return Err(format!("save digit prefix `{prefix}` must be letters, digits, `_` or `-`"));
        }
    }
    let digit_prefix_suffixes = parse_string_pairs(table, "digit_prefix_suffixes")?;
    for (prefix, suffix) in &digit_prefix_suffixes
    {
        if prefix.is_empty()
            || !prefix
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
        {
            return Err(format!("save digit prefix `{prefix}` must be letters, digits, `_` or `-`"));
        }
        if !suffix.starts_with('.') || suffix.len() < 2
        {
            return Err(format!("save digit suffix `{suffix}` must be a file extension like `.b`"));
        }
    }
    let snapshot_extra_files = optional_string_list(table, "snapshot_extra_files")?;
    for file in &snapshot_extra_files
    {
        validate_discovery_name("snapshot file", file)?;
    }
    let snapshot_extra_patterns = optional_string_list(table, "snapshot_extra_patterns")?;
    for pattern in &snapshot_extra_patterns
    {
        if pattern.is_empty()
            || pattern.contains('/')
            || pattern.contains('\\')
            || pattern.contains(':')
            || pattern.contains("..")
            || pattern.matches('*').count() > 1
        {
            return Err(format!(
                "snapshot pattern `{pattern}` must be one file name with at most one `*`"
            ));
        }
    }
    let snapshot_directories = optional_string_list(table, "snapshot_directories")?;
    for directory in &snapshot_directories
    {
        validate_discovery_name("snapshot directory", directory)?;
    }
    let snapshot_exclude_files = optional_string_list(table, "snapshot_exclude_files")?;
    for file in &snapshot_exclude_files
    {
        validate_discovery_name("snapshot exclude file", file)?;
    }
    let snapshot_exclude_patterns = optional_string_list(table, "snapshot_exclude_patterns")?;
    for pattern in &snapshot_exclude_patterns
    {
        if pattern.is_empty()
            || pattern.contains('/')
            || pattern.contains('\\')
            || pattern.contains(':')
            || pattern.contains("..")
            || pattern.matches('*').count() > 1
        {
            return Err(format!(
                "snapshot exclude pattern `{pattern}` must be one file name with at most one `*`"
            ));
        }
    }
    let game_tree_user_data_folders = optional_string_list(table, "game_tree_user_data_folders")?;
    for folder in &game_tree_user_data_folders
    {
        let segments: Vec<&str> = folder.split('/').collect();
        if folder.is_empty()
            || folder.contains('\\')
            || folder.contains(':')
            || segments
                .iter()
                .any(|segment| segment.is_empty() || *segment == "." || *segment == "..")
        {
            return Err(format!(
                "game-tree user data folder `{folder}` must be a relative folder inside the game tree"
            ));
        }
    }
    if suffixes.is_empty()
        && digit_prefixes.is_empty()
        && digit_prefix_suffixes.is_empty()
        && snapshot_extra_files.is_empty()
        && snapshot_extra_patterns.is_empty()
        && snapshot_directories.is_empty()
        && documents_folders.is_empty()
        && variant_documents_folders.is_empty()
        && local_app_data_folder.is_none()
        && steam_app_id.is_none()
        && game_tree_user_data_folders.is_empty()
    {
        return Err(
            "saves capability must declare save locations, save name rules or snapshot inclusions"
                .to_string(),
        );
    }
    let recursive = table
        .get("recursive")
        .map_or(Ok(true), |value| {
            value
                .as_bool()
                .ok_or_else(|| "field `recursive` must be a boolean".to_string())
        })?;
    return Ok(SaveSpec {
        strategy,
        documents_folders,
        variant_documents_folders,
        local_app_data_folder,
        steam_app_id,
        suffixes: suffixes.into_iter().map(|suffix| suffix.to_ascii_lowercase()).collect(),
        digit_prefixes: digit_prefixes.into_iter().map(|prefix| prefix.to_ascii_lowercase()).collect(),
        digit_prefix_suffixes: digit_prefix_suffixes
            .into_iter()
            .map(|(prefix, suffix)| (prefix.to_ascii_lowercase(), suffix.to_ascii_lowercase()))
            .collect(),
        snapshot_extra_files,
        snapshot_extra_patterns: snapshot_extra_patterns
            .into_iter()
            .map(|pattern| pattern.to_ascii_lowercase())
            .collect(),
        snapshot_directories: snapshot_directories
            .into_iter()
            .map(|directory| directory.to_ascii_lowercase())
            .collect(),
        snapshot_exclude_files: snapshot_exclude_files
            .into_iter()
            .map(|file| file.to_ascii_lowercase())
            .collect(),
        snapshot_exclude_patterns: snapshot_exclude_patterns
            .into_iter()
            .map(|pattern| pattern.to_ascii_lowercase())
            .collect(),
        game_tree_user_data_folders,
        recursive,
    });
}

fn parse_string_pairs(table: &toml::Table, key: &str) -> Result<Vec<(String, String)>, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(Vec::new());
    };
    let Some(items) = value.as_array() else
    {
        return Err(format!("field `{key}` must be an array of string pairs"));
    };
    let mut pairs = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(pair) = item.as_array() else
        {
            return Err(format!("field `{key}` must be an array of string pairs"));
        };
        let [first, second] = pair.as_slice() else
        {
            return Err(format!("field `{key}` entries must have exactly two strings"));
        };
        let (Some(first), Some(second)) = (first.as_str(), second.as_str()) else
        {
            return Err(format!("field `{key}` entries must be strings"));
        };
        pairs.push((first.to_string(), second.to_string()));
    }
    return Ok(pairs);
}

fn parse_folder_list(table: &toml::Table, key: &str) -> Result<Vec<Vec<String>>, String>
{
    let Some(items) = table.get(key).and_then(toml::Value::as_array) else
    {
        return Err(format!("field `{key}` must be an array of folder paths"));
    };
    let mut folders = Vec::with_capacity(items.len());
    for item in items
    {
        folders.push(parse_folder_segments(key, Some(item))?);
    }
    return Ok(folders);
}

fn parse_folder_segments(key: &str, value: Option<&toml::Value>) -> Result<Vec<String>, String>
{
    let Some(items) = value.and_then(toml::Value::as_array) else
    {
        return Err(format!("field `{key}` must be an array of folder names"));
    };
    if items.is_empty()
    {
        return Err(format!("field `{key}` must name at least one folder"));
    }
    let mut segments = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(segment) = item.as_str() else
        {
            return Err(format!("field `{key}` must be an array of folder names"));
        };
        if segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.contains('/')
            || segment.contains('\\')
            || segment.contains(':')
        {
            return Err(format!("folder name `{segment}` in `{key}` must be one path segment"));
        }
        segments.push(segment.to_string());
    }
    return Ok(segments);
}

fn parse_components_spec(path: &Path) -> Result<ComponentsSpec, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let toml::Value::Table(root) = parsed else
    {
        return Err(format!("{} is not a TOML table", path.display()));
    };
    let Some(entries) = root.get("component").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[component]] entries", path.display()));
    };
    let mut rules = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut role_owners: BTreeMap<String, ComponentId> = BTreeMap::new();
    let mut pattern_owners: BTreeMap<(&'static str, String), ComponentId> = BTreeMap::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a component that is not a table", path.display()));
        };
        let id = ComponentId::parse(required_text(table, "id")?)?;
        if !seen.insert(id.as_str().to_string())
        {
            return Err(format!("component `{id}` is declared twice"));
        }
        let read_patterns = |key: &str| -> Result<Vec<String>, String> {
            let mut values = Vec::new();
            for value in optional_string_list(table, key)?
            {
                let trimmed = value.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!("component `{id}` field `{key}` has an empty pattern"));
                }
                values.push(trimmed);
            }
            return Ok(values);
        };
        let contains = read_patterns("contains")?;
        let prefixes = read_patterns("prefixes")?;
        let suffixes = read_patterns("suffixes")?;
        let role = match table.get("role")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("component `{id}` field `role` must be a string"));
                };
                let trimmed = text.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                    || trimmed.len() > 64
                    || !trimmed
                        .chars()
                        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
                {
                    return Err(format!(
                        "component `{id}` field `role` value `{text}` must be a lowercase identifier"
                    ));
                }
                Some(trimmed)
            }
        };
        if let Some(role_name) = role.as_deref()
        {
            if let Some(other) = role_owners.get(role_name)
            {
                return Err(format!(
                    "component role `{role_name}` is declared by both `{other}` and `{id}`"
                ));
            }
            role_owners.insert(role_name.to_string(), id.clone());
        }
        if contains.is_empty() && prefixes.is_empty() && suffixes.is_empty() && role.is_none()
        {
            return Err(format!("component `{id}` has no matching rule"));
        }
        let strategy = match table.get("strategy")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("component `{id}` field `strategy` must be a string"));
                };
                let destination = DestinationId::parse(text)
                    .map_err(|reason| format!("component `{id}` strategy: {reason}"))?;
                let label = match table.get("label")
                {
                    None => destination.as_str().to_string(),
                    Some(label) =>
                    {
                        let Some(label) = label.as_str() else
                        {
                            return Err(format!(
                                "component `{id}` field `label` must be a string"
                            ));
                        };
                        let trimmed = label.trim();
                        if trimmed.is_empty() || trimmed.chars().any(char::is_control)
                        {
                            return Err(format!(
                                "component `{id}` field `label` must be a non-empty single line"
                            ));
                        }
                        trimmed.to_string()
                    }
                };
                Some(TargetStrategy::component(destination, label))
            }
        };
        let route = match table.get("route")
        {
            None => strategy.is_some(),
            Some(value) =>
            {
                let Some(enabled) = value.as_bool() else
                {
                    return Err(format!("component `{id}` field `route` must be a boolean"));
                };
                enabled
            }
        };
        if route && strategy.is_none()
        {
            return Err(format!(
                "component `{id}` declares `route = true` without a `strategy`"
            ));
        }
        let top_root = match table.get("source_root").and_then(toml::Value::as_str)
        {
            None | Some("parent") => false,
            Some("top") => true,
            Some(other) =>
            {
                return Err(format!(
                    "component `{id}` field `source_root` must be `parent` or `top`, got `{other}`"
                ));
            }
        };
        let root_only = match table.get("root_only")
        {
            None => false,
            Some(value) =>
            {
                let Some(enabled) = value.as_bool() else
                {
                    return Err(format!("component `{id}` field `root_only` must be a boolean"));
                };
                enabled
            }
        };
        let note = match table.get("note")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("component `{id}` field `note` must be a string"));
                };
                Some(text.to_string())
            }
        };
        let rule = PackageComponentRule {
            id,
            contains,
            prefixes,
            suffixes,
            strategy,
            route,
            top_root,
            root_only,
            role,
            note,
        };
        for (descriptor, value) in component_rule_patterns(&rule)
        {
            if let Some(other) = pattern_owners.insert((descriptor, value.clone()), rule.id.clone())
            {
                return Err(format!(
                    "component {descriptor} `{value}` is claimed by both `{other}` and `{}`",
                    rule.id
                ));
            }
        }
        rules.push(rule);
    }
    if rules.is_empty()
    {
        return Err(format!("{} declares no components", path.display()));
    }
    return Ok(ComponentsSpec { rules });
}

fn parse_context_rules_spec(path: &Path) -> Result<ContextRulesSpec, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let toml::Value::Table(root) = parsed else
    {
        return Err(format!("{} is not a TOML table", path.display()));
    };
    let Some(entries) = root.get("rule").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[rule]] entries", path.display()));
    };
    let mut rules = Vec::with_capacity(entries.len());
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a rule that is not a table", path.display()));
        };
        let aliases: Vec<String> = optional_string_list(table, "aliases")?
            .into_iter()
            .map(|alias| alias.trim().to_ascii_lowercase())
            .filter(|alias| !alias.is_empty())
            .collect();
        if aliases.is_empty()
        {
            return Err(format!("{} context rule must declare aliases", path.display()));
        }
        let hint = required_text(table, "hint")?.trim().to_string();
        if hint.is_empty()
        {
            return Err(format!("{} context rule hint must not be empty", path.display()));
        }
        rules.push(ContextRuleSpec { aliases, hint });
    }
    if rules.is_empty()
    {
        return Err(format!("{} declares no context rules", path.display()));
    }
    return Ok(ContextRulesSpec { rules });
}

fn parse_dependencies_spec(path: &Path) -> Result<DependenciesSpec, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let toml::Value::Table(root) = parsed else
    {
        return Err(format!("{} is not a TOML table", path.display()));
    };
    let Some(entries) = root.get("dependency").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[dependency]] entries", path.display()));
    };
    let mut dependencies = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a dependency that is not a table", path.display()));
        };
        let id = required_text(table, "id")?.trim().to_string();
        if id.is_empty() || id.len() > 64 || !id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
        {
            return Err(format!("{} dependency id `{id}` is not a safe id", path.display()));
        }
        if !seen.insert(id.clone())
        {
            return Err(format!("dependency `{id}` is declared twice"));
        }
        let name = required_text(table, "name")?.trim().to_string();
        if name.is_empty()
        {
            return Err(format!("dependency `{id}` name must not be empty"));
        }
        let files = optional_string_list(table, "files")?;
        let folders = optional_string_list(table, "folders")?;
        if files.is_empty() && folders.is_empty()
        {
            return Err(format!("dependency `{id}` must declare files or folders"));
        }
        let optional = match table.get("optional")
        {
            None => false,
            Some(value) =>
            {
                let Some(flag) = value.as_bool() else
                {
                    return Err(format!("dependency `{id}` field `optional` must be a boolean"));
                };
                flag
            }
        };
        let required_by = optional_string_list(table, "required_by")?;
        let notes = match table.get("notes")
        {
            None => String::new(),
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("dependency `{id}` field `notes` must be a string"));
                };
                text.to_string()
            }
        };
        dependencies.push(DependencySpec {
            id,
            name,
            files,
            folders,
            optional,
            required_by,
            notes,
        });
    }
    if dependencies.is_empty()
    {
        return Err(format!("{} declares no dependencies", path.display()));
    }
    return Ok(DependenciesSpec { dependencies });
}

fn parse_infrastructure_spec(path: &Path) -> Result<InfrastructureSpec, String>
{
    let root = parse_toml_table(path)?;
    let mut checks = Vec::new();
    if let Some(entries) = root.get("check")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `check` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(table) = entry.as_table() else
            {
                return Err(format!("{} check entries must be tables", path.display()));
            };
            let label = required_text(table, "label")?.trim().to_string();
            let item_path = required_text(table, "path")?.trim().to_string();
            if label.is_empty() || item_path.is_empty()
            {
                return Err(format!("{} check label and path must not be empty", path.display()));
            }
            validate_relative_destination("infrastructure check", &item_path)?;
            let missing_severity = match table.get("missing_severity")
            {
                None => None,
                Some(value) =>
                {
                    let Some(severity) = value.as_str() else
                    {
                        return Err(format!("{} check `{label}` missing_severity must be a string", path.display()));
                    };
                    let Some(selected) = Severity::from_id(severity.trim()) else
                    {
                        return Err(format!(
                            "{} check `{label}` missing_severity `{severity}` must be error, warning or info",
                            path.display()
                        ));
                    };
                    Some(selected)
                }
            };
            checks.push(InfrastructureCheckSpec {
                label,
                path: item_path,
                missing_severity,
            });
        }
    }
    let loader = if let Some(value) = root.get("loader")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `loader` must be a table", path.display()));
        };
        let label = required_text(table, "label")?.trim().to_string();
        let default_path = required_text(table, "default")?.trim().to_string();
        let markers = optional_string_list(table, "markers")?;
        let provider_files = optional_string_list(table, "provider_files")?;
        let requirement = required_text(table, "requirement")?.trim().to_string();
        let search_folders = optional_string_list(table, "search_folders")?;
        let missing_title = table
            .get("missing_title")
            .and_then(toml::Value::as_str)
            .map(|title| title.trim().to_string())
            .filter(|title| !title.is_empty());
        if label.is_empty()
            || default_path.is_empty()
            || markers.is_empty()
            || requirement.is_empty()
            || search_folders.is_empty()
        {
            return Err(format!(
                "{} loader needs label, default, markers, requirement and search_folders",
                path.display()
            ));
        }
        Some(InfrastructureLoaderSpec {
            label,
            default_path,
            markers,
            provider_files,
            requirement,
            search_folders,
            missing_title,
        })
    }
    else
    {
        None
    };
    let mut runtimes = Vec::new();
    let mut runtime_kind_owners: BTreeMap<&str, String> = BTreeMap::new();
    if let Some(entries) = root.get("runtime")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err(format!("{} field `runtime` must be an array of tables", path.display()));
        };
        for entry in entries
        {
            let Some(table) = entry.as_table() else
            {
                return Err(format!("{} runtime entries must be tables", path.display()));
            };
            let name = required_text(table, "name")?.trim().to_string();
            let asi = required_text(table, "asi")?.trim().to_string();
            let folder = required_text(table, "folder")?.trim().to_string();
            let kind_text = required_text(table, "kind")?.trim();
            let Some(kind) = RuntimeKind::from_id(kind_text) else
            {
                return Err(format!(
                    // domain-vocabulary: allow: package policy schema field name
                    "{} runtime needs name, asi, folder and kind modloader|cleo",
                    path.display()
                ));
            };
            if name.is_empty() || asi.is_empty() || folder.is_empty()
            {
                return Err(format!(
                    // domain-vocabulary: allow: package policy schema field name
                    "{} runtime needs name, asi, folder and kind modloader|cleo",
                    path.display()
                ));
            }
            if let Some(other) = runtime_kind_owners.insert(kind.id(), name.clone())
            {
                return Err(format!(
                    "{} declares runtime kind `{}` more than once (`{other}` and `{name}`)",
                    path.display(),
                    kind.id()
                ));
            }
            let optional_rel = |key: &str| -> Result<Option<String>, String> {
                let Some(value) = table.get(key) else
                {
                    return Ok(None);
                };
                let Some(text) = value.as_str() else
                {
                    return Err(format!(
                        "{} runtime `{name}` field `{key}` must be a string",
                        path.display()
                    ));
                };
                let trimmed = text.trim();
                if trimmed.is_empty()
                {
                    return Err(format!(
                        "{} runtime `{name}` field `{key}` must not be empty",
                        path.display()
                    ));
                }
                validate_relative_destination(&format!("runtime {name} {key}"), trimmed)?;
                return Ok(Some(trimmed.to_string()));
            };
            let plugins_folder = optional_rel("plugins_folder")?;
            let modules_folder = optional_rel("modules_folder")?;
            if kind == RuntimeKind::Cleo && (plugins_folder.is_none() || modules_folder.is_none())
            {
                return Err(format!(
                    // domain-vocabulary: allow: package policy schema field name
                    "{} CLEO runtime `{name}` needs plugins_folder and modules_folder",
                    path.display()
                ));
            }
            let mut cleo5_markers = Vec::new();
            // domain-vocabulary: allow: package policy schema field name
            for marker in optional_string_list(table, "cleo5_markers")?
            {
                let trimmed = marker.trim();
                if trimmed.is_empty()
                {
                    return Err(format!(
                        // domain-vocabulary: allow: package policy schema field name
                        "{} runtime `{name}` cleo5_markers has an empty marker",
                        path.display()
                    ));
                }
                validate_relative_destination(&format!("runtime {name} marker"), trimmed)?;
                cleo5_markers.push(trimmed.to_string());
            }
            // domain-vocabulary: allow: package policy schema field name
            let cleo5_plugin_prefix = optional_rel("cleo5_plugin_prefix")?;
            // domain-vocabulary: allow: package policy schema field name
            let cleo5_plugin_extension = optional_rel("cleo5_plugin_extension")?;
            if cleo5_plugin_prefix.is_some() != cleo5_plugin_extension.is_some()
            {
                return Err(format!(
                    // domain-vocabulary: allow: package policy schema field name
                    "{} runtime `{name}` needs both cleo5_plugin_prefix and cleo5_plugin_extension",
                    path.display()
                ));
            }
            let mut blacklisted_plugins = Vec::new();
            for plugin in optional_string_list(table, "blacklisted_plugins")?
            {
                let lower = plugin.trim().to_ascii_lowercase();
                if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                {
                    return Err(format!(
                        "{} runtime `{name}` blacklisted_plugins entry `{plugin}` must be a file name",
                        path.display()
                    ));
                }
                if !blacklisted_plugins.contains(&lower)
                {
                    blacklisted_plugins.push(lower);
                }
            }
            let config_file = optional_rel("config_file")?;
            let opcode_database = optional_rel("opcode_database")?;
            let text_folder = optional_rel("text_folder")?;
            let saves_folder = optional_rel("saves_folder")?;
            let log_file = optional_rel("log_file")?;
            let mut infrastructure_files = Vec::new();
            for file in optional_string_list(table, "infrastructure_files")?
            {
                let lower = file.trim().to_ascii_lowercase();
                if lower.is_empty() || lower.contains('/') || lower.contains('\\')
                {
                    return Err(format!(
                        "{} runtime `{name}` infrastructure_files entry `{file}` must be a file name",
                        path.display()
                    ));
                }
                if !infrastructure_files.contains(&lower)
                {
                    infrastructure_files.push(lower);
                }
            }
            let mut config_highlights = std::collections::BTreeMap::new();
            if let Some(value) = table.get("config_highlights")
            {
                let Some(map) = value.as_table() else
                {
                    return Err(format!(
                        "{} runtime `{name}` field `config_highlights` must be a table",
                        path.display()
                    ));
                };
                for (key, value) in map
                {
                    let Some(note) = value.as_str() else
                    {
                        return Err(format!(
                            "{} runtime `{name}` config highlight `{key}` must be a string",
                            path.display()
                        ));
                    };
                    let key = key.trim();
                    let note = note.trim();
                    if key.is_empty()
                        || note.is_empty()
                        || key.chars().any(char::is_control)
                        || note.chars().any(char::is_control)
                    {
                        return Err(format!(
                            "{} runtime `{name}` config highlight `{key}` needs a key and single-line note",
                            path.display()
                        ));
                    }
                    if config_highlights.contains_key(key)
                    {
                        return Err(format!(
                            "{} runtime `{name}` config highlight `{key}` is declared more than once",
                            path.display()
                        ));
                    }
                    config_highlights.insert(key.to_string(), note.to_string());
                }
            }
            let mut script_version_labels = std::collections::BTreeMap::new();
            if let Some(value) = table.get("script_version_labels")
            {
                let Some(map) = value.as_table() else
                {
                    return Err(format!(
                        "{} runtime `{name}` field `script_version_labels` must be a table",
                        path.display()
                    ));
                };
                for (extension, value) in map
                {
                    let Some(label) = value.as_str() else
                    {
                        return Err(format!(
                            "{} runtime `{name}` script version label `{extension}` must be a string",
                            path.display()
                        ));
                    };
                    let extension = extension.trim().trim_start_matches('.').to_ascii_lowercase();
                    let label = label.trim();
                    if extension.is_empty()
                        || label.is_empty()
                        || label.chars().any(char::is_control)
                    {
                        return Err(format!(
                            "{} runtime `{name}` script version label `{extension}` needs an extension and single-line label",
                            path.display()
                        ));
                    }
                    if script_version_labels.contains_key(&extension)
                    {
                        return Err(format!(
                            "{} runtime `{name}` script version label `{extension}` is declared more than once",
                            path.display()
                        ));
                    }
                    script_version_labels.insert(extension, label.to_string());
                }
            }
            let script_version_default = match table.get("script_version_default")
            {
                None => None,
                Some(value) =>
                {
                    let Some(text) = value.as_str() else
                    {
                        return Err(format!(
                            "{} runtime `{name}` field `script_version_default` must be a string",
                            path.display()
                        ));
                    };
                    let trimmed = text.trim();
                    if trimmed.is_empty() || trimmed.chars().any(char::is_control)
                    {
                        return Err(format!(
                            "{} runtime `{name}` field `script_version_default` must be a single line",
                            path.display()
                        ));
                    }
                    Some(trimmed.to_string())
                }
            };
            let mut bundled_plugins = Vec::new();
            for plugin in optional_string_list(table, "bundled_plugins")?
            {
                let trimmed = plugin.trim();
                if trimmed.is_empty()
                    || trimmed.contains('/')
                    || trimmed.contains('\\')
                {
                    return Err(format!(
                        "{} runtime `{name}` bundled_plugins entry `{plugin}` must be a plugin name",
                        path.display()
                    ));
                }
                if !bundled_plugins
                    .iter()
                    .any(|known: &String| known.eq_ignore_ascii_case(trimmed))
                {
                    bundled_plugins.push(trimmed.to_string());
                }
            }
            runtimes.push(InfrastructureRuntimeSpec {
                name,
                asi,
                folder,
                kind,
                plugins_folder,
                modules_folder,
                cleo5_markers,
                cleo5_plugin_prefix,
                cleo5_plugin_extension,
                blacklisted_plugins,
                config_file,
                opcode_database,
                text_folder,
                saves_folder,
                bundled_plugins,
                log_file,
                infrastructure_files,
                config_highlights,
                script_version_labels,
                script_version_default,
            });
        }
    }
    let script_hooks: Vec<String> = optional_string_list(&root, "script_hooks")?
        .into_iter()
        .map(|hook| hook.trim().to_string())
        .filter(|hook| !hook.is_empty())
        .collect();
    if checks.is_empty()
        && loader.is_none()
        && runtimes.is_empty()
        && script_hooks.is_empty()
    {
        return Err(format!("{} declares no infrastructure checks", path.display()));
    }
    return Ok(InfrastructureSpec {
        checks,
        loader,
        runtimes,
        script_hooks,
    });
}

fn parse_variants_spec(path: &Path) -> Result<VariantsSpec, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let toml::Value::Table(root) = parsed else
    {
        return Err(format!("{} is not a TOML table", path.display()));
    };
    let Some(entries) = root.get("variant").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[variant]] entries", path.display()));
    };
    let mut variants = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a variant that is not a table", path.display()));
        };
        let id = required_text(table, "id")?.to_string();
        VariantId::parse(&id).map_err(|reason| format!("variant id: {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("variant `{id}` is declared twice"));
        }
        let display_name = required_text(table, "display_name")?.to_string();
        let executables = string_list(table, "executables")?;
        if executables.is_empty()
        {
            return Err(format!("variant `{id}` must name at least one executable"));
        }
        for executable in &executables
        {
            validate_discovery_name("variant executable", executable)?;
        }
        let optional_executables = optional_string_list(table, "optional_executables")?;
        for executable in &optional_executables
        {
            validate_discovery_name("variant executable", executable)?;
        }
        let episodes = optional_string_list(table, "episodes")?;
        let mut episode_markers = Vec::new();
        if let Some(entries) = table.get("episode")
        {
            let Some(entries) = entries.as_array() else
            {
                return Err(format!("variant `{id}` field `episode` must be an array"));
            };
            for entry in entries
            {
                let Some(episode) = entry.as_table() else
                {
                    return Err(format!("variant `{id}` has an episode that is not a table"));
                };
                let label = required_text(episode, "label")?.to_string();
                let folder = required_text(episode, "folder")?.to_string();
                validate_variant_path("variant episode folder", &folder)?;
                episode_markers.push(VariantEpisodeMarker { label, folder });
            }
        }
        let requires_file = optional_variant_path(table, "requires_file")?;
        let marker_file = optional_variant_path(table, "marker_file")?;
        let marker_contains = optional_variant_text(table, "marker_contains")?;
        let marker_lacks = optional_variant_text(table, "marker_lacks")?;
        if (marker_contains.is_some() || marker_lacks.is_some()) && marker_file.is_none()
        {
            return Err(format!(
                "variant `{id}` declares marker content without `marker_file`"
            ));
        }
        variants.push(VariantSpec {
            id,
            display_name,
            executables,
            optional_executables,
            episodes,
            episode_markers,
            requires_file,
            marker_file,
            marker_contains,
            marker_lacks,
        });
    }
    if variants.is_empty()
    {
        return Err(format!("{} declares no variants", path.display()));
    }
    return Ok(VariantsSpec { variants });
}

fn optional_variant_text(table: &toml::Table, key: &str) -> Result<Option<String>, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(None);
    };
    let Some(text) = value.as_str() else
    {
        return Err(format!("field `{key}` must be a string"));
    };
    let trimmed = text.trim();
    if trimmed.is_empty()
    {
        return Err(format!("field `{key}` must not be empty"));
    }
    return Ok(Some(trimmed.to_string()));
}

fn optional_variant_path(table: &toml::Table, key: &str) -> Result<Option<String>, String>
{
    let Some(value) = optional_variant_text(table, key)? else
    {
        return Ok(None);
    };
    validate_variant_path(key, &value)?;
    return Ok(Some(value));
}

fn validate_variant_path(what: &str, path: &str) -> Result<(), String>
{
    if path.is_empty()
        || path.contains('\\')
        || path.contains(':')
        || path
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Err(format!(
            "{what} `{path}` must be a relative path inside the game root"
        ));
    }
    return Ok(());
}

fn parse_bootstrap_spec(path: &Path) -> Result<BootstrapSpec, String>
{
    let root = parse_toml_table(path)?;
    let strategy = Some(
        parse_extensible_strategy(
            &root,
            "bootstrap",
            &crate::game::BootstrapStrategy::ALL,
            crate::game::BootstrapStrategy::id,
            crate::game::BootstrapStrategy::Custom,
        )?
        .unwrap_or(crate::game::BootstrapStrategy::VerificationRules),
    );
    let checks = parse_checks_table(&root, path)?;
    let executables = match root.get("executable").and_then(toml::Value::as_array)
    {
        Some(entries) =>
        {
            let mut specs = Vec::with_capacity(entries.len());
            let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            for entry in entries
            {
                let Some(table) = entry.as_table() else
                {
                    return Err(format!("{} has an executable that is not a table", path.display()));
                };
                let id = required_text(table, "id")?.to_string();
                PackageId::parse(&id).map_err(|reason| format!("executable id: {reason}"))?;
                if !seen.insert(id.clone())
                {
                    return Err(format!("executable `{id}` is declared twice"));
                }
                let label = required_text(table, "label")?.to_string();
                let relative = required_text(table, "path")?.to_string();
                validate_relative_destination("executable", &relative)?;
                if relative.trim_matches('/').is_empty() || relative.trim_matches('/') == "."
                {
                    return Err(format!("executable `{id}` path must name a file"));
                }
                let mut alternatives = Vec::new();
                for alternative in optional_string_list(table, "any_of")?
                {
                    validate_relative_destination("executable alternative", &alternative)?;
                    if alternative.trim_matches('/').is_empty()
                        || alternative.trim_matches('/') == "."
                    {
                        return Err(format!(
                            "executable `{id}` alternative path must name a file"
                        ));
                    }
                    alternatives.push(alternative.replace('\\', "/"));
                }
                let optional_bool = |key: &str| -> Result<bool, String> {
                    return match table.get(key)
                    {
                        None => Ok(false),
                        Some(value) => value.as_bool().ok_or_else(|| {
                            format!("executable `{id}` field `{key}` must be a boolean")
                        }),
                    };
                };
                let required = match table.get("required")
                {
                    None => true,
                    Some(value) => value.as_bool().ok_or_else(|| {
                        format!("executable `{id}` field `required` must be a boolean")
                    })?,
                };
                let require_laa = optional_bool("require_laa")?;
                // domain-vocabulary: allow: package policy schema field name
                let require_cleo_supported_version = optional_bool("require_cleo_supported_version")?;
                specs.push(BootstrapExecutableSpec {
                    id,
                    label,
                    path: relative.replace('\\', "/"),
                    alternatives,
                    required,
                    require_laa,
                    require_cleo_supported_version,
                });
            }
            specs
        }
        None => Vec::new(),
    };
    let large_address_aware = match root.get("large_address_aware").and_then(toml::Value::as_array)
    {
        Some(entries) =>
        {
            let mut specs = Vec::with_capacity(entries.len());
            for entry in entries
            {
                let Some(table) = entry.as_table() else
                {
                    return Err(format!("{} has a large_address_aware that is not a table", path.display()));
                };
                let id = required_text(table, "id")?.to_string();
                if id.is_empty()
                    || id.len() > 96
                    || !id
                        .chars()
                        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-' || character == '_')
                {
                    return Err(format!("large_address_aware id `{id}` is not a lowercase identifier"));
                }
                let label = required_text(table, "label")?.to_string();
                let relative = required_text(table, "path")?.to_string();
                validate_discovery_name("large-address-aware executable", &relative)?;
                let missing_detail = table
                    .get("missing_detail")
                    .and_then(toml::Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| "not large-address-aware".to_string());
                specs.push(BootstrapLaaSpec {
                    id,
                    label,
                    path: relative,
                    missing_detail,
                });
            }
            specs
        }
        None => Vec::new(),
    };
    return Ok(BootstrapSpec {
        strategy,
        executables,
        checks,
        large_address_aware,
    });
}

fn parse_toml_table(path: &Path) -> Result<toml::Table, String>
{
    let text = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    let parsed: toml::Value = toml::from_str(&text)
        .map_err(|err| format!("invalid {}: {err}", path.display()))?;
    let toml::Value::Table(root) = parsed else
    {
        return Err(format!("{} is not a TOML table", path.display()));
    };
    return Ok(root);
}

/// The strategy a capability policy file executes. The id must name a
/// strategy the host implements; the resolved value is both what execution
/// dispatches on and what `StrategySelection` reports, so an unknown id is
/// rejected at load rather than reported without effect.
fn parse_strategy_id<T: Copy>(
    table: &toml::Table,
    section: &str,
    supported: &[T],
    id_of: fn(T) -> &'static str,
) -> Result<Option<T>, String>
{
    let Some(value) = table.get("strategy") else
    {
        return Ok(None);
    };
    let Some(text) = value.as_str() else
    {
        return Err(format!("field `{section}.strategy` must be a string"));
    };
    let trimmed = text.trim();
    if let Some(strategy) = supported
        .iter()
        .copied()
        .find(|strategy| id_of(*strategy) == trimmed)
    {
        return Ok(Some(strategy));
    }
    let known: Vec<&str> = supported.iter().map(|strategy| id_of(*strategy)).collect();
    return Err(format!(
        "`{section}` strategy `{text}` is not supported (known strategies: {})",
        known.join(", ")
    ));
}

/// A strategy id that may name either a built-in strategy or a validated open
/// id a package contributes in `strategies.toml`. The package loader later
/// rejects a custom id no resolved package declares for the concern, so the
/// parser keeps the value and load-time validation owns existence.
fn parse_extensible_strategy<T: Clone>(
    table: &toml::Table,
    section: &str,
    builtin: &[T],
    id_of: fn(&T) -> &str,
    custom: fn(String) -> T,
) -> Result<Option<T>, String>
{
    let Some(value) = table.get("strategy") else
    {
        return Ok(None);
    };
    let Some(text) = value.as_str() else
    {
        return Err(format!("field `{section}.strategy` must be a string"));
    };
    let trimmed = text.trim();
    if let Some(strategy) = builtin.iter().find(|strategy| id_of(strategy) == trimmed)
    {
        return Ok(Some((*strategy).clone()));
    }
    let id = StrategyId::parse(trimmed)
        .map_err(|reason| format!("`{section}` strategy: {reason}"))?;
    return Ok(Some(custom(id.as_str().to_string())));
}

fn required_extensible_strategy<T: Clone>(
    table: &toml::Table,
    section: &str,
    builtin: &[T],
    id_of: fn(&T) -> &str,
    custom: fn(String) -> T,
) -> Result<T, String>
{
    return parse_extensible_strategy(table, section, builtin, id_of, custom)?.ok_or_else(|| {
        format!("field `{section}.strategy` is required: name the strategy this policy executes")
    });
}

fn parse_strategies_spec(path: &Path) -> Result<StrategiesSpec, String>
{
    let root = parse_toml_table(path)?;
    let Some(entries) = root.get("strategy").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[strategy]] entries", path.display()));
    };
    let mut strategies = Vec::with_capacity(entries.len());
    let mut seen: BTreeSet<(StrategyConcern, StrategyId)> = BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a strategy that is not a table", path.display()));
        };
        let id = StrategyId::parse(required_text(table, "id")?)
            .map_err(|reason| format!("strategy {reason}"))?;
        let concern_text = required_text(table, "concern")?;
        let Some(concern) = StrategyConcern::from_id(concern_text.trim()) else
        {
            let known: Vec<&str> = StrategyConcern::ALL.iter().map(|item| item.id()).collect();
            return Err(format!(
                "strategy `{id}` concern `{concern_text}` is not supported (known concerns: {})",
                known.join(", ")
            ));
        };
        if !seen.insert((concern, id.clone()))
        {
            return Err(format!(
                "strategy `{id}` for concern `{concern}` is declared twice"
            ));
        }
        let plugin_text = required_text(table, "plugin")?;
        let plugin = CodecId::parse(plugin_text.trim())
            .map_err(|reason| format!("strategy `{id}` plugin: {reason}"))?;
        strategies.push(ExternalStrategySpec {
            id,
            concern,
            plugin,
        });
    }
    return Ok(StrategiesSpec { strategies });
}

fn parse_shapes_spec(path: &Path) -> Result<ShapesSpec, String>
{
    let root = parse_toml_table(path)?;
    let content_extensions =
        optional_extension_vocabulary(&root, path, "content_extensions")?;
    let Some(entries) = root.get("shape").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[shape]] entries", path.display()));
    };
    let mut rules = Vec::with_capacity(entries.len());
    let mut seen: BTreeSet<PackageShape> = BTreeSet::new();
    let mut pattern_owners: BTreeMap<(&'static str, String), PackageShape> = BTreeMap::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a shape that is not a table", path.display()));
        };
        let id = PackageShape::parse(required_text(table, "id")?)
            .map_err(|reason| format!("shape {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("shape `{id}` is declared twice"));
        }
        let label = match table.get("label")
        {
            None => id.as_str().to_string(),
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("shape `{id}` label must be a string"));
                };
                text.trim().to_string()
            }
        };
        let rule_text = required_text(table, "rule")?.trim();
        let Some(kind) = PackageShapeRuleKind::from_id(rule_text) else
        {
            let known: Vec<&str> = PackageShapeRuleKind::ALL
                .iter()
                .map(|kind| return kind.id())
                .collect();
            return Err(format!(
                "shape `{id}` rule `{rule_text}` is not supported (known rules: {})",
                known.join(", ")
            ));
        };
        let review_required = optional_bool_flag(table, "review_required")?;
        let strips_wrapper_source = optional_bool_flag(table, "strips_wrapper_source")?;
        let role = match table.get("role")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("shape `{id}` role must be a string"));
                };
                let trimmed = text.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!("shape `{id}` role must not be empty"));
                }
                Some(trimmed)
            }
        };
        let extensions = optional_extension_vocabulary(table, path, "extensions")?;
        let installer_extensions =
            optional_extension_vocabulary(table, path, "installer_extensions")?;
        let mut folders = Vec::new();
        for folder in optional_string_list(table, "folders")?
        {
            validate_folder_name("shape folder", &folder)?;
            folders.push(folder.to_ascii_lowercase());
        }
        match kind
        {
            PackageShapeRuleKind::InstallerWithoutContent if installer_extensions.is_empty() =>
            {
                return Err(format!(
                    "shape `{id}` rule `{rule_text}` requires installer_extensions"
                ));
            }
            PackageShapeRuleKind::TopFolderRole | PackageShapeRuleKind::RootRole
                if role.is_none() =>
            {
                return Err(format!("shape `{id}` rule `{rule_text}` requires role"));
            }
            PackageShapeRuleKind::AnyExtension if extensions.is_empty() =>
            {
                return Err(format!("shape `{id}` rule `{rule_text}` requires extensions"));
            }
            PackageShapeRuleKind::TopFolderAny if folders.is_empty() =>
            {
                return Err(format!("shape `{id}` rule `{rule_text}` requires folders"));
            }
            _ =>
            {
            }
        }
        let rule = PackageShapeRule {
            id,
            label,
            kind,
            review_required,
            strips_wrapper_source,
            role,
            extensions,
            folders,
            installer_extensions,
        };
        for (descriptor, value) in shape_rule_patterns(&rule)
        {
            if let Some(other) = pattern_owners.insert((descriptor, value.clone()), rule.id.clone())
            {
                return Err(format!(
                    "shape {descriptor} `{value}` is claimed by both `{other}` and `{}`",
                    rule.id
                ));
            }
        }
        rules.push(rule);
    }
    if rules.is_empty()
    {
        return Err(format!("{} declares no shapes", path.display()));
    }
    let fallback_count = rules
        .iter()
        .filter(|rule| return rule.kind == PackageShapeRuleKind::Fallback)
        .count();
    if fallback_count > 1
    {
        return Err(format!("{} declares more than one fallback shape", path.display()));
    }
    if let Some(index) = rules
        .iter()
        .position(|rule| return rule.kind == PackageShapeRuleKind::Fallback)
        && index.saturating_add(1) != rules.len()
    {
        return Err(format!("{} fallback shape must be the last shape", path.display()));
    }
    return Ok(ShapesSpec {
        content_extensions,
        rules,
    });
}

fn component_rule_patterns(rule: &PackageComponentRule) -> Vec<(&'static str, String)>
{
    let mut patterns = Vec::new();
    for value in &rule.contains
    {
        patterns.push(("contains", value.clone()));
    }
    for value in &rule.prefixes
    {
        patterns.push(("prefix", value.clone()));
    }
    for value in &rule.suffixes
    {
        patterns.push(("suffix", value.clone()));
    }
    return patterns;
}

fn shape_rule_patterns(rule: &PackageShapeRule) -> Vec<(&'static str, String)>
{
    let mut patterns = Vec::new();
    match rule.kind
    {
        PackageShapeRuleKind::InstallerWithoutContent =>
        {
            patterns.push(("installer-without-content", "shape".to_string()));
        }
        PackageShapeRuleKind::TopFolderRole =>
        {
            if let Some(role) = &rule.role
            {
                patterns.push(("top-folder role", role.clone()));
            }
        }
        PackageShapeRuleKind::RootRole =>
        {
            if let Some(role) = &rule.role
            {
                patterns.push(("root role", role.clone()));
            }
        }
        PackageShapeRuleKind::AnyExtension =>
        {
            for extension in &rule.extensions
            {
                patterns.push(("extension", extension.clone()));
            }
        }
        PackageShapeRuleKind::TopFolderAny =>
        {
            for folder in &rule.folders
            {
                patterns.push(("folder", folder.clone()));
            }
        }
        PackageShapeRuleKind::SingleTopFolder =>
        {
            patterns.push(("single-top-folder", "shape".to_string()));
        }
        PackageShapeRuleKind::Fallback =>
        {}
    }
    return patterns;
}

fn parse_content_categories_spec(path: &Path) -> Result<ContentCategoriesSpec, String>
{
    let root = parse_toml_table(path)?;
    let Some(entries) = root.get("category").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[category]] entries", path.display()));
    };
    let mut rules = Vec::with_capacity(entries.len());
    let mut seen: BTreeSet<ContentCategory> = BTreeSet::new();
    let mut pattern_owners: BTreeMap<(&'static str, String), ContentCategory> = BTreeMap::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a category that is not a table", path.display()));
        };
        let id = ContentCategory::parse(required_text(table, "id")?)
            .map_err(|reason| format!("category {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("category `{id}` is declared twice"));
        }
        let label = required_text(table, "label")?.trim().to_string();
        if label.is_empty()
        {
            return Err(format!("category `{id}` label must not be empty"));
        }
        let short_label = match table.get("short_label")
        {
            None => label.clone(),
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("category `{id}` short_label must be a string"));
                };
                text.trim().to_string()
            }
        };
        let description = match table.get("description")
        {
            None => String::new(),
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("category `{id}` description must be a string"));
                };
                text.trim().to_string()
            }
        };
        let viewer = match table.get("viewer")
        {
            None => ContentViewerKind::Grouped,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("category `{id}` viewer must be a string"));
                };
                let Some(viewer) = ContentViewerKind::from_id(text.trim()) else
                {
                    let known: Vec<&str> = ContentViewerKind::ALL
                        .iter()
                        .map(|viewer| return viewer.id())
                        .collect();
                    return Err(format!(
                        "category `{id}` viewer `{text}` is not supported (known viewers: {})",
                        known.join(", ")
                    ));
                };
                viewer
            }
        };
        let read_lower = |key: &str| -> Result<Vec<String>, String> {
            let mut values = Vec::new();
            for value in optional_string_list(table, key)?
            {
                let trimmed = value.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!("category `{id}` field `{key}` has an empty value"));
                }
                values.push(trimmed);
            }
            return Ok(values);
        };
        let match_kinds = read_lower("match_kinds")?;
        let match_roles = read_lower("match_roles")?;
        let match_any_segment_roles = read_lower("match_any_segment_roles")?;
        let match_extensions = optional_extension_vocabulary(table, path, "match_extensions")?;
        let mut match_folders = Vec::new();
        for folder in optional_string_list(table, "match_folders")?
        {
            let trimmed = folder.trim().trim_matches('/').to_ascii_lowercase();
            if trimmed.is_empty() || trimmed.contains('/')
            {
                return Err(format!(
                    "category `{id}` match folder `{folder}` must be one folder name"
                ));
            }
            match_folders.push(trimmed);
        }
        let fallback = optional_bool_flag(table, "fallback")?;
        if match_kinds.is_empty()
            && match_roles.is_empty()
            && match_any_segment_roles.is_empty()
            && match_extensions.is_empty()
            && match_folders.is_empty()
            && !fallback
        {
            return Err(format!(
                "category `{id}` must declare match rules or fallback = true"
            ));
        }
        let mut patterns: Vec<(&'static str, String)> = Vec::new();
        if viewer != ContentViewerKind::Grouped
        {
            patterns.push(("viewer", viewer.id().to_string()));
        }
        for kind in &match_kinds
        {
            patterns.push(("match kind", kind.clone()));
        }
        for role in &match_roles
        {
            patterns.push(("match role", role.clone()));
        }
        for role in &match_any_segment_roles
        {
            patterns.push(("match any segment role", role.clone()));
        }
        for extension in &match_extensions
        {
            patterns.push(("match extension", extension.clone()));
        }
        for folder in &match_folders
        {
            patterns.push(("match folder", folder.clone()));
        }
        for (descriptor, value) in patterns
        {
            if let Some(other) = pattern_owners.insert((descriptor, value.clone()), id.clone())
            {
                return Err(format!(
                    "category {descriptor} `{value}` is claimed by both `{other}` and `{id}`"
                ));
            }
        }
        rules.push(ContentCategoryRule {
            id,
            label,
            short_label,
            description,
            viewer,
            match_kinds,
            match_roles,
            match_any_segment_roles,
            match_extensions,
            match_folders,
            fallback,
        });
    }
    if rules.is_empty()
    {
        return Err(format!("{} declares no categories", path.display()));
    }
    let fallback_count = rules.iter().filter(|rule| return rule.fallback).count();
    if fallback_count > 1
    {
        return Err(format!("{} declares more than one fallback category", path.display()));
    }
    if let Some(index) = rules.iter().position(|rule| return rule.fallback)
        && index + 1 != rules.len()
    {
        return Err(format!(
            "{} fallback category must be the last category",
            path.display()
        ));
    }
    return Ok(ContentCategoriesSpec { rules });
}

/// The eight-byte header `\0asm` + version 1 every WebAssembly 1.0 module
/// starts with.
fn is_webassembly_binary(path: &Path) -> Result<bool, String>
{
    use std::io::Read;
    let mut file = fs::File::open(path)
        .map_err(|err| format!("open {}: {err}", path.display()))?;
    let mut header = [0u8; 8];
    let mut read = 0usize;
    while read < header.len()
    {
        let count = file
            .read(&mut header[read..])
            .map_err(|err| format!("read {}: {err}", path.display()))?;
        if count == 0
        {
            return Ok(false);
        }
        read = read.saturating_add(count);
    }
    return Ok(header == *b"\0asm\x01\0\0\0");
}

fn parse_launch_spec(path: &Path) -> Result<LaunchSpec, String>
{
    let root = parse_toml_table(path)?;
    let Some(table) = root.get("launch").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [launch] table", path.display()));
    };
    let strategy = Some(
        parse_extensible_strategy(
            table,
            "launch",
            &crate::game::LaunchStrategy::ALL,
            crate::game::LaunchStrategy::id,
            crate::game::LaunchStrategy::Custom,
        )?
        .unwrap_or(crate::game::LaunchStrategy::Exe),
    );
    let direct_programs = optional_string_list(table, "direct_programs")?;
    let mut direct_seen = BTreeSet::new();
    for program in &direct_programs
    {
        validate_discovery_name("direct program", program)?;
        if !direct_seen.insert(program.to_ascii_lowercase())
        {
            return Err(format!(
                "{} direct program `{program}` is declared more than once",
                path.display()
            ));
        }
    }
    let platform_launcher_games = optional_string_list(table, "platform_launcher_games")?;
    let mut launcher_game_seen = BTreeSet::new();
    for program in &platform_launcher_games
    {
        validate_discovery_name("platform launcher game", program)?;
        if !launcher_game_seen.insert(program.to_ascii_lowercase())
        {
            return Err(format!(
                "{} platform launcher game `{program}` is declared more than once",
                path.display()
            ));
        }
    }
    let mut platform_launchers = Vec::new();
    let mut launcher_programs = BTreeSet::new();
    if let Some(entries) = table.get("platform_launcher")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err("field `launch.platform_launcher` must be an array of tables".to_string());
        };
        for entry in entries
        {
            let Some(entry) = entry.as_table() else
            {
                return Err("launch.platform_launcher entries must be tables".to_string());
            };
            let program = required_text(entry, "program")?.to_string();
            validate_discovery_name("platform launcher program", &program)?;
            if !launcher_programs.insert(program.to_ascii_lowercase())
            {
                return Err(format!(
                    "{} platform launcher program `{program}` is declared more than once",
                    path.display()
                ));
            }
            let folder = required_text(entry, "folder")?.to_string();
            if folder.trim().is_empty() || folder.contains('/')
            {
                return Err(format!(
                    "platform launcher folder `{folder}` must be a non-empty Windows path fragment"
                ));
            }
            platform_launchers.push(PlatformLauncherSpec { program, folder });
        }
    }
    if direct_programs.is_empty()
        && platform_launcher_games.is_empty()
        && platform_launchers.is_empty()
    {
        return Err(
            "launch capability must declare direct programs, platform launcher games or platform launchers"
                .to_string(),
        );
    }
    return Ok(LaunchSpec {
        strategy,
        direct_programs,
        platform_launcher_games,
        platform_launchers,
    });
}

fn parse_adopt_spec(path: &Path) -> Result<AdoptSpec, String>
{
    let root = parse_toml_table(path)?;
    let Some(table) = root.get("adopt").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have an [adopt] table", path.display()));
    };
    let style = match table.get("style")
    {
        None => AdoptStyle::Loose,
        Some(value) =>
        {
            let Some(style) = value.as_str() else
            {
                return Err("field `adopt.style` must be a string".to_string());
            };
            let Some(selected) = AdoptStyle::from_id(style.trim()) else
            {
                let known: Vec<&str> = AdoptStyle::ALL
                    .iter()
                    .map(|style| style.id())
                    .collect();
                return Err(format!(
                    "adopt style `{style}` is not supported (known styles: {})",
                    known.join(", ")
                ));
            };
            selected
        }
    };
    let shape = match table.get("shape")
    {
        None => None,
        Some(value) =>
        {
            let Some(text) = value.as_str() else
            {
                return Err("field `adopt.shape` must be a string".to_string());
            };
            Some(
                PackageShape::parse(text.trim())
                    .map_err(|reason| format!("adopt shape: {reason}"))?,
            )
        }
    };
    let folders = optional_string_list(table, "folders")?;
    for folder in &folders
    {
        let trimmed = folder.trim_matches('/');
        if trimmed.is_empty()
            || trimmed == "."
            || trimmed.split('/').any(|part| part.is_empty() || part == "..")
            || folder.contains('\\')
        {
            return Err(format!("adopt folder `{folder}` must be a relative game folder"));
        }
    }
    let mods_folders: Vec<String> = optional_string_list(table, "mods_folders")?
        .into_iter()
        .map(|folder| folder.trim_matches('/').to_string())
        .filter(|folder| !folder.is_empty())
        .collect();
    for folder in &mods_folders
    {
        let trimmed = folder.trim_matches('/');
        if trimmed.is_empty()
            || trimmed == "."
            || trimmed.split('/').any(|part| part.is_empty() || part == "..")
            || folder.contains('\\')
        {
            return Err(format!("adopt mods_folders entry `{folder}` must be a relative game folder"));
        }
    }
    let mut bootstrap = Vec::new();
    if let Some(entries) = table.get("bootstrap")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err("field `adopt.bootstrap` must be an array of tables".to_string());
        };
        for entry in entries
        {
            let Some(entry) = entry.as_table() else
            {
                return Err("adopt.bootstrap entries must be tables".to_string());
            };
            let label = required_text(entry, "label")?.to_string();
            let item_path = required_text(entry, "path")?.to_string();
            validate_relative_destination("adopt item", &item_path)?;
            if item_path.trim_matches('/').is_empty() || item_path.trim_matches('/') == "."
            {
                return Err(format!("adopt item `{label}` path must name a file or folder"));
            }
            bootstrap.push(AdoptBootstrapItem {
                label,
                path: item_path.replace('\\', "/"),
            });
        }
    }
    let runtime_patch_names: Vec<String> = optional_string_list(table, "runtime_patch_names")?
        .into_iter()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let runtime_patch_prefixes: Vec<String> =
        optional_string_list(table, "runtime_patch_prefixes")?
            .into_iter()
            .map(|prefix| prefix.trim().to_lowercase())
            .filter(|prefix| !prefix.is_empty())
            .collect();
    let ignored_folders: Vec<String> = optional_string_list(table, "ignored_folders")?
        .into_iter()
        .map(|folder| folder.trim().to_lowercase())
        .filter(|folder| !folder.is_empty())
        .collect();
    let bootstrap_folders = optional_string_list(table, "bootstrap_folders")?;
    for folder in &bootstrap_folders
    {
        validate_relative_destination("adopt bootstrap folder", folder)?;
    }
    let runtime_files: Vec<String> = optional_string_list(table, "runtime_files")?
        .into_iter()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let direct_paths = optional_string_list(table, "direct_paths")?;
    for path in &direct_paths
    {
        validate_relative_destination("adopt direct path", path)?;
    }
    let counted_folder = match table.get("counted_folder")
    {
        None => None,
        Some(value) =>
        {
            let Some(folder) = value.as_str() else
            {
                return Err("field `adopt.counted_folder` must be a string".to_string());
            };
            let folder = folder.trim().trim_matches('/').to_string();
            if folder.is_empty()
                || folder == "."
                || folder.split('/').any(|part| part.is_empty() || part == "..")
            {
                return Err(format!("adopt counted_folder `{folder}` must be a relative game folder"));
            }
            Some(folder)
        }
    };
    let warnings: Vec<String> = optional_string_list(table, "warnings")?
        .into_iter()
        .map(|warning| warning.trim().to_string())
        .filter(|warning| !warning.is_empty())
        .collect();
    if style == AdoptStyle::Loose && folders.is_empty() && bootstrap.is_empty()
    {
        return Err("loose adopt capability must declare `folders` or `bootstrap`".to_string());
    }
    return Ok(AdoptSpec {
        style: Some(style),
        shape,
        folders,
        mods_folders,
        bootstrap,
        runtime_patch_names,
        runtime_patch_prefixes,
        ignored_folders,
        bootstrap_folders,
        runtime_files,
        direct_paths,
        counted_folder,
        warnings,
    });
}

fn parse_load_order_spec(path: &Path) -> Result<LoadOrderSpec, String>
{
    let root = parse_toml_table(path)?;
    let Some(table) = root.get("load_order").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [load_order] table", path.display()));
    };
    let strategy = required_extensible_strategy(
        table,
        "load-order",
        &crate::game::LoadOrderStrategy::ALL,
        crate::game::LoadOrderStrategy::policy_id,
        crate::game::LoadOrderStrategy::Custom,
    )?;
    return Ok(LoadOrderSpec { strategy });
}

fn parse_codecs_spec(directory: &Path, path: &Path) -> Result<CodecsSpec, String>
{
    let root = parse_toml_table(path)?;
    let entries = match root.get("codec")
    {
        Some(value) =>
        {
            let Some(array) = value.as_array() else
            {
                return Err(format!("{} field `codec` must be an array of tables", path.display()));
            };
            array.as_slice()
        }
        None => &[],
    };
    let mut codecs = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a codec that is not a table", path.display()));
        };
        let id_text = required_text(table, "id")?;
        let id = CodecId::parse(id_text).map_err(|reason| format!("codec {reason}"))?;
        if !seen.insert(id.as_str().to_string())
        {
            return Err(format!("codec `{id}` is declared twice"));
        }
        let module = required_text(table, "module")?.replace('\\', "/");
        validate_relative_destination("codec", &module)?;
        if module.trim_matches('/').is_empty() || module.trim_matches('/') == "."
        {
            return Err(format!("codec `{id}` module must name a file"));
        }
        let module_path = directory.join(&module);
        if !module_path.is_file()
        {
            return Err(format!(
                "codec `{id}` module `{module}` is not a file in the package"
            ));
        }
        if !is_webassembly_binary(&module_path)?
        {
            return Err(format!(
                "codec `{id}` module `{module}` is not a WebAssembly 1.0 binary"
            ));
        }
        let contract = required_text(table, "contract")?.to_string();
        if contract != EXTERNAL_CODEC_CONTRACT
        {
            return Err(format!(
                "codec `{id}` contract `{contract}` is not supported (host contract is `{EXTERNAL_CODEC_CONTRACT}`)"
            ));
        }
        codecs.push(ExternalCodecSpec {
            id,
            module,
            contract,
            module_path,
        });
    }
    let builtin_entries = match root.get("builtin")
    {
        Some(value) =>
        {
            let Some(array) = value.as_array() else
            {
                return Err(format!("{} field `builtin` must be an array of tables", path.display()));
            };
            array.as_slice()
        }
        None => &[],
    };
    let mut builtins = Vec::with_capacity(builtin_entries.len());
    let mut builtin_families: Vec<(String, String)> = Vec::new();
    for entry in builtin_entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a builtin codec that is not a table", path.display()));
        };
        let module = required_text(table, "module")?.replace('\\', "/");
        validate_relative_destination("codec", &module)?;
        if module.trim_matches('/').is_empty() || module.trim_matches('/') == "."
        {
            return Err(format!("builtin codec module must name a file"));
        }
        let module_path = directory.join(&module);
        if !module_path.is_file()
        {
            return Err(format!(
                "builtin codec module `{module}` is not a file in the package"
            ));
        }
        if !is_webassembly_binary(&module_path)?
        {
            return Err(format!(
                "builtin codec module `{module}` is not a WebAssembly 1.0 binary"
            ));
        }
        let contract = required_text(table, "contract")?.to_string();
        if contract != EXTERNAL_CODEC_CONTRACT
        {
            return Err(format!(
                "builtin codec contract `{contract}` is not supported (host contract is `{EXTERNAL_CODEC_CONTRACT}`)"
            ));
        }
        let capability_entries = match table.get("capabilities")
        {
            Some(value) =>
            {
                let Some(array) = value.as_array() else
                {
                    return Err(format!(
                        "{} builtin codec capabilities must be an array",
                        path.display()
                    ));
                };
                array.as_slice()
            }
            None => &[],
        };
        let mut capabilities = Vec::with_capacity(capability_entries.len());
        for capability in capability_entries
        {
            let Some(name) = capability.as_str() else
            {
                return Err(format!(
                    "{} builtin codec capability must be a string",
                    path.display()
                ));
            };
            // dispatch-table: allow: fixed builtin codec capability wire vocabulary declared in codecs.toml
            let parsed = match name
            {
                "item_names" => BuiltinCodecCapability::ItemNames,
                "source_identity" => BuiltinCodecCapability::SourceIdentity,
                "map_image" => BuiltinCodecCapability::MapImage,
                "decrypt_save" => BuiltinCodecCapability::DecryptSave,
                "marker_positions" => BuiltinCodecCapability::MarkerPositions,
                _ =>
                {
                    return Err(format!(
                        "{} builtin codec capability `{name}` is not supported",
                        path.display()
                    ));
                }
            };
            if !capabilities.contains(&parsed)
            {
                capabilities.push(parsed);
            }
        }
        if capabilities.is_empty()
        {
            return Err(format!(
                "{} builtin codec must declare capabilities",
                path.display()
            ));
        }
        if table.contains_key("id")
        {
            let id_text = required_text(table, "id")?;
            let id = CodecId::parse(id_text).map_err(|reason| format!("codec {reason}"))?;
            if !seen.insert(id.as_str().to_string())
            {
                return Err(format!("codec `{id}` is declared twice"));
            }
            if let Some((namespace, suffix)) = builtin_families.iter().find(|(namespace, suffix)| {
                return namespace == id.namespace()
                    && id.name().ends_with(suffix.as_str())
                    && id.name().len() > suffix.len();
            })
            {
                return Err(format!(
                    "codec `{id}` is already covered by the `{namespace}.*{suffix}` family"
                ));
            }
            builtins.push(BuiltinCodecSpec::Exact {
                id,
                module,
                contract,
                module_path,
                capabilities,
            });
        }
        else
        {
            let namespace = required_text(table, "namespace")?.to_string();
            let parsed = CodecId::parse(&format!("{namespace}.placeholder"))
                .map_err(|reason| format!("codec namespace: {reason}"))?;
            if parsed.namespace() != namespace
            {
                return Err(format!(
                    "codec family namespace `{namespace}` must be one lowercase identifier segment"
                ));
            }
            let suffix = required_text(table, "suffix")?.to_string();
            if suffix.is_empty()
                || !suffix
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
            {
                return Err(format!(
                    "codec family suffix `{suffix}` must be letters, digits, `-` or `_`"
                ));
            }
            if let Some((other_namespace, other_suffix)) =
                builtin_families.iter().find(|(other_namespace, other_suffix)| {
                    return other_namespace == &namespace
                        && (other_suffix.ends_with(suffix.as_str())
                            || suffix.ends_with(other_suffix.as_str()));
                })
            {
                if other_namespace == &namespace && other_suffix == &suffix
                {
                    return Err(format!(
                        "codec family `{namespace}.*{suffix}` is declared twice"
                    ));
                }
                return Err(format!(
                    "codec family `{namespace}.*{suffix}` overlaps `{other_namespace}.*{other_suffix}`"
                ));
            }
            if let Some(known) = seen.iter().find(|known| {
                let Ok(id) = CodecId::parse(known) else
                {
                    return false;
                };
                return id.namespace() == namespace
                    && id.name().ends_with(suffix.as_str())
                    && id.name().len() > suffix.len();
            })
            {
                return Err(format!(
                    "codec family `{namespace}.*{suffix}` overlaps declared codec `{known}`"
                ));
            }
            builtin_families.push((namespace.clone(), suffix.clone()));
            builtins.push(BuiltinCodecSpec::Family {
                namespace,
                suffix,
                module,
                contract,
                module_path,
                capabilities,
            });
        }
    }
    if codecs.is_empty() && builtins.is_empty()
    {
        return Err(format!("{} declares no codecs", path.display()));
    }
    return Ok(CodecsSpec { codecs, builtins });
}

fn parse_plugins_spec(directory: &Path, path: &Path) -> Result<PluginsSpec, String>
{
    let root = parse_toml_table(path)?;
    let Some(entries) = root.get("plugin").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[plugin]] entries", path.display()));
    };
    let mut plugins = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut operation_owners: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a plugin that is not a table", path.display()));
        };
        let id_text = required_text(table, "id")?;
        let id = CodecId::parse(id_text).map_err(|reason| format!("plugin {reason}"))?;
        if !seen.insert(id.as_str().to_string())
        {
            return Err(format!("plugin `{id}` is declared twice"));
        }
        let module_value = table.get("module").and_then(toml::Value::as_str);
        let native_value = table.get("native").and_then(toml::Value::as_str);
        if module_value.is_some() && native_value.is_some()
        {
            return Err(format!(
                "plugin `{id}` must declare either `module` or `native`, not both"
            ));
        }
        let (module, module_path) = match (module_value, native_value)
        {
            (Some(module_text), None) =>
            {
                let module = module_text.replace('\\', "/");
                validate_relative_destination("plugin", &module)?;
                if module.trim_matches('/').is_empty() || module.trim_matches('/') == "."
                {
                    return Err(format!("plugin `{id}` module must name a file"));
                }
                let module_path = directory.join(&module);
                if !module_path.is_file()
                {
                    return Err(format!(
                        "plugin `{id}` module `{module}` is not a file in the package"
                    ));
                }
                if !is_webassembly_binary(&module_path)?
                {
                    return Err(format!(
                        "plugin `{id}` module `{module}` is not a WebAssembly 1.0 binary"
                    ));
                }
                (module, module_path)
            }
            (None, Some(native_text)) =>
            {
                let native = native_text.trim();
                if native.is_empty()
                    || !native
                        .chars()
                        .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_' || character == '.')
                {
                    return Err(format!(
                        "plugin `{id}` native implementation `{native_text}` must be a short identifier"
                    ));
                }
                (format!("native:{native}"), PathBuf::new())
            }
            (Some(_), Some(_)) =>
            {
                return Err(format!(
                    "plugin `{id}` must declare either `module` or `native`, not both"
                ));
            }
            (None, None) =>
            {
                return Err(format!(
                    "plugin `{id}` must declare a `module` or a `native` implementation"
                ));
            }
        };
        let contract = match table.get("contract").and_then(toml::Value::as_str)
        {
            Some(contract) => contract.to_string(),
            None if module.starts_with("native:") =>
            {
                EXTERNAL_PLUGIN_CONTRACT.to_string()
            }
            None =>
            {
                return Err(format!("missing required field `contract` in {}", path.display()));
            }
        };
        if contract != EXTERNAL_PLUGIN_CONTRACT
        {
            return Err(format!(
                "plugin `{id}` contract `{contract}` is not supported (host contract is `{EXTERNAL_PLUGIN_CONTRACT}`)"
            ));
        }
        let operations = optional_string_list(table, "operations")?;
        if operations.is_empty()
        {
            return Err(format!("plugin `{id}` must declare at least one operation"));
        }
        for operation in &operations
        {
            if operation.is_empty()
                || !operation
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
            {
                return Err(format!(
                    "plugin `{id}` operation `{operation}` must be a short operation name"
                ));
            }
            if let Some(other) = operation_owners.get(operation)
            {
                return Err(format!(
                    "plugin operation `{operation}` is declared by both `{other}` and `{id}`"
                ));
            }
            operation_owners.insert(operation.clone(), id.as_str().to_string());
        }
        plugins.push(ExternalPluginSpec {
            id,
            module,
            contract,
            operations,
            module_path,
        });
    }
    return Ok(PluginsSpec { plugins });
}

fn parse_diagnostics_spec(path: &Path) -> Result<DiagnosticsSpec, String>
{
    let root = parse_toml_table(path)?;
    let checks = if root.contains_key("check")
    {
        parse_checks_table(&root, path)?
    }
    else
    {
        Vec::new()
    };
    let logs = match root.get("log").and_then(toml::Value::as_array)
    {
        Some(entries) =>
        {
            let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            let mut logs = Vec::with_capacity(entries.len());
            for entry in entries
            {
                let Some(table) = entry.as_table() else
                {
                    return Err(format!("{} has a log that is not a table", path.display()));
                };
                let id = required_text(table, "id")?.to_string();
                PackageId::parse(&id).map_err(|reason| format!("log id: {reason}"))?;
                if !seen.insert(id.clone())
                {
                    return Err(format!("log `{id}` is declared twice"));
                }
                let label = required_text(table, "label")?.to_string();
                let log_path = required_text(table, "path")?.to_string();
                validate_relative_destination("log", &log_path)?;
                if log_path.trim_matches('/').is_empty() || log_path.trim_matches('/') == "."
                {
                    return Err(format!("log `{id}` path must name a file"));
                }
                let contains = required_text(table, "contains")?.to_string();
                let severity_text = table
                    .get("severity")
                    .and_then(toml::Value::as_str)
                    .unwrap_or("warning");
                let Some(severity) = Severity::from_id(severity_text.trim()) else
                {
                    return Err(format!(
                        "log `{id}` severity `{severity_text}` must be error, warning or info"
                    ));
                };
                logs.push(DiagnosticsLogSpec {
                    id,
                    label,
                    path: log_path.replace('\\', "/"),
                    contains,
                    severity,
                });
            }
            logs
        }
        None => Vec::new(),
    };
    let runtime_logs = match root.get("runtime_log").and_then(toml::Value::as_array)
    {
        Some(entries) =>
        {
            let mut runtime_logs = Vec::with_capacity(entries.len());
            let mut seen_runtime_logs: BTreeSet<String> = BTreeSet::new();
            for entry in entries
            {
                let Some(table) = entry.as_table() else
                {
                    return Err(format!("{} has a runtime_log that is not a table", path.display()));
                };
                let log_path = required_text(table, "path")?.to_string();
                validate_relative_destination("runtime log", &log_path)?;
                if log_path.trim_matches('/').is_empty() || log_path.trim_matches('/') == "."
                {
                    return Err(format!("runtime log path must name a file"));
                }
                let normalized_path = log_path.replace('\\', "/");
                if !seen_runtime_logs.insert(normalized_path.clone())
                {
                    return Err(format!(
                        "{} runtime_log path `{normalized_path}` is declared more than once",
                        path.display()
                    ));
                }
                let lines = match table.get("lines")
                {
                    Some(value) => value
                        .as_integer()
                        .and_then(|count| usize::try_from(count).ok())
                        .filter(|count| (1..=1000).contains(count))
                        .ok_or_else(|| {
                            format!("runtime log lines for `{log_path}` must be between 1 and 1000")
                        })?,
                    None => 30,
                };
                runtime_logs.push(RuntimeLogSpec {
                    path: log_path.replace('\\', "/"),
                    lines,
                });
            }
            runtime_logs
        }
        None => Vec::new(),
    };
    if checks.is_empty() && logs.is_empty() && runtime_logs.is_empty()
    {
        return Err(format!("{} declares no checks, logs or runtime logs", path.display()));
    }
    return Ok(DiagnosticsSpec {
        checks,
        logs,
        runtime_logs,
    });
}

fn parse_checks_table(root: &toml::Table, path: &Path) -> Result<Vec<BootstrapCheckSpec>, String>
{
    let Some(entries) = root.get("check").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[check]] entries", path.display()));
    };
    let mut checks = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a check that is not a table", path.display()));
        };
        let id = required_text(table, "id")?.to_string();
        PackageId::parse(&id).map_err(|reason| format!("check id: {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("check `{id}` is declared twice"));
        }
        let label = required_text(table, "label")?.to_string();
        let relative = required_text(table, "path")?.to_string();
        validate_relative_destination("check", &relative)?;
        if relative.trim_matches('/').is_empty() || relative.trim_matches('/') == "."
        {
            return Err(format!("check `{id}` path must name a file or folder"));
        }
        let required = table
            .get("required")
            .map_or(Ok(true), |value| {
                value
                    .as_bool()
                    .ok_or_else(|| format!("check `{id}` field `required` must be a boolean"))
            })?;
        let directory = match table.get("kind")
        {
            None => false,
            Some(value) =>
            {
                let Some(kind) = value.as_str() else
                {
                    return Err(format!("check `{id}` field `kind` must be a string"));
                };
                match kind
                {
                    "file" => false,
                    "directory" | "folder" => true,
                    other => return Err(format!("check `{id}` has unknown kind `{other}`")),
                }
            }
        };
        let mut alternatives = Vec::new();
        for alternative in optional_string_list(table, "any_of")?
        {
            validate_relative_destination("check alternative", &alternative)?;
            if alternative.trim_matches('/').is_empty() || alternative.trim_matches('/') == "."
            {
                return Err(format!(
                    "check `{id}` alternative path must name a file or folder"
                ));
            }
            alternatives.push(alternative.replace('\\', "/"));
        }
        let required_when_path = match table.get("required_when_path")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!(
                        "check `{id}` field `required_when_path` must be a string"
                    ));
                };
                validate_relative_destination("check condition", text)?;
                Some(text.replace('\\', "/"))
            }
        };
        let required_when_contains = match table.get("required_when_contains")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!(
                        "check `{id}` field `required_when_contains` must be a string"
                    ));
                };
                Some(text.to_string())
            }
        };
        if required_when_path.is_some() != required_when_contains.is_some()
        {
            return Err(format!(
                "check `{id}` must declare both `required_when_path` and `required_when_contains`"
            ));
        }
        checks.push(BootstrapCheckSpec {
            id,
            label,
            path: relative.replace('\\', "/"),
            alternatives,
            required,
            required_when_path,
            required_when_contains,
            directory,
        });
    }
    if checks.is_empty()
    {
        return Err(format!("{} declares no checks", path.display()));
    }
    return Ok(checks);
}

/// A discovery name is one relative path segment: no separators and no `.`/`..`.
fn validate_discovery_name(kind: &str, name: &str) -> Result<(), String>
{
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
    {
        return Err(format!("discovery {kind} `{name}` must be one file or folder name"));
    }
    return Ok(());
}

fn required_text<'a>(table: &'a toml::Table, key: &str) -> Result<&'a str, String>
{
    let Some(text) = table.get(key).and_then(toml::Value::as_str) else
    {
        return Err(format!("field `{key}` must be a string"));
    };
    if text.is_empty()
    {
        return Err(format!("field `{key}` is empty"));
    }
    return Ok(text);
}

fn string_list(table: &toml::Table, key: &str) -> Result<Vec<String>, String>
{
    let Some(value) = table.get(key) else
    {
        return Err(format!("missing field `{key}`"));
    };
    let Some(items) = value.as_array() else
    {
        return Err(format!("field `{key}` must be an array of strings"));
    };
    let mut values = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(text) = item.as_str() else
        {
            return Err(format!("field `{key}` must be an array of strings"));
        };
        values.push(text.to_string());
    }
    return Ok(values);
}

fn optional_string_list(table: &toml::Table, key: &str) -> Result<Vec<String>, String>
{
    if !table.contains_key(key)
    {
        return Ok(Vec::new());
    }
    return string_list(table, key);
}

fn package_content_identity(root: &Path) -> Result<String, String>
{
    let mut entries = Vec::new();
    collect_tree_entries(root, root, &mut entries)?;
    return Ok(tree_digest(&mut entries));
}

fn collect_tree_entries(root: &Path, directory: &Path, entries: &mut Vec<TreeFile>) -> Result<(), String>
{
    let listing = fs::read_dir(directory)
        .map_err(|err| format!("read package directory {}: {err}", directory.display()))?;
    for entry in listing
    {
        let entry = entry
            .map_err(|err| format!("read package directory {}: {err}", directory.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|err| format!("inspect {}: {err}", path.display()))?;
        if file_type.is_dir()
        {
            collect_tree_entries(root, &path, entries)?;
            continue;
        }
        if !file_type.is_file()
        {
            return Err(format!(
                "package entry {} is not a regular file or directory",
                path.display()
            ));
        }
        let relative = path
            .strip_prefix(root)
            .map_err(|err| format!("relative path for {}: {err}", path.display()))?;
        let path_text = relative.to_string_lossy().replace('\\', "/");
        let metadata = entry
            .metadata()
            .map_err(|err| format!("metadata {}: {err}", path.display()))?;
        let digest = sha256_file(&path).map_err(|err| format!("hash {}: {err}", path.display()))?;
        entries.push(TreeFile {
            path: path_text,
            size: metadata.len(),
            sha256: digest,
        });
    }
    return Ok(());
}


mod capability_files;
mod roots;
pub(crate) use self::roots::{PackageRootsSignature, package_roots_signature, platform_package_roots};
use self::roots::list_package_directories;

#[cfg(test)]
mod tests;
