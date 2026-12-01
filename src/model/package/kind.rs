use crate::prelude::*;

#[derive(Clone, Copy)]
pub(crate) enum Kind
{
    Folder,
    Zip,
    SevenZip,
    Rar,
    Wrap,
}

impl Kind
{
    pub(crate) fn from_path(path: &Path) -> Option<Self>
    {
        if path.is_dir()
        {
            return Some(Self::Folder);
        }
        let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
        return match ext.as_str() {
            "zip" => Some(Self::Zip),
            "7z" => Some(Self::SevenZip),
            "rar" => Some(Self::Rar),
            "wrap" => Some(Self::Wrap),
            _ => None,
        };
    }
}

/// A container the manager deliberately hands to an external tool. The import
/// gate names the tool instead of reporting a generic unsupported type.
pub(crate) struct ExternalContainer
{
    pub(crate) tool: &'static str,
    pub(crate) guidance: &'static str,
}

/// Known archive/package formats the manager never imports, keyed by file
/// extension. These are format facts (what consumes the container), not
/// per-mod rules, so any package carrying one gets the same guidance.
pub(crate) fn external_container(extension: &str) -> Option<ExternalContainer>
{
    return match extension.to_ascii_lowercase().as_str()
    {
        "oiv" => Some(ExternalContainer {
            tool: "OpenIV",
            guidance: "an OpenIV package is applied inside OpenIV, not installed as loose files",
        }),
        "rpf" | "img" => Some(ExternalContainer {
            tool: "OpenIV",
            guidance: "game archives are edited with OpenIV",
        }),
        "vpp_pc" => Some(ExternalContainer {
            tool: "the game's own packfile tools",
            guidance: "packfiles are replaced with the game's own tools",
        }),
        _ => None,
    };
}

impl fmt::Display for Kind
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self {
            Kind::Folder => write!(f, "folder"),
            Kind::Zip => write!(f, "zip"),
            Kind::SevenZip => write!(f, "7z"),
            Kind::Rar => write!(f, "rar"),
            Kind::Wrap => write!(f, "wrap"),
        };
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn known_external_containers_name_their_tool()
    {
        assert_eq!(external_container("oiv").map(|container| container.tool), Some("OpenIV"));
        assert_eq!(external_container("RPF").map(|container| container.tool), Some("OpenIV"));
        assert_eq!(
            external_container("vpp_pc").map(|container| container.tool),
            Some("the game's own packfile tools")
        );
        assert!(external_container("zip").is_none());
        assert!(external_container("").is_none());
    }
}
