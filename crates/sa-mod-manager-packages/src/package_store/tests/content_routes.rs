//! Where content of each kind goes: the routes of a game, of the package it builds on, and of one
//! from before there were routes.

use super::*;

fn placement(text: &str) -> Result<PlacementSpec, String>
{
    let root = temp_root("content-routes");
    let file = root.join("placement.toml");
    fs::create_dir_all(&root).expect("create fixture");
    fs::write(&file, text).expect("write fixture");
    let spec = parse_placement_spec(&file);
    fs::remove_dir_all(&root).expect("remove fixture");
    return spec;
}

fn destination_for(spec: &PlacementSpec, route: &str) -> Option<String>
{
    let route = DestinationId::parse(route).expect("a kind of content is an id");
    return spec.destination_of_route(&route).map(|destination| return destination.to_string());
}

#[test]
fn a_kind_of_content_goes_where_the_game_says()
{
    let spec = placement("[destinations]\nparts = \"bin\"\nscript = \"lua\"\n\n[routes]\nplugin = \"parts\"\n")
        .expect("the placement file is valid");
    assert_eq!(destination_for(&spec, "plugin").as_deref(), Some("parts"));
    assert_eq!(destination_for(&spec, "script").as_deref(), Some("script"), "a destination of that name needs no route");
    assert_eq!(destination_for(&spec, "mod-content"), None, "the game says nothing about it");
}

#[test]
fn a_package_from_before_routes_keeps_its_destinations()
{
    let spec = placement("[destinations]\nmodloader = \"Mods/{package}\"\nasi = \"plugins\"\n")
        .expect("the placement file is valid");
    assert_eq!(destination_for(&spec, "mod-content").as_deref(), Some("modloader"));
    assert_eq!(destination_for(&spec, "plugin").as_deref(), Some("asi"));
    assert_eq!(destination_for(&spec, "script"), None);
}

#[test]
fn a_route_must_name_a_destination()
{
    for wrong in ["[destinations]\n\n[routes]\nplugin = 3\n", "routes = \"plugin\"\n\n[destinations]\n"]
    {
        let reason = placement(wrong).expect_err("the route is refused");
        assert!(reason.contains("route"), "{reason}");
    }
}

#[test]
fn every_bundled_game_routes_only_to_destinations_it_has()
{
    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let set = load_packages(&PackageRoots {
        configured: Vec::new(),
        installed: bundled.join("none"),
        bundled,
    })
    .expect("the bundled packages load");
    let mut games = 0usize;
    for record in set.records()
    {
        let Some(placement) = set.resolved(&record.id).filter(LoadedPackage::is_game_package).and_then(|game| return game.placement)
        else
        {
            continue;
        };
        games = games.saturating_add(1);
        assert!(!placement.routes.is_empty(), "{} says nothing about shared content", record.id);
        for (route, destination) in &placement.routes
        {
            assert!(
                placement.destinations.contains_key(destination),
                "{}: `{route}` goes to `{destination}`, which it has no folder for",
                record.id
            );
        }
        for (alias, destination) in &placement.destination_aliases
        {
            assert!(
                placement.destinations.contains_key(destination),
                "{}: records with `{alias}` lead to `{destination}`, which it has no folder for",
                record.id
            );
        }
    }
    assert!(games > 1, "the bundled games were not found");
}
