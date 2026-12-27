use super::*;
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

fn applied(name: &str, map_file: &str) -> (PathBuf, WorldMapLayout)
{
    let root = game_with(name, map_file);
    let mut layout = parse_world_map(PACKAGE_MAP).expect("the package map parses");
    apply_own_files(&root, &mut layout);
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
                MarkerPosition { id: None, world: [1.5, 2.0] },
                MarkerPosition { id: None, world: [-3.0, 4.0] },
            ]),
            is_shared: false,
        }]
    );
    assert!(layout.notes.is_empty(), "the reason for no markers is gone: {:?}", layout.notes);
    assert!(matches!(layout.image, ImageSource::Codec { .. }), "the game's own picture stays");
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
                MarkerPosition { id: Some("a".to_string()), world: [-3.0, 4.0] },
                MarkerPosition { id: Some("b".to_string()), world: [1.5, 2.0] },
            ]),
            is_shared: true,
        }]
    );
    let _ = fs::remove_dir_all(root);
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
    apply_own_files(&root, &mut layout);
    assert_eq!(layout.transform.bounds, Some(([-10.0, -20.0], [10.0, 20.0])), "the picture shows more");
    assert_eq!(layout.explored.map(|spec| return spec.world), Some(([-3.0, -4.0], [3.0, 4.0])));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_own_picture_replaces_the_games_and_drops_its_pixel_pairs()
{
    let root = game_with_picture("picture");
    let mut layout = parse_world_map(PACKAGE_MAP).expect("the package map parses");
    apply_own_files(&root, &mut layout);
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
        apply_own_files(&root, &mut layout);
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
