use super::super::schema::parse_world_map;
use super::*;

const MAP: &str = r#"
no_markers = "a sample"

[image]
source = { owner_file = true }

[transform]
image_y_down = true
"#;

fn icons(table: &str) -> Result<IconsSpec, AppError>
{
    let layout = parse_world_map(&format!("{MAP}\n[icons]\n{table}"))?;
    return Ok(layout.icons.expect("the map has icons"));
}

fn sample() -> IconsSpec
{
    return icons(
        r#"
codec = "demo.icons"
player = "arrow"
categories = { shops = "cart", jobs = "flag" }
people = { "Uncle Bob" = "letter_b" }
items = [ { icon = "gun", items = ["shops/arms-*"] }, { icon = "skull", items = ["jobs/last", "jobs/first"] } ]
"#,
    )
    .expect("the icons parse");
}

fn pictures(names: &[&str]) -> Icons
{
    let dot = || return MapImage { width: 1, height: 1, rgba: vec![255; 4] };
    return names.iter().map(|name| return ((*name).to_string(), dot())).collect();
}

fn texts(names: &[&str]) -> Vec<String>
{
    return names.iter().map(|name| return (*name).to_string()).collect();
}

#[test]
fn an_item_has_its_own_icon_then_that_of_who_gives_it_then_that_of_its_category()
{
    let spec = sample();
    let all = pictures(&["arrow", "cart", "flag", "letter_b", "gun", "skull"]);
    let icon = |category: &str, item: &str, person: Option<&str>| return spec.icon_of(&all, category, item, person);
    assert_eq!(icon("shops", "arms-1", Some("Uncle Bob")), Some("gun"));
    assert_eq!(icon("shops", "food-1", Some("Uncle Bob")), Some("letter_b"));
    assert_eq!(icon("shops", "food-1", Some("Someone else")), Some("cart"));
    assert_eq!(icon("jobs", "last", None), Some("skull"));
    assert_eq!(icon("hills", "last", None), None, "a category without an icon keeps its symbol");
}

#[test]
fn an_icon_the_game_does_not_have_gives_way_to_the_next_one_and_is_told()
{
    let spec = sample();
    let some = pictures(&["arrow", "cart", "letter_b", "skull"]);
    assert_eq!(spec.icon_of(&some, "shops", "arms-1", Some("Uncle Bob")), Some("letter_b"));
    assert_eq!(spec.icon_of(&some, "shops", "arms-1", None), Some("cart"));
    assert_eq!(spec.icon_of(&some, "jobs", "middle", None), None);
    assert_eq!(missing_icons(&spec, &some).as_deref(), Some("Icons this game does not have: flag, gun"));
    assert_eq!(missing_icons(&spec, &pictures(&["arrow", "cart", "flag", "letter_b", "gun", "skull"])), None);
}

#[test]
fn a_map_needs_no_icons_and_wrong_ones_are_refused()
{
    assert_eq!(parse_world_map(MAP).expect("a map without icons").icons, None);
    let bare = icons("codec = \"demo.icons\"").expect("only a codec");
    assert!(bare.names().is_empty() && bare.player.is_none());
    for (table, reason) in [
        ("codec = \"\"", "need a `codec`"),
        ("codec = \"demo.icons\"\nplayer = \"Arrow\"", "lower case"),
        ("codec = \"demo.icons\"\ncategories = { shops = \"\" }", "lower case"),
        ("codec = \"demo.icons\"\nitems = [{ icon = \"gun\", items = [] }]", "for no items"),
        ("codec = \"demo.icons\"\nsize = 3", "unknown field"),
    ]
    {
        let error = icons(table).expect_err("refused").to_string();
        assert!(error.contains(reason), "{table}: {error}");
    }
}

#[test]
fn what_the_package_does_not_have_is_named()
{
    let spec = sample();
    let items = texts(&["shops/arms-1", "jobs/first", "jobs/last"]);
    let people = texts(&["Uncle Bob"]);
    assert!(spec.unknown_names(&texts(&["shops", "jobs"]), Some(&items), Some(&people)).is_empty());
    assert_eq!(
        spec.unknown_names(&texts(&["shops"]), Some(&texts(&["shops/arms-1", "jobs/first"])), Some(&[])),
        ["the category `jobs`", "the person `Uncle Bob`", "the item `jobs/last`"]
    );
    assert!(spec.unknown_names(&texts(&["shops", "jobs"]), None, None).is_empty(), "what cannot be known here is not told");
}

/// The whole way, from the shipped table through the shipped module to the files of
/// an install, which are only read. A game takes part where its variable names one:
/// `SA_MOD_MANAGER_REAL_<PACKAGE>_ROOT`.
#[test]
fn the_installed_games_have_every_icon_the_packages_name()
{
    let packages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    for package in std::fs::read_dir(packages).expect("the packages").flatten()
    {
        let Ok(map) = std::fs::read_to_string(package.path().join("world-map.toml")) else
        {
            continue;
        };
        let Some(spec) = parse_world_map(&map).expect("the map parses").icons else
        {
            continue;
        };
        let package = package.file_name().to_string_lossy().into_owned();
        let variable = format!("SA_MOD_MANAGER_REAL_{}_ROOT", package.to_uppercase().replace('-', "_"));
        let Some(root) = std::env::var_os(&variable).map(PathBuf::from) else
        {
            eprintln!("real_data icons of {package}: skipped ({variable} is not set)");
            continue;
        };
        let icons = read_icons(&spec, &CodecSet::of_bundled(&package), &root).expect("the icons are read");
        eprintln!("real_data icons of {package}: {} of {}", icons.len(), spec.names().len());
        assert_eq!(missing_icons(&spec, &icons), None, "{package}");
    }
}

#[test]
fn a_drawing_stands_in_for_the_small_icon_and_leaves_a_large_one()
{
    let table = "codec = \"demo.icons\"\ncategories = { shops = \"cart\", jobs = \"flag\" }\n";
    let drawings = "[icons.drawings]\ncart = [{ color = \"#102030\", path = \"M 4 4 H 12 V 12 H 4 Z\" }]\n";
    let spec = icons(&format!("{table}{drawings}")).expect("the icons parse");
    let small = spec.drawn_anew(pictures(&["cart", "flag"]));
    assert_eq!(["cart", "flag"].map(|name| return small.get(name).map(|icon| return icon.width > 100)), [Some(true), Some(false)]);
    let large = MapImage { width: 64, height: 64, rgba: vec![255; 64 * 64 * 4] };
    let modded = spec.drawn_anew(Icons::from([("cart".to_string(), large)]));
    assert_eq!(modded.get("cart").map(|icon| return icon.width), Some(64), "a mod's own is seen");

    let strange = icons(&format!("{table}{}", drawings.replace("cart", "horse"))).expect_err("nothing has it");
    assert!(strange.to_string().contains("draw `horse`, which stands for nothing"), "{strange}");
    let wrong = icons(&format!("{table}{}", drawings.replace("M 4", "L 4"))).expect_err("no path");
    assert!(wrong.to_string().contains("draw `cart` with the path"), "{wrong}");
}
