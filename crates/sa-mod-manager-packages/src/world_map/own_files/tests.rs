use super::*;
use crate::world_map::explored::ExploredSpec;
use crate::world_map::schema::parse_world_map;

const PACKAGE_MAP: &str = r#"
no_markers = "the places are encrypted"

[image]
source = { codec = "demo.map" }

[transform]
image_y_down = true
calibration = [
    { world = [0.0, 0.0], pixel = [0.0, 0.0] },
    { world = [10.0, -10.0], pixel = [100.0, 100.0] },
]
"#;

const PICTURE_SIDE: u32 = 4;

fn game_with(name: &str, map_file: &str) -> PathBuf
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| return duration.as_nanos());
    let root = std::env::temp_dir().join(format!("sa-mod-manager-own-map-{name}-{}-{nanos}", std::process::id()));
    let path = own_map_path(&root);
    fs::create_dir_all(path.parent().expect("the map file has a folder")).expect("create the map folder");
    fs::write(&path, map_file).expect("write the map file");
    return root;
}

fn no_other_install(_: &Path) -> Vec<PathBuf>
{
    return Vec::new();
}

/// One other install, which has the file it is asked for.
fn only(install: &Path) -> impl Fn(&Path) -> Vec<PathBuf>
{
    return |file| {
        assert!(install.join(file).is_file(), "{} is asked for", file.display());
        return vec![install.to_path_buf()];
    };
}

fn applied(name: &str, map_file: &str) -> (PathBuf, WorldMapLayout)
{
    let root = game_with(name, map_file);
    let mut layout = parse_world_map(PACKAGE_MAP).expect("the package map parses");
    apply_own_files(&root, &no_other_install, &mut layout);
    return (root, layout);
}

