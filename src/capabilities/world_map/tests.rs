use super::calibration;
use super::cache::{TileCache, source_identity_for_file};
use super::model::apply_user_calibration;
use super::schema::{CalibrationPoint, parse_world_map};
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
fn world_map_transform_fits_a_full_affine_from_three_or_more_pairs()
{
    let layout = r#"
[image]
source = { owner_file = true }

[transform]
image_y_down = true
calibration = [
    { world = [0.0, 0.0], pixel = [10.0, -5.0] },
    { world = [100.0, 0.0], pixel = [210.0, -30.0] },
    { world = [0.0, 100.0], pixel = [60.0, 295.0] },
    { world = [100.0, 100.0], pixel = [260.0, 270.0] },
]

[[layer]]
category = "tags"
position = { codec = "demo.positions" }
"#;
    let layout = parse_world_map(layout).expect("affine layout parses");
    let transform = MapTransform::fit(&layout.transform, 1000.0, 1000.0)
        .expect("fit affine calibration");
    let point = [25.0, 40.0];
    let expected = [10.0 + 2.0 * 25.0 + 0.5 * 40.0, -5.0 - 0.25 * 25.0 + 3.0 * 40.0];
    assert!(close(transform.world_to_pixel(point), expected));
    assert!(close(
        transform.pixel_to_world(expected).expect("invert affine"),
        point
    ));
}

#[test]
fn world_map_transform_refuses_axis_aligned_two_pair_and_collinear_affine_calibration()
{
    let two_pair_layout = r#"
[image]
source = { owner_file = true }

[transform]
image_y_down = true
calibration = [
    { world = [0.0, 0.0], pixel = [10.0, 20.0] },
    { world = [100.0, 0.0], pixel = [210.0, 20.0] },
]

[[layer]]
category = "tags"
position = { codec = "demo.positions" }
"#;
    let layout = parse_world_map(two_pair_layout).expect("two-pair layout parses");
    let error = MapTransform::fit(&layout.transform, 100.0, 100.0)
        .expect_err("two pairs sharing a world axis cannot fit both scales");
    assert!(error.to_string().contains("both world axes"), "{error}");

    let collinear_layout = r#"
[image]
source = { owner_file = true }

[transform]
image_y_down = true
calibration = [
    { world = [0.0, 0.0], pixel = [0.0, 0.0] },
    { world = [10.0, 10.0], pixel = [20.0, 20.0] },
    { world = [20.0, 20.0], pixel = [40.0, 40.0] },
]

[[layer]]
category = "tags"
position = { codec = "demo.positions" }
"#;
    let layout = parse_world_map(collinear_layout).expect("collinear layout parses");
    let error = MapTransform::fit(&layout.transform, 100.0, 100.0)
        .expect_err("collinear calibration cannot fit an affine transform");
    assert!(error.to_string().contains("degenerate"), "{error}");
}

