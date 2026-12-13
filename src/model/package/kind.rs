// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the multi-volume part under judgment is what this names.
#[cfg(test)]
const SAMPLE_LATER_PART: u32 = 12;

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

/// How a file relates to a multi-volume archive (`name.part1.rar`,
/// `name.part01.rar`, …). Only the first volume can be listed or extracted,
/// and only while every other part stays beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MultiVolumePart
{
    Single,
    First,
    Later(u32),
}

pub(crate) fn multi_volume_part(path: &Path) -> MultiVolumePart
{
    let Some(name) = path.file_name().map(|name| name.to_string_lossy().to_ascii_lowercase())
    else {
        return MultiVolumePart::Single;
    };
    let segments: Vec<&str> = name.split('.').collect();
    for segment in segments.iter().take(segments.len().saturating_sub(1))
    {
        let Some(number) = segment.strip_prefix("part") else {
            continue;
        };
        if !is_volume_number(number)
        {
            continue;
        }
        let value: u32 = number.parse().unwrap_or(0);
        return if value <= 1
        {
            MultiVolumePart::First
        }
        else
        {
            MultiVolumePart::Later(value)
        };
    }
    return MultiVolumePart::Single;
}

fn is_volume_number(value: &str) -> bool
{
    return !value.is_empty() && value.chars().all(|character| character.is_ascii_digit());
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

    #[test]
    fn multi_volume_names_identify_the_first_and_later_parts()
    {
        assert_eq!(
            multi_volume_part(Path::new("Install.part1.rar")),
            MultiVolumePart::First
        );
        assert_eq!(
            multi_volume_part(Path::new("Install.part01.rar")),
            MultiVolumePart::First
        );
        assert_eq!(
            multi_volume_part(Path::new("Install.part12.rar")),
            MultiVolumePart::Later(SAMPLE_LATER_PART)
        );
        assert_eq!(
            multi_volume_part(Path::new("Install.rar")),
            MultiVolumePart::Single
        );
        assert_eq!(
            multi_volume_part(Path::new("parts.part.rar")),
            MultiVolumePart::Single
        );
    }
}