#[test]
fn own_places_give_markers_to_a_map_that_had_none()
{
    let (root, layout) = applied(
        "places",
        "[[layer]]\ncategory = \"scraps\"\npositions = [[1.5, 2.0], [-3.0, 4.0]]\n",
    );
    assert_eq!(
        layout.layers,
        [LayerSpec {
            category: "scraps".to_string(),
            positions: PositionSource::Own(vec![
                MarkerPosition { id: None, world: [1.5, 2.0], ..MarkerPosition::default() },
                MarkerPosition { id: None, world: [-3.0, 4.0], ..MarkerPosition::default() },
            ]),
            ids: IdsOf::Items,
            is_shared: false,
            chosen_by: None,
        }]
    );
    assert!(layout.notes.is_empty(), "the reason for no markers is gone: {:?}", layout.notes);
    assert!(matches!(layout.image, ImageSource::Codec { .. }), "the game's own picture stays");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn own_places_take_the_place_of_a_layer_without_positions()
{
    let package = r#"
no_markers = "the places are in the scripts"

[image]
source = { codec = "demo.map" }

[transform]
image_y_down = true
calibration = [
    { world = [0.0, 0.0], pixel = [0.0, 0.0] },
    { world = [10.0, -10.0], pixel = [100.0, 100.0] },
]

[[layer]]
category = "photos"
no_positions = "the animals roam the whole country"
"#;
    let mut layout = parse_world_map(package).expect("the package map parses");
    assert_eq!(
        layout.layers,
        [LayerSpec {
            category: "photos".to_string(),
            positions: PositionSource::NoPositions("the animals roam the whole country".to_string()),
            ids: IdsOf::Items,
            is_shared: false,
            chosen_by: None,
        }]
    );
    let root = game_with("no-positions", "[[layer]]\ncategory = \"photos\"\npositions = [[1.5, 2.0]]\n");
    apply_own_files(&root, &no_other_install, &mut layout);
    assert_eq!(
        layout.layers,
        [LayerSpec {
            category: "photos".to_string(),
            positions: PositionSource::Own(vec![MarkerPosition { id: None, world: [1.5, 2.0], ..MarkerPosition::default() }]),
            ids: IdsOf::Items,
            is_shared: false,
            chosen_by: None,
        }]
    );
    assert!(layout.notes.is_empty(), "the reason for no markers is gone: {:?}", layout.notes);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn own_places_can_name_their_items()
{
    let (root, layout) = applied(
        "named-places",
        "[[layer]]\ncategory = \"scraps\"\nshared = true\nplaces = { \"b\" = [1.5, 2.0], \"a\" = [-3.0, 4.0] }\n",
    );
    assert_eq!(
        layout.layers,
        [LayerSpec {
            category: "scraps".to_string(),
            positions: PositionSource::Own(vec![
                MarkerPosition { id: Some("a".to_string()), world: [-3.0, 4.0], ..MarkerPosition::default() },
                MarkerPosition { id: Some("b".to_string()), world: [1.5, 2.0], ..MarkerPosition::default() },
            ]),
            ids: IdsOf::Items,
            is_shared: true,
            chosen_by: None,
        }]
    );
    let _ = fs::remove_dir_all(root);
}

#[test]
fn own_places_can_say_where_each_item_ends()
{
    let (root, layout) = applied(
        "ends",
        "[[layer]]\ncategory = \"jumps\"\npositions = [[1.5, 2.0], [-3.0, 4.0]]\nends = [[9.0, 2.0], [-3.0, 8.0]]\n",
    );
    let [LayerSpec { positions: PositionSource::Own(positions), .. }] = layout.layers.as_slice() else
    {
        panic!("one layer: {:?}", layout.layers);
    };
    let ends: Vec<_> = positions.iter().map(|position| return position.end).collect();
    assert_eq!(ends, [Some([9.0, 2.0]), Some([-3.0, 8.0])]);
    let _ = fs::remove_dir_all(root);

    for (name, places) in [("too-few", "positions = [[1.5, 2.0], [-3.0, 4.0]]"), ("by-id", "places = { \"a\" = [-3.0, 4.0] }")]
    {
        let (root, layout) = applied(name, &format!("[[layer]]\ncategory = \"jumps\"\n{places}\nends = [[9.0, 2.0]]\n"));
        assert!(layout.layers.is_empty() && layout.notes.iter().any(|note| return note.contains("`ends`")), "{:?}", layout.notes);
        let _ = fs::remove_dir_all(root);
    }
}

#[test]
fn own_areas_name_the_districts_of_a_game_that_gives_none()
{
    let (root, layout) = applied(
        "areas",
        "[[area]]\nname = \"Harbour\"\noutline = [[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]]\n",
    );
    let harbour = NamedArea { name: "Harbour".to_string(), region: None, outline: vec![[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]] };
    assert_eq!(layout.areas, Some(AreaSource::Own(vec![harbour])));
    assert!(!layout.notes.is_empty(), "areas are no markers, so the reason for none stays");
    let _ = fs::remove_dir_all(root);
}

/// A game with a picture of the user's that shows more than the game's own map.
fn game_with_picture(name: &str) -> PathBuf
{
    let root = game_with(name, "[picture]\nfile = \"map.png\"\nworld_min = [-10.0, -20.0]\nworld_max = [10.0, 20.0]\n");
    image::RgbaImage::from_pixel(PICTURE_SIDE, PICTURE_SIDE, image::Rgba([10, 20, 30, 255]))
        .save(own_map_path(&root).with_file_name("map.png"))
        .expect("write the picture");
    return root;
}

#[test]
fn the_squares_the_player_has_seen_stay_where_they_are_in_the_world()
{
    let root = game_with_picture("squares");
    let map = r#"
no_markers = "the places are encrypted"

[image]
source = { codec = "demo.map" }

[transform]
image_y_down = true
world_min = [-3.0, -4.0]
world_max = [3.0, 4.0]

[explored]
array = "squares"
field = "seen"
grid = [2, 2]
"#;
    let mut layout = parse_world_map(map).expect("the package map parses");
    apply_own_files(&root, &no_other_install, &mut layout);
    assert_eq!(layout.transform.bounds, Some(([-10.0, -20.0], [10.0, 20.0])), "the picture shows more");
    let Some(ExploredSpec::Squares(squares)) = layout.explored else
    {
        panic!("the map has squares");
    };
    assert_eq!(squares.world, ([-3.0, -4.0], [3.0, 4.0]));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_own_picture_replaces_the_games_and_drops_its_pixel_pairs()
{
    let root = game_with_picture("picture");
    let mut layout = parse_world_map(PACKAGE_MAP).expect("the package map parses");
    apply_own_files(&root, &no_other_install, &mut layout);
    let ImageSource::OwnerFile(Some(path)) = &layout.image else
    {
        panic!("the picture is the user's: {:?}", layout.image);
    };
    assert!(layout.transform.calibration.is_empty());
    assert_eq!(layout.transform.bounds, Some(([-10.0, -20.0], [10.0, 20.0])));
    assert_eq!(layout.notes.len(), 1, "the map still has no markers and says why");

    let (picture, identity) = load_own_picture(path).expect("the picture loads");
    assert_eq!((picture.width, picture.height), (PICTURE_SIDE, PICTURE_SIDE));
    assert!(picture.rgba.starts_with(&[10, 20, 30, 255]));
    assert!(!identity.is_empty());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn the_world_seen_from_above_lies_under_an_own_picture_too()
{
    let root = game_with_picture("above");
    let map = PACKAGE_MAP.replace("codec = \"demo.map\" }", "codec = \"demo.map\" }\nsatellite = { codec = \"demo.world\" }");
    let mut layout = parse_world_map(&map).expect("the package map parses");
    apply_own_files(&root, &no_other_install, &mut layout);
    let satellite = layout.satellite.expect("the game's world is as it was");
    assert_eq!((satellite.codec.as_str(), satellite.transform.bounds), ("demo.world", Some(([-10.0, -20.0], [10.0, 20.0]))));
    assert!(satellite.transform.calibration.is_empty());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_own_picture_that_does_not_load_leaves_the_games_and_the_places_of_the_file()
{
    let package = parse_world_map(PACKAGE_MAP).expect("the package map parses");
    let map_file = "[picture]\nfile = \"map.png\"\n\n[[layer]]\ncategory = \"scraps\"\npositions = [[1.5, 2.0]]\n";
    let root = game_with("no-picture", map_file);
    for written in [None, Some(b"no picture at all")]
    {
        if let Some(bytes) = written
        {
            fs::write(own_map_path(&root).with_file_name("map.png"), bytes).expect("write a file that is no picture");
        }
        let mut layout = package.clone();
        apply_own_files(&root, &no_other_install, &mut layout);
        assert_eq!(layout.image, package.image);
        assert_eq!(layout.transform, package.transform, "the game's picture keeps its own pairs");
        assert_eq!(layout.layers.len(), 1, "the places count");
        let note = layout.notes.last().expect("a note");
        assert!(note.contains("map.png"), "{note}");
    }
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_own_map_file_that_cannot_be_used_changes_nothing_and_says_why()
{
    let package = parse_world_map(PACKAGE_MAP).expect("the package map parses");
    for (name, map_file, reason) in [
        ("syntax", "[[layer]\n", "was not used"),
        ("folder", "[picture]\nfile = \"../map.png\"\n", "same folder"),
        ("area", "[picture]\nfile = \"map.png\"\nworld_min = [1.0, 1.0]\n", "world_max"),
        ("neither", "[[layer]]\ncategory = \"a\"\n", "either `positions` or `places`"),
        ("both", "[[layer]]\ncategory = \"a\"\npositions = []\nplaces = {}\n", "either `positions` or `places`"),
        ("number", "[[layer]]\ncategory = \"a\"\npositions = [[nan, 1.0]]\n", "no number"),
        ("outline", "[[area]]\nname = \"Harbour\"\noutline = [[0.0, 0.0], [1.0, 0.0]]\n", "3 corners"),
        ("twice", "[[layer]]\ncategory = \"a\"\npositions = []\n[[layer]]\ncategory = \"a\"\npositions = []\n", "twice"),
    ]
    {
        let (root, layout) = applied(name, map_file);
        assert_eq!(layout.image, package.image, "{name}");
        assert_eq!(layout.layers, package.layers, "{name}");
        assert_eq!(layout.transform, package.transform, "{name}");
        let note = layout.notes.last().expect("a note");
        assert!(note.contains(reason), "{name}: {note}");
        let _ = fs::remove_dir_all(root);
    }
}

const OTHER_PLACES: &str = "[picture]\nfile = \"map.png\"\n\n[[layer]]\ncategory = \"scraps\"\npositions = [[1.5, 2.0]]\n";

#[test]
fn a_folder_without_a_file_takes_the_places_of_another_install()
{
    let other = game_with("other-install", OTHER_PLACES);
    let bare = other.join("bare");
    let mut layout = parse_world_map(PACKAGE_MAP).expect("the package map parses");
    let own_picture = layout.image.clone();
    apply_own_files(&bare, &only(&other), &mut layout);
    assert_eq!(layout.layers.iter().map(|layer| return layer.category.as_str()).collect::<Vec<_>>(), ["scraps"]);
    assert_eq!(layout.image, own_picture, "the picture stays with its folder");
    let [note] = layout.notes.as_slice() else
    {
        panic!("one note says where the places come from: {:?}", layout.notes);
    };
    assert!(note.contains("your other install") && note.contains(&other.display().to_string()), "{note}");
    fs::remove_dir_all(&other).expect("clean up");
}

#[test]
fn a_package_with_layers_without_positions_still_borrows_the_places_of_another_install()
{
    let package = r#"
no_markers = "the places are encrypted"

[image]
source = { codec = "demo.map" }

[transform]
image_y_down = true
calibration = [
    { world = [0.0, 0.0], pixel = [0.0, 0.0] },
    { world = [10.0, -10.0], pixel = [100.0, 100.0] },
]

[[layer]]
category = "photos"
no_positions = "the animals roam the whole country"
"#;
    let other = game_with("other-no-positions", OTHER_PLACES);
    let bare = other.join("bare");
    let mut layout = parse_world_map(package).expect("the package map parses");
    apply_own_files(&bare, &only(&other), &mut layout);
    let categories: Vec<&str> = layout.layers.iter().map(|layer| return layer.category.as_str()).collect();
    assert_eq!(categories, ["photos", "scraps"], "the borrowed places are added beside the package's unplaced layer");
    let scraps = layout.layers.iter().find(|layer| return layer.category == "scraps").expect("the borrowed layer");
    assert!(matches!(scraps.positions, PositionSource::Own(_)));
    let [note] = layout.notes.as_slice() else
    {
        panic!("one note says where the places come from: {:?}", layout.notes);
    };
    assert!(note.contains("your other install"), "{note}");
    fs::remove_dir_all(&other).expect("clean up");
}

#[test]
fn the_places_of_the_package_and_of_the_own_file_come_first()
{
    let other = game_with("other-not-needed", OTHER_PLACES);
    let own = game_with("own-file", "[[layer]]\ncategory = \"letters\"\npositions = [[3.0, 4.0]]\n");
    let categories = |root: &Path, layout: &mut WorldMapLayout| {
        apply_own_files(root, &only(&other), layout);
        return layout.layers.iter().map(|layer| return layer.category.clone()).collect::<Vec<_>>();
    };
    let mut layout = parse_world_map(PACKAGE_MAP).expect("the package map parses");
    assert_eq!(categories(&own, &mut layout), ["letters"]);
    // Now it stands for a package with places of its own.
    layout.notes.clear();
    assert_eq!(categories(&own.join("bare"), &mut layout), ["letters"]);
    assert!(layout.notes.is_empty(), "{:?}", layout.notes);
    for root in [other, own]
    {
        fs::remove_dir_all(&root).expect("clean up");
    }
}

#[test]
fn a_file_with_only_a_picture_or_with_a_mistake_leaves_the_borrowed_places()
{
    let other = game_with("other-beside-own", OTHER_PLACES);
    for (own_file, reason) in [("[picture]\nfile = \"missing.png\"\n", "the game's own picture"), ("[[layer]]\nno_such_field = 1\n", "was not used")]
    {
        let own = game_with("own-without-places", own_file);
        let mut layout = parse_world_map(PACKAGE_MAP).expect("the package map parses");
        apply_own_files(&own, &only(&other), &mut layout);
        assert_eq!(layout.layers.len(), 1);
        assert!(layout.notes.iter().any(|note| return note.contains("your other install")), "{:?}", layout.notes);
        assert!(layout.notes.iter().any(|note| return note.contains(reason)), "{:?}", layout.notes);
        fs::remove_dir_all(&own).expect("clean up");
    }
    fs::remove_dir_all(&other).expect("clean up");
}

#[test]
fn a_broken_file_of_another_install_is_named()
{
    let other = game_with("other-broken", "[[layer]]\nno_such_field = 1\n");
    let mut layout = parse_world_map(PACKAGE_MAP).expect("the package map parses");
    apply_own_files(&other.join("bare"), &only(&other), &mut layout);
    assert!(layout.layers.is_empty());
    assert!(layout.notes.iter().any(|note| return note.contains("your other install") && note.contains("was not used")), "{:?}", layout.notes);
    fs::remove_dir_all(&other).expect("clean up");
}

const PLACES: &str = "\n[[places]]\nname = \"Weapons\"\nlisted_under = \"Pickups\"\n";

#[test]
fn places_that_are_no_items_go_to_those_of_the_package_with_their_name()
{
    let root = game_with(
        "spots",
        "[[places]]\nname = \"Weapons\"\nspots = [{ at = [1.0, 2.0], name = \"Pistol\", note = \"On the roof\" }, { at = [3.0, 4.0] }]\n\
         [[places]]\nname = \"Hats\"\nspots = [{ at = [5.0, 6.0] }]\n",
    );
    let mut layout = parse_world_map(&format!("{PACKAGE_MAP}{PLACES}")).expect("a kind without a codec parses");
    assert!(layout.useful_places.iter().all(|places| return places.own.is_empty() && places.codec.is_none()));
    apply_own_files(&root, &no_other_install, &mut layout);
    let pistol = UsefulPlace { name: Some("Pistol".to_string()), note: Some("On the roof".to_string()), ..UsefulPlace::at([1.0, 2.0], None) };
    let own: Vec<&[UsefulPlace]> = layout.useful_places.iter().map(|places| return places.own.as_slice()).collect();
    assert_eq!(own, [[pistol, UsefulPlace::at([3.0, 4.0], None)].as_slice()]);
    assert!(layout.notes.iter().any(|note| return note.contains("called `Hats`")), "{:?}", layout.notes);
    fs::remove_dir_all(&root).expect("clean up");
}

#[test]
fn a_spot_without_a_place_or_with_an_empty_name_leaves_the_whole_file_out()
{
    for (name, spots, word) in [("none", "[]", "need `spots`"), ("blank", "[{ at = [1.0, 2.0], name = \" \" }]", "empty name")]
    {
        let root = game_with(name, &format!("[[places]]\nname = \"Weapons\"\nspots = {spots}\n"));
        let mut layout = parse_world_map(&format!("{PACKAGE_MAP}{PLACES}")).expect("parses");
        apply_own_files(&root, &no_other_install, &mut layout);
        assert!(layout.notes.iter().any(|note| return note.contains("was not used") && note.contains(word)), "{:?}", layout.notes);
        fs::remove_dir_all(&root).expect("clean up");
    }
}
