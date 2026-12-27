use super::*;
use crate::package_store::load_packages;
use crate::test_support::test_fixture_root;

fn write_package(root: &Path, id: &str, manifest_lines: &str, files: &[(&str, &str)]) -> PathBuf
{
    let directory = root.join(id);
    fs::create_dir_all(&directory).expect("create package folder");
    let manifest = format!("id = \"{id}\"\nversion = \"1.0.0\"\ncontract = \"1.0-draft\"\nadapter = \"{id}\"\n{manifest_lines}\n");
    fs::write(directory.join("package.toml"), manifest).expect("write manifest");
    for (name, text) in files
    {
        fs::write(directory.join(name), text).expect("write package file");
    }
    return directory;
}

fn roots_under(root: &Path) -> PackageRoots
{
    return PackageRoots { configured: Vec::new(), installed: root.join("installed"), bundled: root.join("bundled") };
}

#[test]
fn every_package_that_comes_with_the_manager_passes_the_check()
{
    // This also keeps the list of functions the sandbox offers in step with
    // the modules that are built against it.
    let root = test_fixture_root("package-check-shipped");
    let shipped = crate::test_support::repository_root().join("packages");
    let roots = PackageRoots { bundled: shipped.clone(), ..roots_under(&root) };
    let mut modules = 0_usize;
    for entry in fs::read_dir(&shipped).expect("list the shipped packages")
    {
        let directory = entry.expect("package folder").path();
        if !directory.is_dir()
        {
            continue;
        }
        let check = check_package(&directory, &roots).expect("check the package");
        assert!(check.is_accepted(), "{}: {:#?}", directory.display(), check);
        assert_eq!(check.stops_loading, Vec::new(), "{}", directory.display());
        modules = modules.saturating_add(check.modules.len());
    }
    assert!(modules > 0, "no shipped package declares a module");
}

#[test]
fn all_that_is_wrong_with_a_package_is_reported_at_once()
{
    let root = test_fixture_root("package-check-every-reason");
    let directory = write_package(
        &root,
        "faulty",
        "capabilities = [\"discovery\", \"launch\", \"plugins\", \"variants\"]\ndepends = [\"elsewhere >= x\"]",
        &[
            ("discovery.toml", "[discovery]\nexecutables = 3\n"),
            ("launch.toml", "[launch\n"),
            ("hazards.toml", ""),
            (
                "plugins.toml",
                "[[plugin]]\nid = \"faulty.gone\"\nmodule = \"gone.wasm\"\ncontract = \"1.0\"\noperations = [\"diagnose\"]\n\n[[plugin]]\nid = \"faulty.outside\"\nmodule = \"../outside.wasm\"\ncontract = \"7.0\"\noperations = [\"diagnose\"]\n\n[[plugin]]\nid = \"faulty.empty\"\nmodule = \"empty.wasm\"\ncontract = \"1.0\"\noperations = [\"diagnose\"]\n\n[[plugin]]\nid = \"faulty.greedy\"\nmodule = \"greedy.wasm\"\ncontract = \"1.0\"\noperations = [\"diagnose\"]\n",
            ),
        ],
    );
    fs::write(root.join("outside.wasm"), wat::parse_str("(module)").expect("module")).expect("write module");
    fs::write(directory.join("empty.wasm"), wat::parse_str("(module)").expect("module")).expect("write module");
    let greedy = r#"(module
        (import "host" "delete_file" (func (param i32 i32) (result i32)))
        (memory (export "memory") 1)
        (func (export "alloc") (param i32) (result i32) (i32.const 0))
        (func (export "run") (param i32) (result i64) (i64.const 0)))"#;
    fs::write(directory.join("greedy.wasm"), wat::parse_str(greedy).expect("module")).expect("write module");

    let check = check_package(&directory, &roots_under(&root)).expect("check the package");
    assert!(!check.is_accepted());
    let reasons = check.reasons.join("\n");
    for expected in ["`variants` has no `variants.toml`", "`hazards.toml` is present", "discovery.toml", "launch.toml", "plugins.toml", "elsewhere >= x"]
    {
        assert!(reasons.contains(expected), "`{expected}` is missing from:\n{reasons}");
    }
    let modules: BTreeMap<&str, String> =
        check.modules.iter().map(|module| return (module.name.as_str(), module.problems.join("; "))).collect();
    for (name, expected) in [
        ("faulty.gone", "not in the package"),
        ("faulty.outside", "7.0"),
        ("faulty.outside", "outside"),
        ("faulty.empty", "`run`"),
        ("faulty.empty", "`memory`"),
        ("faulty.greedy", "delete_file"),
        ("faulty.greedy", "`run`"),
    ]
    {
        let problems = modules.get(name).expect("the module was checked");
        assert!(problems.contains(expected), "{name}: {problems}");
    }
}

#[test]
fn a_story_is_checked_against_the_items_of_the_checklist()
{
    let root = test_fixture_root("package-check-story");
    let progress = "[[category]]\nid = \"missions\"\nname = \"Missions\"\nstate = { array = \"missions\" }\nitem = [{ id = \"first\", name = \"First\" }]\n";
    let problem = |id: &str, capabilities: &str, files: &[(&str, &str)]| {
        let directory = write_package(&root, id, &format!("capabilities = [{capabilities}]"), files);
        return check_package(&directory, &roots_under(&root)).expect("check the package").reasons.join("\n");
    };
    let with_story = |id: &str, item: &str| {
        let story = format!("[[available]]\nitems = [\"{item}\"]\n");
        return problem(id, "\"progress\", \"story\"", &[("progress.toml", progress), ("story.toml", &story)]);
    };
    assert_eq!(with_story("sound", "missions/first"), "");
    let mistyped = with_story("mistyped", "missions/frist");
    assert!(mistyped.contains("story.toml") && mistyped.contains("missions/frist"), "{mistyped}");
    let alone = problem("alone", "\"story\"", &[("story.toml", "[[available]]\nitems = [\"missions/first\"]\n")]);
    assert!(alone.contains("needs a `progress.toml`"), "{alone}");
}

