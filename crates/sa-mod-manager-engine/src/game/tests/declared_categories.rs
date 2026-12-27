//! What a game's package says about its files holds for that game alone.

use crate::capabilities::package_store::{PackageOutcome, platform_packages};
use super::*;
use crate::model::ContentCategory;
use crate::planning::{IndexedMod, build_content_index};
use crate::prelude::FixtureValue;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};

/// Claims a pattern and an id the shipped shared categories have too.
const OWN_CATEGORIES: &str = r#"
[[category]]
id = "tables"
label = "Tables"
match_extensions = ["cfg"]

[[category]]
id = "audio"
label = "Sound banks"
match_extensions = ["bank"]
"#;

fn package<'a>(id: &'a str, capabilities: &'a [(&'a str, &'a str)]) -> StubGame<'a>
{
    return StubGame {
        id,
        operations: &["propose_operations"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities,
    };
}

/// The label of the category each file of one mod has in the game at `root`.
fn labels_in(root: &Path, mod_folder: &Path) -> BTreeMap<String, String>
{
    let whole_mod = crate::model::ModInstallRootJson {
        source: ".".to_string(),
        target: ".".to_string(),
        kind: "direct".to_string(),
        enabled: true,
        optional: false,
    };
    let mods = [IndexedMod {
        id: "sample".to_string(),
        skip_files: Vec::new(),
        source_root: mod_folder.to_path_buf(),
        roots: vec![whole_mod],
    }];
    return build_content_index(root, &mods)
        .entries
        .iter()
        .map(|entry| return (entry.target.clone(), entry.category.label()))
        .collect();
}

#[test]
fn a_games_own_categories_come_first_for_it_and_never_reach_another_game()
{
    let fixture = test_fixture_root("categories-per-game");
    let packages = fixture.join("packages");
    let own = [("content-categories", OWN_CATEGORIES)];
    for game in [package("alpha-game", &own), package("beta-game", &[])]
    {
        game.write(&packages);
        game.install(&fixture.join(game.id));
    }
    let mod_folder = fixture.join("sample");
    fs::create_dir_all(&mod_folder).fixture("create the mod");
    for file in ["settings.cfg", "voices.bank", "song.ogg"]
    {
        fs::write(mod_folder.join(file), file).fixture("write a file of the mod");
    }
    let loaded = AddedPackages::load(&packages);

    let alpha = labels_in(&fixture.join("alpha-game"), &mod_folder);
    let beta = labels_in(&fixture.join("beta-game"), &mod_folder);

    let shared = |id: &str| {
        return ContentCategory::from_str(id).fixture("a shipped shared category").label();
    };
    let label = |labels: &BTreeMap<String, String>, file: &str| {
        return labels.get(file).cloned().fixture("the index holds the file");
    };
    assert_eq!(label(&alpha, "settings.cfg"), "Tables", "its own rule comes before the shared one");
    assert_eq!(label(&alpha, "voices.bank"), "Sound banks");
    assert_ne!(label(&alpha, "song.ogg"), shared("audio"), "its own meaning of the id replaces the shared one");
    assert_eq!(label(&beta, "settings.cfg"), shared("data"), "another game keeps the shared rule");
    assert_eq!(label(&beta, "voices.bank"), shared("other"));
    assert_eq!(label(&beta, "song.ogg"), shared("audio"));
    drop(loaded);
    remove_fixture_tree(&fixture);
}

#[test]
fn shared_packages_that_claim_one_pattern_are_refused_and_a_game_that_does_is_not()
{
    let fixture = test_fixture_root("categories-shared-clash");
    let packages = fixture.join("packages");
    let category = |id: &str| {
        return format!("[[category]]\nid = \"{id}\"\nlabel = \"{id}\"\nmatch_extensions = [\"tbl\"]\n");
    };
    let (left, right, own) = (category("left-tables"), category("right-tables"), category("own-tables"));
    package("left-content", &[("content-categories", left.as_str())]).write_shared(&packages);
    package("right-content", &[("content-categories", right.as_str())]).write_shared(&packages);
    package("alpha-game", &[("content-categories", own.as_str())]).write(&packages);
    let loaded = AddedPackages::load(&packages);

    let set = platform_packages().fixture("the loaded packages");
    let refusal = |id: &str| {
        let record = set.records().iter().find(|record| return record.id == id).fixture("the package");
        return match &record.outcome
        {
            PackageOutcome::Rejected { reason } => Some(reason.clone()),
            _ => None,
        };
    };
    for (id, other) in [("left-content", "right-content"), ("right-content", "left-content")]
    {
        let reason = refusal(id).fixture("two shared packages contradict each other");
        assert!(reason.contains("`tbl`") && reason.contains(other), "{reason}");
    }
    assert_eq!(refusal("alpha-game"), None);
    drop(loaded);
    remove_fixture_tree(&fixture);
}
