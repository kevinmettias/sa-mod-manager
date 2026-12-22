// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// A coarse classification of a package's layout. The shape drives the default
/// placement strategy and whether the user must review the roots before a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
// typed-selection-type: PackageShape
pub(crate) enum PackageShape
{
    ModLoaderArchiveRoot,
    ModLoaderFolder,
    CleoPackage,
    RootAsi,
    DirectGameTree,
    ImgPack,
    WrapperFolder,
    InstallerPayload,
    Mixed,
}

impl PackageShape
{
    /// Stable package-facing identifier for this shape.
    pub(crate) fn id(self) -> &'static str
    {
        return self.as_str();
    }

    /// Parse a persisted package-facing shape identifier.
    pub(crate) fn from_id(value: &str) -> Option<Self>
    {
        return Self::from_str(value);
    }

    pub(crate) fn as_str(self) -> &'static str
    {
        return match self
        {
            PackageShape::ModLoaderArchiveRoot => "modloader-archive-root",
            PackageShape::ModLoaderFolder => "modloader-folder",
            PackageShape::CleoPackage => "cleo-package",
            PackageShape::RootAsi => "root-asi",
            PackageShape::DirectGameTree => "direct-game-tree",
            PackageShape::ImgPack => "img-pack",
            PackageShape::WrapperFolder => "wrapper-folder",
            PackageShape::InstallerPayload => "installer-payload",
            PackageShape::Mixed => "mixed",
        };
    }

    /// Parse a persisted shape string. Unknown values return `None` so a typo or
    /// a newer shape cannot silently gate (or un-gate) a package.
    pub(crate) fn from_str(value: &str) -> Option<Self>
    {
        return match value
        {
            "modloader-archive-root" => Some(PackageShape::ModLoaderArchiveRoot),
            "modloader-folder" => Some(PackageShape::ModLoaderFolder),
            "cleo-package" => Some(PackageShape::CleoPackage),
            "root-asi" => Some(PackageShape::RootAsi),
            "direct-game-tree" => Some(PackageShape::DirectGameTree),
            "img-pack" => Some(PackageShape::ImgPack),
            "wrapper-folder" => Some(PackageShape::WrapperFolder),
            "installer-payload" => Some(PackageShape::InstallerPayload),
            "mixed" => Some(PackageShape::Mixed),
            _ => None,
        };
    }

    /// Direct game-tree, IMG and installer packages need a human to confirm the
    /// roots before they are allowed into a run.
    pub(crate) fn is_review_required(self) -> bool
    {
        return matches!(
            self,
            PackageShape::DirectGameTree | PackageShape::ImgPack | PackageShape::InstallerPayload
        );
    }
}

const INSTALLER: [&str; 5] = ["exe", "msi", "mmrc", "bat", "cmd"];
const GENERIC_CONTENT_EXTENSIONS: [&str; 15] = [
    "col", "img", "rpf", "vpp_pc", "scm", "ifp", "ide", "ipl", "dat", "wtd", "wdr",
    "wdd", "esp", "esm", "bsa",
];

fn content_extensions() -> BTreeSet<String>
{
    let mut extensions: BTreeSet<String> = GENERIC_CONTENT_EXTENSIONS
        .iter()
        .map(|extension| (*extension).to_string())
        .collect();
    for rule in crate::settings::component_rules()
    {
        for suffix in &rule.suffixes
        {
            let suffix = suffix.trim_start_matches('.').to_ascii_lowercase();
            if let Some(extension) = suffix.rsplit('.').next().filter(|extension| !extension.is_empty())
            {
                extensions.insert(extension.to_string());
            }
        }
    }
    return extensions;
}

/// Classify package entries by their top-level layout. This is intentionally
/// conservative: an unknown shape stays `Mixed` and does not gate the package.
pub(crate) fn classify_package_shape(entries: &[PackageEntry]) -> PackageShape
{
    let mut installer = false;
    let mut content = false;
    let mut top_level: BTreeSet<String> = BTreeSet::new();
    let mut root_asi = false;
    let content_extensions = content_extensions();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let normalized = entry.path.replace('\\', "/");
        let first = normalized.split('/').next().unwrap_or("").to_ascii_lowercase();
        top_level.insert(first.clone());
        let extension = Path::new(&normalized)
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        installer |= INSTALLER.contains(&extension.as_str());
        content |= content_extensions.contains(&extension);
        if !normalized.contains('/')
            && crate::parsing::component_rule_matches_role(
                &normalized.to_ascii_lowercase(),
                "plugin",
            )
        {
            root_asi = true;
        }
    }
    if installer && !content
    {
        return PackageShape::InstallerPayload;
    }
    if top_level
        .iter()
        .any(|folder| crate::constants::is_loader_folder_word(folder))
    {
        return PackageShape::ModLoaderArchiveRoot;
    }
    if top_level
        .iter()
        .any(|folder| crate::constants::is_script_folder_word(folder))
    {
        return PackageShape::CleoPackage;
    }
    if root_asi
    {
        return PackageShape::RootAsi;
    }
    if entries.iter().any(|entry| {
        let lower = entry.path.to_ascii_lowercase();
        lower.ends_with(".img") || lower.ends_with(".rpf") || lower.ends_with(".vpp_pc")
    })
    {
        return PackageShape::ImgPack;
    }
    if ["data", "models", "text", "anim", "audio"]
        .iter()
        .any(|folder| top_level.contains(*folder))
    {
        return PackageShape::DirectGameTree;
    }
    if top_level.len() == 1
    {
        return PackageShape::WrapperFolder;
    }
    return PackageShape::Mixed;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn fixture_entry(path: &str) -> PackageEntry
    {
        return PackageEntry {
            path: path.to_string(),
            size: 0,
            is_dir: false,
        };
    }

    #[test]
    fn classifies_observed_package_shapes()
    {
        assert_eq!(
            classify_package_shape(&[fixture_entry("modloader/Mod/a.dff")]),
            PackageShape::ModLoaderArchiveRoot
        );
        assert_eq!(
            classify_package_shape(&[fixture_entry("CLEO/script.cs")]),
            PackageShape::CleoPackage
        );
        assert_eq!(
            classify_package_shape(&[fixture_entry("plugin.asi"), fixture_entry("plugin.ini")]),
            PackageShape::RootAsi
        );
        assert_eq!(
            classify_package_shape(&[fixture_entry("models/player.img")]),
            PackageShape::ImgPack
        );
        assert_eq!(
            classify_package_shape(&[fixture_entry("update/update.rpf")]),
            PackageShape::ImgPack
        );
        assert_eq!(
            classify_package_shape(&[fixture_entry("packfiles/pc/customize.vpp_pc")]),
            PackageShape::ImgPack
        );
        assert_eq!(
            classify_package_shape(&[fixture_entry("data/handling.cfg")]),
            PackageShape::DirectGameTree
        );
        assert_eq!(
            classify_package_shape(&[fixture_entry("Wrapper/readme.txt")]),
            PackageShape::WrapperFolder
        );
        assert_eq!(
            classify_package_shape(&[fixture_entry("setup.exe"), fixture_entry("setup.mmrc")]),
            PackageShape::InstallerPayload
        );
        assert!(PackageShape::InstallerPayload.is_review_required());
        assert!(!PackageShape::ModLoaderArchiveRoot.is_review_required());
    }
}
