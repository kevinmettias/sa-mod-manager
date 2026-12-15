use super::cache::{TileCache, source_identity_for_file};
use super::schema::parse_world_map;
use super::transform::MapTransform;
use super::watcher::SaveWatcher;
use crate::prelude::*;

fn temp_root(name: &str) -> PathBuf
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-world-map-{name}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("create test root");
    return root;
}

fn close(actual: [f64; 2], expected: [f64; 2]) -> bool
{
    let dx = (actual[0] - expected[0]).abs();
    let dy = (actual[1] - expected[1]).abs();
    return dx <= 1e-6 && dy <= 1e-6;
}

const BOUNDS_LAYOUT: &str = r#"
[image]
source = { owner_file = true }

[transform]
world_min = [-1000.0, -1000.0]
world_max = [1000.0, 1000.0]
image_y_down = true
calibration = []

[[layer]]
category = "tags"
position = { codec = "demo.positions" }
"#;

const CALIBRATION_LAYOUT: &str = r#"
[image]
source = { codec = "demo.radar", grid = [4, 4] }

[transform]
world_min = [0.0, 0.0]
world_max = [100.0, 100.0]
image_y_down = false
calibration = [
    { world = [0.0, 0.0], pixel = [10.0, 20.0] },
    { world = [100.0, 0.0], pixel = [210.0, 20.0] },
    { world = [0.0, 100.0], pixel = [10.0, 120.0] },
]

[[layer]]
category = "tags"
position = { codec = "demo.positions" }
"#;

#[test]
fn world_map_transform_bounds_and_round_trips_literal_points()
{
    let layout = parse_world_map(BOUNDS_LAYOUT).expect("bounds layout parses");
    let transform = MapTransform::fit(&layout.transform, 200.0, 100.0).expect("fit bounds");
    assert!(close(transform.world_to_pixel([0.0, 0.0]), [100.0, 50.0]));
    assert!(close(transform.world_to_pixel([-1000.0, -1000.0]), [0.0, 100.0]));
    assert!(close(transform.world_to_pixel([1000.0, 1000.0]), [200.0, 0.0]));
    assert!(close(
        transform.pixel_to_world([0.0, 100.0]).expect("invert"),
        [-1000.0, -1000.0]
    ));
    let point = [250.0, -375.0];
    let pixel = transform.world_to_pixel(point);
    assert!(close(transform.pixel_to_world(pixel).expect("invert"), point));
}

#[test]
fn world_map_transform_fits_calibration_and_round_trips_literal_points()
{
    let layout = parse_world_map(CALIBRATION_LAYOUT).expect("calibration layout parses");
    let transform = MapTransform::fit(&layout.transform, 999.0, 999.0).expect("fit calibration");
    assert!(close(transform.world_to_pixel([50.0, 50.0]), [110.0, 70.0]));
    assert!(close(transform.world_to_pixel([25.0, 80.0]), [60.0, 100.0]));
    let point = [12.5, 87.25];
    let pixel = transform.world_to_pixel(point);
    assert!(close(transform.pixel_to_world(pixel).expect("invert"), point));
}

#[test]
fn world_map_tile_cache_key_changes_when_the_source_file_changes()
{
    let root = temp_root("cache");
    let source = root.join("owner.png");
    fs::write(&source, b"first image bytes").expect("write source");
    let first_identity = source_identity_for_file(&source).expect("first identity");
    let first_cache = TileCache::for_source_file(&root, &source).expect("first cache");

    fs::write(&source, b"second image bytes").expect("edit source");
    let second_identity = source_identity_for_file(&source).expect("second identity");
    let second_cache = TileCache::for_source_file(&root, &source).expect("second cache");

    assert_ne!(first_identity, second_identity);
    assert_ne!(first_cache.root(), second_cache.root());
    assert!(second_cache.root().starts_with(root.join(".sa-mod-manager").join("cache").join("map")));

    let tile = second_cache
        .store_tile(0, 1, 2, b"tile-bytes")
        .expect("store tile");
    assert!(tile.is_file());
    assert_eq!(
        second_cache.load_tile(0, 1, 2).expect("load tile"),
        Some(b"tile-bytes".to_vec())
    );
    assert_eq!(second_cache.load_tile(0, 9, 9).expect("missing tile"), None);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_waits_for_the_write_debounce()
{
    let root = temp_root("watch");
    let watched = root.join("saves");
    fs::create_dir_all(&watched).expect("create watched folder");
    let save = watched.join("save-1.bin");
    fs::write(&save, b"original").expect("write save");
    let mut save_watcher = SaveWatcher::with_debounce(vec![watched.clone()], Duration::from_millis(60))
        .expect("watcher");

    assert!(save_watcher.poll().expect("initial poll").is_none());
    fs::write(&save, b"changed save bytes").expect("edit save");
    assert!(save_watcher.poll().expect("first change poll").is_none());
    std::thread::sleep(Duration::from_millis(20));
    assert!(save_watcher.poll().expect("early poll").is_none());
    std::thread::sleep(Duration::from_millis(80));
    let change = save_watcher
        .poll()
        .expect("settled poll")
        .expect("change after debounce");
    assert_eq!(change.changed_paths, vec![save]);
    assert!(save_watcher.poll().expect("quiet poll").is_none());
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_schema_refuses_ambiguous_sources_and_single_calibration_pair()
{
    let ambiguous = r#"
[image]
source = { codec = "demo.radar", owner_file = true }

[transform]
world_min = [-1.0, -1.0]
world_max = [1.0, 1.0]
image_y_down = true
"#;
    let error = parse_world_map(ambiguous).expect_err("ambiguous image source refused");
    assert!(error.to_string().contains("exactly one"), "{error}");

    let single_pair = r"
[image]
source = { owner_file = true }

[transform]
world_min = [-1.0, -1.0]
world_max = [1.0, 1.0]
image_y_down = true
calibration = [ { world = [0.0, 0.0], pixel = [0.0, 0.0] } ]
";
    let error = parse_world_map(single_pair).expect_err("single calibration pair refused");
    assert!(error.to_string().contains("calibration"), "{error}");
}

#[test]
fn world_map_accepts_a_named_codec_image_without_bounds_as_uncalibrated()
{
    let text = r#"
[image]
source = { codec = "demo.peg-pc", name = "ui_map_world_city" }

[transform]
image_y_down = true
calibration = []
"#;
    let layout = parse_world_map(text).expect("named uncalibrated layout parses");
    assert!(!layout.transform.is_calibrated());
    assert!(layout.transform.uncalibrated_reason().is_some());
    assert_eq!(
        layout.image,
        super::schema::ImageSource::Codec {
            codec: "demo.peg-pc".to_string(),
            grid: None,
            name: Some("ui_map_world_city".to_string()),
        }
    );
    let error = MapTransform::fit(&layout.transform, 2048.0, 2048.0)
        .expect_err("uncalibrated transform refuses to draw");
    assert!(error.to_string().contains("uncalibrated"), "{error}");

    let both = r#"
[image]
source = { codec = "demo.peg-pc", grid = [2, 2], name = "ui_map_world_city" }

[transform]
image_y_down = true
"#;
    assert!(parse_world_map(both).expect_err("grid and name refused").to_string().contains("both"));
}
