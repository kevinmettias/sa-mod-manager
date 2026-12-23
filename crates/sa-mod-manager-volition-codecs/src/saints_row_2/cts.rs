//! `.cts` navpoint text parsing.

use crate::prelude::*;
use super::vpp::read_effective_file;

pub(super) const CD_FILE: &str = "cds_sr2_city.cts";
pub(super) const CD_PREFIX: &str = "cds_sr2_city_";

pub struct Navpoint
{
    pub name: String,
    pub position: [f64; 2],
}

pub fn parse_navpoints(bytes: &[u8], prefix: &str) -> Vec<Navpoint>
{
    let text = String::from_utf8_lossy(bytes);
    let mut navpoints = Vec::new();
    let mut current_name: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("$Navpoint")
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
