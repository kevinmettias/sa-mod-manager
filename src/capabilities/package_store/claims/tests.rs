//! A package somebody adds gives way to one that came with the program, and says why.

use super::super::{
    PACKAGE_CONTRACT, PACKAGE_MANIFEST_NAME, PackageRoots, PackageSet, load_packages,
};
use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::{remove_fixture_tree, test_fixture_root};

struct Sample<'a>
{
    id: &'a str,
    adapter: &'a str,
    depends: &'a str,
    /// Its capabilities, by name, with the text of the file of each.
    files: &'a [(&'a str, &'a str)],
}

impl Sample<'_>
{
    fn write(&self, root: &Path)
    {
        let directory = root.join(self.id);
        fs::create_dir_all(&directory).fixture("create the package");
        let capabilities: Vec<String> =
            self.files.iter().map(|(name, _)| return format!("\"{name}\"")).collect();
        let manifest = format!(
            "id = \"{}\"\nversion = \"1.0.0\"\ncontract = \"{PACKAGE_CONTRACT}\"\nadapter = \"{}\"\ndepends = [{}]\ncapabilities = [{}]\n",
            self.id,
            self.adapter,
            self.depends,
            capabilities.join(", ")
        );
        fs::write(directory.join(PACKAGE_MANIFEST_NAME), manifest).fixture("write the manifest");
        for (name, text) in self.files
        {
            let file = match *name
            {
                "package-shapes" => "shapes.toml".to_string(),
                "content-categories" => "categories.toml".to_string(),
                other => format!("{other}.toml"),
            };
            fs::write(directory.join(file), text).fixture("write a capability file");
        }
    }
}

fn roots(fixture: &Path) -> PackageRoots
{
    return PackageRoots {
        configured: vec![fixture.join("configured")],
        installed: fixture.join("installed"),
        bundled: fixture.join("bundled"),
    };
}

/// Why the package did not load, or `None` when it did.
fn refusal(set: &PackageSet, id: &str) -> Option<String>
{
    let record = set.records().iter().find(|record| return record.id == id).fixture("find the record");
    return match &record.outcome
    {
        PackageOutcome::Loaded(_) => None,
        PackageOutcome::Rejected { reason } => Some(reason.clone()),
        PackageOutcome::Skew { .. } => Some("contract skew".to_string()),
    };
}

fn game<'a>(id: &'a str, adapter: &'a str) -> Sample<'a>
{
    return Sample { id, adapter, depends: "", files: &[] };
}

#[test]
fn the_better_known_source_keeps_the_game_and_the_other_package_learns_what_to_do()
{
    let fixture = test_fixture_root("claims-game");
    let roots = roots(&fixture);
    game("shipped", "one-game").write(&roots.bundled);
    game("added", "one-game").write(&roots.installed);
    game("also-added", "other-game").write(&roots.installed);
    game("tried-out", "other-game").write(roots.configured.first().fixture("the configured root"));
    let set = load_packages(&roots).fixture("load the packages");

    assert_eq!(refusal(&set, "shipped"), None);
    assert_eq!(refusal(&set, "also-added"), None);
    let added = refusal(&set, "added").fixture("the added package gives way");
    assert!(added.contains("the bundled package `shipped` keeps it"), "{added}");
    assert!(added.contains("give the package the id `shipped` to replace that one"), "{added}");
    assert!(added.contains("depend on it"), "{added}");
    let tried_out = refusal(&set, "tried-out").fixture("the configured package gives way");
    assert!(tried_out.contains("the installed package `also-added` keeps it"), "{tried_out}");
    remove_fixture_tree(&fixture);
}

