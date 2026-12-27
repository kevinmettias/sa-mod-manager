//! Tests for routing install-root kinds and target paths to their content categories.

use crate::prelude::FixtureValue;
use super::super::build_content_index;
use crate::prelude::*;
use super::*;

#[test]
fn kinds_and_paths_route_to_the_right_viewers()
{
    let base = env::temp_dir().join(format!(
        "sa-mod-manager-content-cat-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let m = base.join("mod");
    write_file(&m.join("cleo").join("script.cs"), "x");
    write_file(&m.join("asi").join("plugin.asi"), "x");
    write_file(&m.join("ml").join("car.dff"), "x");
    write_file(&m.join("direct").join("text").join("american.gxt"), "x");

    let mods = vec![IndexedMod {
        id: "mod".to_string(),
        skip_files: Vec::new(),
        source_root: m.clone(),
        roots: vec![
            install_root_fixture(TestInstallRoot { source: "cleo", target: "cleo", kind: "cleo" }),
            install_root_fixture(TestInstallRoot { source: "asi", target: ".", kind: "asi" }),
            install_root_fixture(TestInstallRoot { source: "ml", target: "modloader/mymod", kind: "modloader" }),
            install_root_fixture(TestInstallRoot { source: "direct", target: ".", kind: "direct" }),
        ],
    }];

    let index = build_content_index(Path::new("no-known-game"), &mods);
    let category_of = |target: &str| {
        index
            .entries
            .iter()
            .find(|entry| entry.target == target)
            .map(|entry| entry.category.clone())
    };
    assert_eq!(category_of("cleo/script.cs"), Some(ContentCategory::Cleo));
    assert_eq!(category_of("plugin.asi"), Some(ContentCategory::Asi));
    assert_eq!(
        category_of("modloader/mymod/car.dff"),
        Some(ContentCategory::ModLoader)
    );
    assert_eq!(
        category_of("text/american.gxt"),
        Some(ContentCategory::Text)
    );
    fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
}
