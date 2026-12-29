//! `.cts` text files: named places in the city.

use crate::prelude::*;
use super::vpp::read_effective_file;

pub(super) const CD_FILE: &str = "cds_sr2_city.cts";
pub(super) const CD_PREFIX: &str = "cds_sr2_city_";

const NAVPOINT: &str = "$Navpoint";

pub struct Navpoint
{
    pub name: String,
    /// The two axes of the map, x and z.
    pub position: [f64; 2],
    pub height: f64,
}

/// A game file whose entries are the places of one checklist category. The
/// entry names are the checklist's item ids
/// (`docs/formats/saints-row-2-packfiles.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacementFile
{
    /// The position codec that reads this file.
    pub codec_id: &'static str,
    pub file: &'static str,
    /// The line that starts an entry and carries its name.
    pub entry: &'static str,
    /// What the names of the entries that count start with.
    pub prefix: &'static str,
    /// The places are up in the air over a ramp, so that their height tells nobody where to
    /// look.
    pub is_in_the_air: bool,
}

/// Every placement file with items of the checklist.
pub const PLACEMENT_FILES: [PlacementFile; 5] = [
    PlacementFile {
        codec_id: "saints-row-2.cds-positions",
        file: CD_FILE,
        entry: NAVPOINT,
        prefix: CD_PREFIX,
        is_in_the_air: false,
    },
    PlacementFile {
        codec_id: "saints-row-2.tag-positions",
        file: "tagging_spots.cts",
        entry: "$Tagging Spot",
        prefix: "tagging_spots_",
        is_in_the_air: false,
    },
    PlacementFile {
        codec_id: "saints-row-2.stunt-jump-positions",
        file: "stunt_jumps.cts",
        entry: NAVPOINT,
        prefix: "stunt_jumps_",
        is_in_the_air: true,
    },
    PlacementFile {
        codec_id: "saints-row-2.secret-area-positions",
        file: "exploration.cts",
        entry: NAVPOINT,
        prefix: "exploration_",
        is_in_the_air: false,
    },
    PlacementFile {
        codec_id: "saints-row-2.barnstorming-positions",
        file: "barnstorming.cts",
        entry: NAVPOINT,
        prefix: "barnstorming_",
        is_in_the_air: false,
    },
];

/// What lies there again after it was taken, which no checklist has. Of all files that the
/// city includes, this one alone has items with `$Respawn: true`. Its points `$i…` are where
/// they lie.
pub const PICKUPS: PlacementFile = PlacementFile {
    codec_id: "saints-row-2.pickup-positions",
    file: "ultor_base.cts",
    entry: NAVPOINT,
    prefix: "ultor_base_$i",
    is_in_the_air: false,
};

impl PlacementFile
{
    /// The places in the file's text, sorted by name.
    #[must_use]
    pub fn parse(&self, bytes: &[u8]) -> Vec<Navpoint>
    {
        return parse_entries(bytes, self.entry, self.prefix);
    }
}

pub fn parse_navpoints(bytes: &[u8], prefix: &str) -> Vec<Navpoint>
{
    return parse_entries(bytes, NAVPOINT, prefix);
}

/// The named entries that start with the line `entry` and have a `$Pos` line
/// before the next one.
fn parse_entries(bytes: &[u8], entry: &str, prefix: &str) -> Vec<Navpoint>
{
    let text = String::from_utf8_lossy(bytes);
    let mut navpoints = Vec::new();
    let mut current_name: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(entry)
        {
            let rest = rest.trim_start_matches(':').trim();
            let name = if let Some(quoted) = rest.strip_prefix('"')
            {
                quoted.split('"').next().unwrap_or("")
            }
            else
            {
                rest.split_whitespace().next().unwrap_or("")
            };
            current_name = if name.is_empty() { None } else { Some(name.to_string()) };
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("$Pos:")
        {
            let rest = rest
                .trim()
                .strip_prefix('<')
                .unwrap_or(rest)
                .split('>')
                .next()
                .unwrap_or(rest);
            let numbers: Vec<f64> = rest
                .split_whitespace()
                .filter_map(|token| token.parse::<f64>().ok())
                .collect();
            let (Some(x), Some(height)) = (numbers.first().copied(), numbers.get(1).copied()) else
            {
                continue;
            };
            let depth = numbers.get(2).copied().unwrap_or(height);
            let Some(name) = &current_name else
            {
                continue;
            };
            if !name.starts_with(prefix)
            {
                continue;
            }
            navpoints.push(Navpoint {
                name: name.clone(),
                position: [x, depth],
                height,
            });
        }
    }
    navpoints.sort_by(|left, right| left.name.cmp(&right.name));
    navpoints.dedup_by(|left, right| left.name == right.name);
    return navpoints;
}

pub(super) fn read_navpoints(
    install_root: &Path,
    file: &str,
    prefix: &str,
) -> Result<Vec<Navpoint>, AppError>
{
    let Some(bytes) = read_effective_file(install_root, file)? else
    {
        return Err(AppError::Usage(format!(
            "effective file `{file}` was not found in Mods or .vpp_pc archives under {}",
            install_root.display()
        )));
    };
    return Ok(parse_navpoints(&bytes, prefix));
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn placement(codec_id: &str) -> PlacementFile
    {
        return PLACEMENT_FILES
            .into_iter()
            .find(|placement| return placement.codec_id == codec_id)
            .expect("known position codec");
    }

    #[test]
    fn placement_files_read_their_own_entries_by_name()
    {
        let text = "// -------\r\n#Navpoints\r\n// -------\r\n\r\n\
$Navpoint:\t\"tagging_spots_other\"\r\n$Type:\t\t\"ground\"\r\n$Pos:\t\t\t<9.0 9.0 9.0>\r\n\r\n\
$Tagging Spot:\t\"tagging_spots_spot01\"\r\n$Pos:\t\t<1.5 20.0 -3.5>\r\n$Orient:\t[I]\r\n$Chunk:\t12\r\n\r\n\
$Tagging Spot:\t\"tagging_spots_spot00\"\r\n$Pos:\t\t<-4.0 20.0 6.0>\r\n$Orient:\t[I]\r\n";
        let spots = placement("saints-row-2.tag-positions").parse(text.as_bytes());
        let spots: Vec<(&str, [f64; 2])> = spots
            .iter()
            .map(|spot| return (spot.name.as_str(), spot.position))
            .collect();
        assert_eq!(
            spots,
            vec![("tagging_spots_spot00", [-4.0, 6.0]), ("tagging_spots_spot01", [1.5, -3.5])]
        );
        assert!(placement("saints-row-2.stunt-jump-positions").parse(text.as_bytes()).is_empty());
    }
}