#[test]
fn world_map_calibration_store_round_trips_under_the_game_cache_and_clears()
{
    let root = temp_root("calibration");
    let points = vec![
        CalibrationPoint {
            world: [10.0, 20.0],
            pixel: [100.5, 200.25],
        },
        CalibrationPoint {
            world: [-30.0, 40.0],
            pixel: [50.0, 60.0],
        },
    ];
    let path = calibration::store(&root, &points).expect("store calibration");
    assert_eq!(path, calibration::calibration_path(&root));
    assert!(path.starts_with(root.join(".sa-mod-manager").join("cache").join("map")));
    assert_eq!(calibration::load(&root), points);

    let parsed: toml::Value = fs::read_to_string(&path)
        .expect("read calibration file")
        .parse()
        .expect("calibration file is TOML");
    assert_eq!(
        parsed.get("pair").and_then(toml::Value::as_array).map(Vec::len),
        Some(2)
    );

    calibration::clear(&root).expect("clear calibration");
    assert!(!path.exists());
    assert!(calibration::load(&root).is_empty());

    calibration::store(
        &root,
        &[CalibrationPoint {
            world: [1.0, 2.0],
            pixel: [3.0, 4.0],
        }],
    )
    .expect("store integer-editable calibration");
    fs::write(&path, "[[pair]]\nworld = [1, 2]\npixel = [3, 4]\n")
        .expect("write hand-edited integer calibration");
    assert_eq!(
        calibration::load(&root),
        vec![CalibrationPoint {
            world: [1.0, 2.0],
            pixel: [3.0, 4.0],
        }]
    );
    fs::remove_dir_all(&root).expect("remove test root");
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
fn world_map_save_watcher_resets_the_debounce_while_a_write_is_in_progress()
{
    let root = temp_root("watch-in-progress");
    let watched = root.join("saves");
    fs::create_dir_all(&watched).expect("create watched folder");
    let save = watched.join("save-1.bin");
    fs::write(&save, b"original").expect("write save");
    let mut save_watcher =
        SaveWatcher::with_debounce(vec![watched.clone()], Duration::from_millis(100))
            .expect("watcher");

    assert!(save_watcher.poll().expect("initial poll").is_none());
    fs::write(&save, b"partial").expect("begin write");
    assert!(save_watcher.poll().expect("partial poll").is_none());
    std::thread::sleep(Duration::from_millis(30));
    fs::write(&save, b"complete save contents").expect("finish write");
    assert!(save_watcher.poll().expect("changed poll").is_none());
    std::thread::sleep(Duration::from_millis(30));
    assert!(
        save_watcher.poll().expect("unsettled poll").is_none(),
        "a write that changed inside the debounce window is not settled yet"
    );
    std::thread::sleep(Duration::from_millis(100));
    let change = save_watcher
        .poll()
        .expect("settled poll")
        .expect("change after the write settles");
    assert_eq!(change.changed_paths, vec![save]);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_tracks_same_size_writes_by_modification_time()
{
    let root = temp_root("watch-mtime");
    let watched = root.join("saves");
    fs::create_dir_all(&watched).expect("create watched folder");
    let save = watched.join("save-1.bin");
    fs::write(&save, b"aaaa").expect("write save");
    let base = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(Duration::ZERO, |duration| return duration);
    let set_time = |millis: u64| {
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&save)
            .expect("open save for timestamp");
        file.set_modified(UNIX_EPOCH + base + Duration::from_millis(millis))
            .expect("set save timestamp");
    };
    set_time(1_000);
    let mut save_watcher =
        SaveWatcher::with_debounce(vec![watched.clone()], Duration::from_millis(100))
            .expect("watcher");
    assert!(save_watcher.poll().expect("initial poll").is_none());

    fs::write(&save, b"bbbb").expect("same-size write");
    set_time(2_000);
    assert!(save_watcher.poll().expect("first mtime poll").is_none());
    std::thread::sleep(Duration::from_millis(30));
    fs::write(&save, b"cccc").expect("second same-size write");
    set_time(3_000);
    assert!(save_watcher.poll().expect("second mtime poll").is_none());
    std::thread::sleep(Duration::from_millis(30));
    assert!(save_watcher.poll().expect("early settled poll").is_none());
    std::thread::sleep(Duration::from_millis(100));
    let change = save_watcher
        .poll()
        .expect("settled poll")
        .expect("same-size timestamp change settles and emits");
    assert_eq!(change.changed_paths, vec![save]);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_ignores_a_change_that_reverts_before_settling()
{
    let root = temp_root("watch-revert");
    let watched = root.join("saves");
    fs::create_dir_all(&watched).expect("create watched folder");
    let save = watched.join("save-1.bin");
    fs::write(&save, b"original").expect("write save");
    let original_modified = fs::metadata(&save)
        .expect("save metadata")
        .modified()
        .expect("save modification time");
    let mut save_watcher =
        SaveWatcher::with_debounce(vec![watched.clone()], Duration::from_millis(60))
            .expect("watcher");

    assert!(save_watcher.poll().expect("initial poll").is_none());
    fs::write(&save, b"temporary").expect("temporary write");
    assert!(save_watcher.poll().expect("change poll").is_none());
    fs::write(&save, b"original").expect("revert write");
    fs::OpenOptions::new()
        .write(true)
        .open(&save)
        .expect("open reverted save")
        .set_modified(original_modified)
        .expect("restore modification time");
    assert!(save_watcher.poll().expect("revert poll").is_none());
    std::thread::sleep(Duration::from_millis(80));
    assert!(
        save_watcher.poll().expect("settled poll").is_none(),
        "a change reverted before the debounce has nothing to refresh"
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_reports_changes_in_the_save_object_store()
{
    let root = temp_root("watch-objects");
    let live = root.join("saves");
    let objects = root.join(".sa-mod-manager").join("save-sets").join("objects");
    fs::create_dir_all(&live).expect("create live folder");
    fs::create_dir_all(&objects).expect("create object folder");
    let mut save_watcher =
        SaveWatcher::with_debounce(vec![live, objects.clone()], Duration::from_millis(60))
            .expect("watcher");

    assert!(save_watcher.poll().expect("initial poll").is_none());
    let object = objects.join("sha256-object");
    fs::write(&object, b"new revision object").expect("write object");
    assert!(save_watcher.poll().expect("change poll").is_none());
    std::thread::sleep(Duration::from_millis(80));
    let change = save_watcher
        .poll()
        .expect("settled poll")
        .expect("object store change after debounce");
    assert_eq!(change.changed_paths, vec![object]);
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

#[test]
fn world_map_user_calibration_replaces_package_pairs_only_when_two_or_more_exist()
{
    let mut layout = parse_world_map(CALIBRATION_LAYOUT).expect("calibration layout parses");
    let package_pairs = layout.transform.calibration.clone();
    assert_eq!(package_pairs.len(), 3);

    let single = [CalibrationPoint {
        world: [5.0, 5.0],
        pixel: [50.0, 50.0],
    }];
    apply_user_calibration(&mut layout, &single);
    assert_eq!(layout.transform.calibration, package_pairs);

    let user_pairs = [
        CalibrationPoint {
            world: [0.0, 0.0],
            pixel: [10.0, 10.0],
        },
        CalibrationPoint {
            world: [100.0, 50.0],
            pixel: [210.0, 110.0],
        },
    ];
    apply_user_calibration(&mut layout, &user_pairs);
    assert_eq!(layout.transform.calibration, user_pairs);
    let transform = MapTransform::fit(&layout.transform, 512.0, 512.0)
        .expect("two user pairs fit a transform");
    assert!(close(transform.world_to_pixel([25.0, 0.0]), [60.0, 10.0]));
}
