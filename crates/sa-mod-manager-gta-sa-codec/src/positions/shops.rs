//! The shops: a door whose interior has the name of a list of goods, and the garages in
//! which cars are tuned. Sources and checks: `docs/formats/gta-sa-progress.md`, "Shops,
//! outfits and arcade machines".

use std::collections::BTreeSet;
use super::level::{doors_to, garages};
use super::{Marker, ReadFile, required};
use crate::CodecError;

/// The goods of every shop. A shop's own section has the name of its interior.
pub(super) const GOODS_FILE: &str = "data/shopping.dat";

/// The garages that tune cars, each with the list of what it can fit. They have no door
/// that leads inside: the script `CARMOD1` asks whether the player is in front of one, and
/// then loads that list.
const TUNING_GARAGES: [(&str, &str); 5] =
    [("bodlawn", "carmod1"), ("mdssfse", "carmod1"), ("vecmod", "carmod1"), ("modlast", "carmod2"), ("mds1sfs", "carmod3")];

/// Every shop, under the name of its list of goods in small letters.
pub(super) fn markers(read: ReadFile<'_>) -> Result<Vec<Marker>, CodecError>
{
    let lists = lists_of_goods(&required(read, GOODS_FILE)?);
    let mut shops = doors_to(read, &lists)?;
    let tuning = garages(read)?.into_iter().filter_map(|garage| {
        let (_, list) = TUNING_GARAGES.iter().find(|(name, _)| return *name == garage.id)?;
        return lists.contains(*list).then(|| return Marker::new(*list, garage.place));
    });
    shops.extend(tuning);
    return Ok(shops);
}

/// The names of the sections inside the section `shops`.
fn lists_of_goods(text: &[u8]) -> BTreeSet<String>
{
    const SHOPS: &str = "shops";
    let text = String::from_utf8_lossy(text);
    let mut open: Vec<String> = Vec::new();
    let mut lists = BTreeSet::new();
    for line in text.lines()
    {
        let mut words = line.split('#').next().unwrap_or("").split_whitespace();
        match words.next()
        {
            Some("section") =>
            {
                let name = words.next().unwrap_or("").to_ascii_lowercase();
                if matches!(open.as_slice(), [only] if only == SHOPS)
                {
                    lists.insert(name.clone());
                }
                open.push(name);
            }
            Some("end") =>
            {
                open.pop();
            }
            _ =>
            {}
        }
    }
    return lists;
}