#[test]
fn the_layers_of_a_map_are_categories_of_the_checklist()
{
    let root = test_fixture_root("package-check-map");
    let progress = "[[category]]\nid = \"tags\"\nname = \"Tags\"\nstate = { array = \"tags\" }\nitem = [{ id = \"first\", name = \"First\" }]\n";
    let with_layer = |id: &str, category: &str| {
        let map = format!(
            "[image]\nsource = {{ codec = \"demo.map\", name = \"map\" }}\n[transform]\nimage_y_down = true\n\
             world_min = [-10.0, -10.0]\nworld_max = [10.0, 10.0]\n\
             [[layer]]\ncategory = \"{category}\"\nposition = {{ codec = \"demo.tags\" }}\n"
        );
        let files = [("progress.toml", progress), ("world-map.toml", map.as_str())];
        let directory = write_package(&root, id, "capabilities = [\"progress\", \"world-map\"]", &files);
        return check_package(&directory, &roots_under(&root)).expect("check the package").reasons.join("\n");
    };
    assert!(!with_layer("sound", "tags").contains("no category"));
    let mistyped = with_layer("mistyped", "tasg");
    assert!(mistyped.contains("no category tasg"), "{mistyped}");
}

#[test]
fn a_package_is_judged_with_the_packages_it_would_join()
{
    let root = test_fixture_root("package-check-together");
    let roots = roots_under(&root);
    let shared = [("hazards.toml", "")];
    write_package(&roots.bundled, "shared", "capabilities = [\"hazards\"]", &shared);
    write_package(
        &roots.bundled,
        "first-game",
        "capabilities = [\"discovery\"]\ndepends = [\"shared >= 1.0.0\"]",
        &[("discovery.toml", "[discovery]\nexecutables = [\"First.exe\"]\n")],
    );
    let downloads = root.join("downloads");

    let unmet = write_package(
        &downloads,
        "second-game",
        "capabilities = [\"discovery\"]\ndepends = [\"absent\", \"shared >= 2.0.0\"]",
        &[("discovery.toml", "[discovery]\nexecutables = [\"Second.exe\"]\n")],
    );
    let check = check_package(&unmet, &roots).expect("check the package");
    let reasons = check.reasons.join("\n");
    assert!(reasons.contains("depends on `absent`, which is not present"), "{reasons}");
    assert!(reasons.contains("loaded version is `1.0.0`"), "both unmet dependencies are named: {reasons}");

    // An older copy of a shared package keeps the game that needs it from loading.
    let older = write_package(&downloads, "shared", "capabilities = [\"hazards\"]", &shared);
    let manifest = fs::read_to_string(older.join("package.toml")).expect("manifest").replace("1.0.0", "0.9.0");
    fs::write(older.join("package.toml"), manifest).expect("write manifest");
    let check = check_package(&older, &roots).expect("check the package");
    assert!(check.is_accepted(), "{check:#?}");
    assert_eq!(check.current.map(|place| return place.source), Some(PackageSourceKind::Bundled));
    let lost: Vec<&str> = check.stops_loading.iter().map(|lost| return lost.id.as_str()).collect();
    assert_eq!(lost, ["first-game"]);
}

#[test]
fn a_package_does_not_load_when_what_it_depends_on_falls_over_its_own_dependency()
{
    let root = test_fixture_root("package-check-chain");
    let roots = roots_under(&root);
    write_package(&roots.bundled, "a-top", "capabilities = []\ndepends = [\"b-middle\"]", &[]);
    write_package(&roots.bundled, "b-middle", "capabilities = []\ndepends = [\"c-gone\"]", &[]);
    let packages = load_packages(&roots).expect("load the packages");
    let refusal = refusal_in(&packages, "a-top").expect("the package is refused");
    assert!(refusal.contains("depends on `b-middle`, which did not load"), "{refusal}");
}

#[test]
fn the_next_package_with_the_id_takes_over_when_the_installed_one_goes()
{
    let root = test_fixture_root("package-check-successor");
    let roots = roots_under(&root);
    let files = [("discovery.toml", "[discovery]\nexecutables = [\"Game.exe\"]\n")];
    write_package(&roots.installed, "game", "capabilities = [\"discovery\"]", &files);
    write_package(&roots.installed, "own", "capabilities = [\"hazards\"]", &[("hazards.toml", "")]);
    write_package(&roots.bundled, "game", "capabilities = [\"discovery\"]", &files);
    let (before, after) = packages_without("game", &roots).expect("judge the packages");
    let source_in = |packages: &PackageSet| {
        return packages.records().iter().find(|record| return record.id == "game").map(|record| return record.source);
    };
    assert_eq!(source_in(&before), Some(PackageSourceKind::Installed));
    assert_eq!(source_in(&after), Some(PackageSourceKind::Bundled));
    let (before, after) = packages_without("own", &roots).expect("judge the packages");
    let lost: Vec<String> = lost_packages(&before, &after).into_iter().map(|lost| return lost.id).collect();
    assert_eq!(lost, ["own"]);
}
