//! `.cts` navpoint text parsing.

use crate::prelude::*;
use super::vpp::read_effective_file;

pub(super) const CD_FILE: &str = "cds_sr2_city.cts";
pub(super) const CD_PREFIX: &str = "cds_sr2_city_";

pub(super) struct Navpoint
{
    pub name: String,
    pub position: [f64; 2],
}

pub(super) fn read_navpoints(
    install_root: &Path,
    file: &str,
    prefix: &str,
) -> Result<Option<Vec<Navpoint>>, AppError>
{
    let Some(bytes) = read_effective_file(install_root, file)? else
    {
        return Ok(None);
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut navpoints = Vec::new();
    let mut current_name: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("$Navpoint")
        {
            let name = rest.split_whitespace().next().unwrap_or("");
            current_name = if name.is_empty() { None } else { Some(name.to_string()) };
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("$Pos:")
        {
            let numbers: Vec<f64> = rest
                .split_whitespace()
                .filter_map(|token| token.parse::<f64>().ok())
                .collect();
            let (Some(x), Some(y)) = (numbers.first().copied(), numbers.get(1).copied()) else
            {
                continue;
            };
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
                position: [x, y],
            });
        }
    }
    navpoints.sort_by(|left, right| left.name.cmp(&right.name));
    navpoints.dedup_by(|left, right| left.name == right.name);
    return Ok(Some(navpoints));
}