#[test]
fn two_packages_of_one_source_that_claim_one_game_are_both_refused()
{
    let fixture = test_fixture_root("claims-equal");
    let roots = roots(&fixture);
    game("left", "one-game").write(&roots.installed);
    game("right", "one-game").write(&roots.installed);
    Sample { id: "tweaks", adapter: "tweaks", depends: "\"left\"", files: &[] }
        .write(&roots.installed);
    let set = load_packages(&roots).fixture("load the packages");

    for id in ["left", "right"]
    {
        let reason = refusal(&set, id).fixture("both are refused");
        assert!(reason.contains("claimed by more than one loaded package"), "{reason}");
        assert!(!reason.contains("keeps it"), "{reason}");
    }
    let tweaks = refusal(&set, "tweaks").fixture("what builds on a refused package is refused");
    assert!(tweaks.contains("depends on `left`, which did not load"), "{tweaks}");
    remove_fixture_tree(&fixture);
}

#[test]
fn a_package_that_stands_in_for_a_bundled_one_keeps_only_what_that_one_had()
{
    let fixture = test_fixture_root("claims-override");
    let roots = roots(&fixture);
    game("shipped", "one-game").write(&roots.bundled);
    game("shipped-too", "other-game").write(&roots.bundled);
    game("shipped", "one-game").write(&roots.installed);
    game("added", "one-game").write(&roots.installed);
    let set = load_packages(&roots).fixture("load the packages");
    assert_eq!(refusal(&set, "shipped"), None, "the replacement keeps the game of the bundled one");
    assert!(refusal(&set, "added").is_some());

    game("shipped", "other-game").write(&roots.installed);
    let set = load_packages(&roots).fixture("load the packages again");
    assert_eq!(refusal(&set, "shipped-too"), None, "a replacement takes no other bundled game");
    assert!(refusal(&set, "shipped").is_some());
    remove_fixture_tree(&fixture);
}

/// One capability file for the bundled package and one for the added package, which claim one thing.
const CLAIMS: &[(&str, &str, &str)] = &[
    (
        "components",
        "[[component]]\nid = \"tool\"\nprefixes = [\"tool-\"]\n",
        "[[component]]\nid = \"tool\"\nprefixes = [\"other-\"]\n",
    ),
    (
        "components",
        "[[component]]\nid = \"tool\"\nprefixes = [\"tool-\"]\n",
        "[[component]]\nid = \"other\"\nprefixes = [\"tool-\"]\n",
    ),
    (
        "package-shapes",
        "[[shape]]\nid = \"one\"\nlabel = \"One\"\nrule = \"any-extension\"\nextensions = [\"one\"]\n",
        "[[shape]]\nid = \"two\"\nlabel = \"Two\"\nrule = \"any-extension\"\nextensions = [\"one\"]\n",
    ),
    (
        "package-shapes",
        "[[shape]]\nid = \"one\"\nlabel = \"One\"\nrule = \"fallback\"\n",
        "[[shape]]\nid = \"two\"\nlabel = \"Two\"\nrule = \"fallback\"\n",
    ),
    (
        "content-categories",
        "[[category]]\nid = \"one\"\nlabel = \"One\"\nmatch_extensions = [\"one\"]\n",
        "[[category]]\nid = \"two\"\nlabel = \"Two\"\nmatch_extensions = [\"one\"]\n",
    ),
    (
        "dependencies",
        "[[dependency]]\nid = \"tool\"\nname = \"Tool\"\nfiles = [\"tool\"]\n",
        "[[dependency]]\nid = \"tool\"\nname = \"Tool\"\nfiles = [\"other\"]\n",
    ),
];

#[test]
fn an_added_package_takes_nothing_from_a_bundled_one()
{
    for (capability, shipped, added) in CLAIMS
    {
        let fixture = test_fixture_root("claims-each");
        let roots = roots(&fixture);
        Sample { files: &[(*capability, *shipped)], ..game("shipped", "shipped") }
            .write(&roots.bundled);
        Sample { files: &[(*capability, *added)], ..game("added", "added") }.write(&roots.installed);
        let set = load_packages(&roots).fixture("load the packages");

        assert_eq!(refusal(&set, "shipped"), None, "{capability}: {added}");
        let reason = refusal(&set, "added").fixture("the added package gives way");
        assert!(
            reason.contains("the bundled package `shipped` keeps it"),
            "{capability}: {reason}"
        );
        remove_fixture_tree(&fixture);
    }
}
