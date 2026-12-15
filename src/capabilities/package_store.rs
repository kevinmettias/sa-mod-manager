//! Loading adapter packages from the installed and bundled roots: manifest
//! parsing, contract checks (MM-D20), typed lookup and content identity.

use crate::prelude::*;
use sa_mod_manager_content_identity::{sha256_file, tree_digest, TreeFile};

/// The contract version this host implements.
pub(crate) const HOST_CONTRACT: &str = "1.0-draft";

const PACKAGE_MANIFEST_NAME: &str = "package.toml";

const KNOWN_ENVELOPE_KEYS: [&str; 6] = [
    "id",
    "version",
    "contract",
    "adapter",
    "capabilities",
    "depends",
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
    Installed,
    Bundled,
}

/// The two roots packages are loaded from, in precedence order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PackageRoots
{
    pub(crate) installed: PathBuf,
    pub(crate) bundled: PathBuf,
}

/// The validated contents of one loaded package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LoadedPackage
{
    pub(crate) version: String,
    pub(crate) contract: String,
    pub(crate) adapter: GameAdapterId,
    pub(crate) capabilities: Vec<String>,
    pub(crate) depends: Vec<String>,
    pub(crate) content_identity: String,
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
}

/// The loaded package set, passed by value to the engines that use it.
#[derive(Clone, Debug, Default)]
pub(crate) struct PackageSet
{
    records: Vec<PackageRecord>,
}

impl PackageSet
{
    /// Every effective package record, sorted by package id.
    pub(crate) fn records(&self) -> &[PackageRecord]
    {
        return &self.records;
    }

    /// Find a loaded package by its typed adapter id. There is no default
    /// package: an adapter with no loaded package returns `None`.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn find(&self, adapter: GameAdapterId) -> Option<&PackageRecord>
    {
        for record in &self.records
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            if package.adapter == adapter
            {
                return Some(record);
            }
        }
        return None;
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
        };
    }

    fn rejected(self, reason: String) -> PackageRecord
    {
        return self.record(PackageOutcome::Rejected { reason });
    }
}

/// The installed overrides root under the user's application data and the
/// bundled root beside the executable.
pub(crate) fn platform_package_roots() -> Result<PackageRoots, AppError>
{
    let installed = installed_packages_root().ok_or_else(|| {
        AppError::Usage("no package root is available: APPDATA is not set".to_string())
    })?;
    let executable = env::current_exe().with_context(|| "locate the current executable".to_string())?;
    let Some(folder) = executable.parent() else
    {
        return Err(AppError::Tool(format!(
            "executable {} has no containing folder",
            executable.display()
        )));
    };
    return Ok(PackageRoots {
        installed,
        bundled: folder.join("packages"),
    });
}

fn installed_packages_root() -> Option<PathBuf>
{
    let base = non_empty_env_path("APPDATA")
        .or_else(|| non_empty_env_path("XDG_CONFIG_HOME"))
        .or_else(|| non_empty_env_path("HOME").map(|home| home.join(".config")))
        .or_else(|| non_empty_env_path("USERPROFILE").map(|home| home.join(".config")))?;
    return Some(base.join("sa-mod-manager").join("packages"));
}

fn non_empty_env_path(name: &str) -> Option<PathBuf>
{
    return env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
}

/// Load every package under the bundled then installed roots; an installed
/// package overrides a bundled one with the same directory id.
pub(crate) fn load_packages(roots: &PackageRoots) -> Result<PackageSet, AppError>
{
    let host_version = ContractVersion::parse(HOST_CONTRACT)
        .map_err(|reason| AppError::Tool(format!("host contract `{HOST_CONTRACT}`: {reason}")))?;
    let mut records = BTreeMap::new();
    load_root(PackageSourceKind::Bundled, &roots.bundled, host_version, &mut records)?;
    load_root(PackageSourceKind::Installed, &roots.installed, host_version, &mut records)?;
    return Ok(PackageSet {
        records: records.into_values().collect(),
    });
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
        records.insert(id, record);
    }
    return Ok(());
}

fn list_package_directories(root: &Path) -> Result<Vec<(String, PathBuf)>, AppError>
{
    if !root.exists()
    {
        return Ok(Vec::new());
    }
    let listing = fs::read_dir(root).with_context(|| format!("list package root {}", root.display()))?;
    let mut directories = Vec::new();
    for entry in listing
    {
        let entry = entry.with_context(|| format!("list package root {}", root.display()))?;
        let file_type = entry
            .file_type()
            .with_context(|| format!("inspect package entry in {}", root.display()))?;
        if !file_type.is_dir()
        {
            continue;
        }
        let id = entry.file_name().to_string_lossy().into_owned();
        directories.push((id, entry.path()));
    }
    directories.sort_by(|left, right| left.0.cmp(&right.0));
    return Ok(directories);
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
    let version = required_text(table, "version")?.to_string();
    let contract = required_text(table, "contract")?.to_string();
    let adapter_text = required_text(table, "adapter")?;
    let Some(adapter) = GameAdapterId::from_key(adapter_text) else
    {
        return Err(format!("unknown adapter `{adapter_text}`"));
    };
    let capabilities = string_list(table, "capabilities")?;
    let depends = optional_string_list(table, "depends")?;
    let content_identity = package_content_identity(&location.directory)
        .map_err(|reason| format!("content identity: {reason}"))?;
    return Ok(LoadedPackage {
        version,
        contract,
        adapter,
        capabilities,
        depends,
        content_identity,
    });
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


#[cfg(test)]
mod tests;
