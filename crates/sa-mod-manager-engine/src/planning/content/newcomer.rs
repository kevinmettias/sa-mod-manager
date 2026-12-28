//! The files of a mod that is not on yet, beside those of the mods that are.

use super::{ContentEntry, ContentIndex, ModFile, is_mergeable_game_resource_file};
use std::collections::BTreeMap;

/// What the mod `id` would put into the game: a line for each of its `files` that
/// gets there, with the mods of `present` that bring the same one. A mod that joins
/// a profile comes last in its `order`, so it wins them unless a rule says otherwise;
/// one that the profile has already keeps its place.
pub fn entries_of_newcomer(present: Option<&ContentIndex>, id: &str, files: &[ModFile], order: &[String]) -> Vec<ContentEntry>
{
    let mut by_target: BTreeMap<String, &ContentEntry> = BTreeMap::new();
    // A loader finds a file by its name, in whichever folder of a mod it lies.
    let mut by_asset: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    let asset_of = |target: &str| {
        let is_looked_up = !is_mergeable_game_resource_file(target) && !crate::workspace::is_documentation_target(target);
        return present.filter(|_| return is_looked_up).and_then(|index| return index.loader_folders().virtual_asset(target));
    };
    for entry in present.into_iter().flat_map(|index| return &index.entries)
    {
        by_target.insert(entry.target.to_lowercase(), entry);
        if let Some(asset) = asset_of(&entry.target)
        {
            by_asset.entry(asset).or_default().extend(&entry.providers);
        }
    }
    return files
        .iter()
        .filter_map(|file| {
            let (target, category) = (file.target.clone()?, file.kind.clone()?);
            let same_place = by_target.get(&target.to_lowercase()).into_iter().flat_map(|entry| return &entry.providers);
            let same_asset = asset_of(&target).and_then(|asset| return by_asset.get(&asset)).into_iter().flatten().copied();
            let mut providers: Vec<String> = Vec::new();
            for other in same_place.chain(same_asset)
            {
                if !other.eq_ignore_ascii_case(id) && !providers.contains(other)
                {
                    providers.push(other.clone());
                }
            }
            providers.push(id.to_string());
            let place_of = |id: &str| return order.iter().position(|other| return other.eq_ignore_ascii_case(id));
            if place_of(id).is_some()
            {
                providers.sort_by_key(|id| return place_of(id));
            }
            let claims = by_target.get(&target.to_lowercase()).map_or_else(Vec::new, |entry| return entry.claims.clone());
            return Some(ContentEntry { target, category, providers, claims });
        })
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::planning::ContentCategories;

    fn entry(target: &str, providers: &[&str], categories: &ContentCategories) -> ContentEntry
    {
        return ContentEntry {
            target: target.to_string(),
            category: categories.kind_at("direct", target),
            providers: providers.iter().map(|id| return (*id).to_string()).collect(),
            claims: Vec::new(),
        };
    }

    #[test]
    fn a_newcomer_wins_what_it_shares_and_does_not_share_with_itself()
    {
        let root = crate::test_support::test_fixture_root("content-newcomer");
        std::fs::create_dir_all(&root).expect("create fixture");
        std::fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let categories = ContentCategories::of_game(&root);
        let entries = vec![
            entry("data/handling.cfg", &["cars", "roads"], &categories),
            entry("modloader/100_cars/turismo.dff", &["cars"], &categories),
            entry("modloader/100_cars/handling.cfg", &["cars"], &categories),
        ];
        let file = |target: Option<&str>| {
            return ModFile {
                path: target.unwrap_or("readme.txt").to_string(),
                bytes: 1,
                target: target.map(str::to_string),
                kind: target.map(|target| return categories.kind_at("direct", target)),
            };
        };
        let files = [
            file(Some("Data/Handling.cfg")),
            file(Some("modloader/100_roads/models/Turismo.dff")),
            file(Some("modloader/100_roads/handling.cfg")),
            file(None),
        ];
        let mut index = ContentIndex { entries, not_indexed: Vec::new(), categories: categories.clone() };
        let brought = entries_of_newcomer(Some(&index), "roads", &files, &[]);
        let told: Vec<(Vec<&str>, &str)> = brought
            .iter()
            .map(|entry| return (entry.providers.iter().map(String::as_str).collect(), entry.winner()))
            .collect();
        assert_eq!(told, [
            (vec!["cars", "roads"], "roads"),
            (vec!["cars", "roads"], "roads"),
            // The loader puts the lines of such a file together, whoever they are from.
            (vec!["roads"], "roads"),
        ]);
        assert!(entries_of_newcomer(None, "roads", &files, &[]).iter().all(|entry| return !entry.is_conflict()));

        // The profile has it already, before the other one; then a rule of the user names it.
        let order = ["roads", "cars"].map(str::to_string);
        let again = |index: &ContentIndex| {
            let brought = entries_of_newcomer(Some(index), "roads", &files, &order);
            return brought.first().map(|entry| return entry.winner().to_string());
        };
        assert_eq!(again(&index).as_deref(), Some("cars"));
        if let Some(entry) = index.entries.first_mut()
        {
            entry.claims = vec!["roads".to_string()];
        }
        assert_eq!(again(&index).as_deref(), Some("roads"));
        std::fs::remove_dir_all(&root).expect("clean up");
    }
}
