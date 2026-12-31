mod ground_overlays;
mod marker_states;

use super::calibration;
use super::{ChosenBy, MarkerPosition};
use super::model::{
    MapMarker, MarkerState, apply_user_calibration, codecs_of_package, outside_picture, package_has_category,
};
use crate::progress::common_name;
use crate::world_map::places::{ItemPlaces, place_items};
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
fn world_map_transform_refuses_pixels_that_would_draw_the_map_as_a_line()
{
    let pair = |world: [f64; 2], pixel: [f64; 2]| return CalibrationPoint { world, pixel };
    let refused = |pairs: &[CalibrationPoint]| return MapTransform::from_pairs(pairs).expect_err("the map would be a line").to_string();
    let too_close = refused(&[pair([0.0, 0.0], [10.0, 20.0]), pair([0.0, 50.0], [30.0, 40.0])]);
    let same_column = refused(&[pair([0.0, 0.0], [10.0, 20.0]), pair([90.0, 50.0], [10.0, 40.0])]);
    let same_row = refused(&[pair([0.0, 0.0], [10.0, 20.0]), pair([90.0, 50.0], [30.0, 20.0])]);
    assert_eq!([&same_column, &same_row], [&too_close; 2], "the user reads the same for each");

    let worlds = [[-2911.7, 1834.9], [1200.3, 900.1], [310.8, -2750.4]];
    for pixels in [[[512.0, 90.0], [512.0, 700.0], [512.0, 1311.0]], [[100.0, 100.0], [200.0, 200.0], [700.0, 700.0]]]
    {
        let pairs: Vec<CalibrationPoint> = worlds.into_iter().zip(pixels).map(|(world, pixel)| return pair(world, pixel)).collect();
        assert!(refused(&pairs).contains("degenerate"), "{pixels:?}");
    }
}

/// The layout of a map calibrated with three places, each with its pixel.
fn calibrated_layout(pairs: [([f64; 2], [f64; 2]); 3]) -> String
{
    let lines: String = pairs
        .iter()
        .map(|(world, pixel)| return format!("    {{ world = {world:?}, pixel = {pixel:?} }},\n"))
        .collect();
    return format!(
        "[image]\nsource = {{ owner_file = true }}\n\n[transform]\nimage_y_down = true\ncalibration = [\n{lines}]\n\n[[layer]]\ncategory = \"tags\"\nposition = {{ codec = \"demo.positions\" }}\n"
    );
}

/// At the size of real world coordinates, rounding leaves a little of what
/// points on one line should cancel out. It must not count as a direction.
#[test]
fn world_map_transform_refuses_places_on_one_line_at_any_scale()
{
    for step in 1..200u32
    {
        let share = f64::from(step) / 201.0;
        let on_line = |along: f64| return [-2911.7 + along * 5400.3, 1834.9 - along * 3777.1];
        let text = calibrated_layout([
            (on_line(0.0), [100.0, 200.0]),
            (on_line(share), [400.0, 500.0]),
            (on_line(1.0), [900.0, 700.0]),
        ]);
        let layout = parse_world_map(&text).expect("the layout parses");
        assert!(MapTransform::fit(&layout.transform, 1000.0, 1000.0).is_err(), "step {step}");
    }

    let close_together = calibrated_layout([
        ([2900.0, -2900.0], [100.0, 200.0]),
        ([2950.0, -2900.0], [150.0, 200.0]),
        ([2900.0, -2850.0], [100.0, 150.0]),
    ]);
    let layout = parse_world_map(&close_together).expect("the layout parses");
    MapTransform::fit(&layout.transform, 1000.0, 1000.0).expect("three places near each other still fit");
}

#[test]
fn world_map_calibration_store_round_trips_beside_the_pins_and_clears()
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
    const PICTURE: [u32; 2] = [1536, 1536];
    let path = calibration::store(&root, PICTURE, &points).expect("store calibration");
    assert_eq!(path, calibration::calibration_path(&root));
    assert!(path.starts_with(root.join(".sa-mod-manager").join("map")));
    assert_eq!(calibration::load(&root, PICTURE), points);

    let parsed: toml::Value = fs::read_to_string(&path)
        .expect("read calibration file")
        .parse()
        .expect("calibration file is TOML");
    assert_eq!(
        parsed.get("pair").and_then(toml::Value::as_array).map(Vec::len),
        Some(2)
    );

    assert!(
        calibration::load(&root, [4096, 4096]).is_empty(),
        "a pair names a pixel, which is another place on another picture"
    );
    fs::write(
        &path,
        "[[pair]]\nworld = [1.5, 2.5]\npixel = [7.0, 7.0]\n[[pair]]\nworld = [1.5, 2.5]\npixel = [9.0, 9.0]\n",
    )
    .expect("write the pairs of one marker clicked twice");
    assert_eq!(
        calibration::load(&root, PICTURE),
        [CalibrationPoint { world: [1.5, 2.5], pixel: [9.0, 9.0] }]
    );

    calibration::forget(&root, PICTURE).expect("clear calibration");
    assert!(!path.exists());
    assert!(calibration::load(&root, PICTURE).is_empty());

    calibration::store(
        &root,
        PICTURE,
        &[CalibrationPoint {
            world: [1.0, 2.0],
            pixel: [3.0, 4.0],
        }],
    )
    .expect("store integer-editable calibration");
    fs::write(&path, "[[pair]]\nworld = [1, 2]\npixel = [3, 4]\n")
        .expect("write hand-edited integer calibration");
    assert_eq!(
        calibration::load(&root, PICTURE),
        vec![CalibrationPoint {
            world: [1.0, 2.0],
            pixel: [3.0, 4.0],
        }]
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_calibration_of_another_picture_stays_and_comes_back_with_it()
{
    let root = temp_root("two-pictures");
    let (own, shipped) = ([4096, 4096], [2048, 2048]);
    let pair = |place: f64| return CalibrationPoint { world: [place, -place], pixel: [place, place] };
    calibration::store(&root, own, &[pair(1.0), pair(2.0)]).expect("store the pairs of the user's picture");
    calibration::store(&root, shipped, &[pair(3.0)]).expect("store one of the game's own picture");
    assert_eq!(calibration::load(&root, own), [pair(1.0), pair(2.0)]);
    assert_eq!(calibration::load(&root, shipped), [pair(3.0)]);

    calibration::forget(&root, shipped).expect("forget those of the game's own");
    assert!(calibration::load(&root, shipped).is_empty());
    assert_eq!(calibration::load(&root, own).len(), 2);
    calibration::forget(&root, own).expect("forget the last");
    assert!(!calibration::calibration_path(&root).exists());
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_calibration_that_is_damaged_is_refused_and_not_written_over()
{
    let root = temp_root("damaged-pairs");
    let path = calibration::calibration_path(&root);
    fs::create_dir_all(path.parent().expect("the file has a folder")).expect("create the folder");
    let point = CalibrationPoint { world: [1.0, 2.0], pixel: [3.0, 4.0] };
    for damaged in ["[[pair]\n", "[[pair]]\nworld = [1.0, 2.0]\n", "[[pair]]\nworld = [nan, 2.0]\npixel = [3.0, 4.0]\n"]
    {
        fs::write(&path, damaged).expect("damage the file");
        let reason = calibration::placed_on(&root, [64, 64]).expect_err("a damaged file is no empty list").to_string();
        assert!(reason.contains("calibration.toml"), "{reason}");
        assert_eq!(calibration::store(&root, [64, 64], &[point]).expect_err("nothing is written").to_string(), reason);
        assert!(calibration::forget(&root, [64, 64]).is_err());
        assert_eq!(fs::read_to_string(&path).expect("the file is there"), damaged);
    }
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_calibration_moves_out_of_the_cache_once()
{
    const PICTURE: [u32; 2] = [1536, 1536];
    let root = temp_root("cached-pairs");
    let cached = root.join(".sa-mod-manager").join("cache").join("map").join("calibration.toml");
    let write_cached = |place: f64| {
        fs::create_dir_all(cached.parent().expect("the file has a folder")).expect("create the old folder");
        let text = format!("picture = [1536, 1536]\n\n[[pair]]\nworld = [{place:?}, 2.0]\npixel = [3.0, 4.0]\n");
        fs::write(&cached, text).expect("write a file as it was before");
    };
    write_cached(1.0);
    let moved = [CalibrationPoint { world: [1.0, 2.0], pixel: [3.0, 4.0] }];
    assert_eq!(calibration::load(&root, PICTURE), moved);
    assert!(calibration::load(&root, [64, 64]).is_empty(), "the size stood once for all of them");
    assert!(calibration::calibration_path(&root).is_file() && !cached.exists(), "a backup of the state has it now");

    write_cached(9.0);
    assert_eq!(calibration::load(&root, PICTURE), moved, "the new place counts");
    calibration::forget(&root, PICTURE).expect("forget them");
    assert!(calibration::load(&root, PICTURE).is_empty(), "the old file does not come back");
    fs::remove_dir_all(&root).expect("remove test root");
}

/// The checklists of the episodes are in one package, and a map file of the
/// user's may well give places for all of them.
#[test]
fn a_category_of_another_game_of_the_package_is_known_and_a_typing_error_is_not()
{
    let codecs = codecs_of_package(ADAPTER_IV).expect("the package is loaded");
    let root = temp_root("categories");
    let known = |category: &str| return package_has_category(ADAPTER_IV, &codecs, &root, category);
    assert_eq!(["pigeons", "tlad_seagulls", "seaguls"].map(known), [true, true, false]);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_waits_for_the_write_debounce()
{
    let mut now = Instant::now();
    let root = temp_root("watch");
    let watched = root.join("saves");
    fs::create_dir_all(&watched).expect("create watched folder");
    let save = watched.join("save-1.bin");
    fs::write(&save, b"original").expect("write save");
    let mut save_watcher = SaveWatcher::with_debounce(vec![watched.clone()], Duration::from_millis(60))
        .expect("watcher");

    assert!(save_watcher.poll_at(now).expect("initial poll").is_none());
    fs::write(&save, b"changed save bytes").expect("edit save");
    assert!(save_watcher.poll_at(now).expect("first change poll").is_none());
    now += Duration::from_millis(20);
    assert!(save_watcher.poll_at(now).expect("early poll").is_none());
    now += Duration::from_millis(80);
    let change = save_watcher
        .poll_at(now)
        .expect("settled poll")
        .expect("change after debounce");
    assert_eq!(change.changed_paths, vec![save]);
    assert!(save_watcher.poll_at(now).expect("quiet poll").is_none());
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_follows_one_file_and_not_its_neighbours()
{
    let root = temp_root("map-watch-file");
    fs::create_dir_all(&root).expect("create the folder");
    let save = root.join("picked.sav");
    fs::write(&save, b"one").expect("write the save");
    let mut watcher = SaveWatcher::with_debounce(vec![save.clone()], Duration::ZERO).expect("watcher");
    fs::write(root.join("neighbour.sav"), b"other").expect("write a neighbour");
    assert!(watcher.poll().expect("poll").is_none());
    fs::write(&save, b"longer than before").expect("change the save");
    let change = watcher.poll().expect("poll").expect("the file changed");
    assert_eq!(change.changed_paths, [save.clone()]);
    fs::remove_file(&save).expect("remove the save");
    assert!(watcher.poll().expect("poll").is_some(), "a save that is gone is a change too");
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_resets_the_debounce_while_a_write_is_in_progress()
{
    let mut now = Instant::now();
    let root = temp_root("watch-in-progress");
    let watched = root.join("saves");
    fs::create_dir_all(&watched).expect("create watched folder");
    let save = watched.join("save-1.bin");
    fs::write(&save, b"original").expect("write save");
    let mut save_watcher =
        SaveWatcher::with_debounce(vec![watched.clone()], Duration::from_millis(100))
            .expect("watcher");

    assert!(save_watcher.poll_at(now).expect("initial poll").is_none());
    fs::write(&save, b"partial").expect("begin write");
    assert!(save_watcher.poll_at(now).expect("partial poll").is_none());
    now += Duration::from_millis(30);
    fs::write(&save, b"complete save contents").expect("finish write");
    assert!(save_watcher.poll_at(now).expect("changed poll").is_none());
    now += Duration::from_millis(30);
    assert!(
        save_watcher.poll_at(now).expect("unsettled poll").is_none(),
        "a write that changed inside the debounce window is not settled yet"
    );
    now += Duration::from_millis(100);
    let change = save_watcher
        .poll_at(now)
        .expect("settled poll")
        .expect("change after the write settles");
    assert_eq!(change.changed_paths, vec![save]);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_tracks_same_size_writes_by_modification_time()
{
    let mut now = Instant::now();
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
    assert!(save_watcher.poll_at(now).expect("initial poll").is_none());

    fs::write(&save, b"bbbb").expect("same-size write");
    set_time(2_000);
    assert!(save_watcher.poll_at(now).expect("first mtime poll").is_none());
    now += Duration::from_millis(30);
    fs::write(&save, b"cccc").expect("second same-size write");
    set_time(3_000);
    assert!(save_watcher.poll_at(now).expect("second mtime poll").is_none());
    now += Duration::from_millis(30);
    assert!(save_watcher.poll_at(now).expect("early settled poll").is_none());
    now += Duration::from_millis(100);
    let change = save_watcher
        .poll_at(now)
        .expect("settled poll")
        .expect("same-size timestamp change settles and emits");
    assert_eq!(change.changed_paths, vec![save]);
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_ignores_a_change_that_reverts_before_settling()
{
    let mut now = Instant::now();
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

    assert!(save_watcher.poll_at(now).expect("initial poll").is_none());
    fs::write(&save, b"temporary").expect("temporary write");
    assert!(save_watcher.poll_at(now).expect("change poll").is_none());
    fs::write(&save, b"original").expect("revert write");
    fs::OpenOptions::new()
        .write(true)
        .open(&save)
        .expect("open reverted save")
        .set_modified(original_modified)
        .expect("restore modification time");
    assert!(save_watcher.poll_at(now).expect("revert poll").is_none());
    now += Duration::from_millis(80);
    assert!(
        save_watcher.poll_at(now).expect("settled poll").is_none(),
        "a change reverted before the debounce has nothing to refresh"
    );
    fs::remove_dir_all(&root).expect("remove test root");
}

#[test]
fn world_map_save_watcher_reports_changes_in_the_save_object_store()
{
    let mut now = Instant::now();
    let root = temp_root("watch-objects");
    let live = root.join("saves");
    let objects = root.join(".sa-mod-manager").join("save-sets").join("objects");
    fs::create_dir_all(&live).expect("create live folder");
    fs::create_dir_all(&objects).expect("create object folder");
    let mut save_watcher =
        SaveWatcher::with_debounce(vec![live, objects.clone()], Duration::from_millis(60))
            .expect("watcher");

    assert!(save_watcher.poll_at(now).expect("initial poll").is_none());
    let object = objects.join("sha256-object");
    fs::write(&object, b"new revision object").expect("write object");
    assert!(save_watcher.poll_at(now).expect("change poll").is_none());
    now += Duration::from_millis(80);
    let change = save_watcher
        .poll_at(now)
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
no_markers = "The places are not known."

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
fn world_map_without_marker_layers_must_say_why()
{
    let image_only = r#"
[image]
source = { codec = "demo.radar" }

[transform]
image_y_down = true
"#;
    let layer = r#"
[[layer]]
category = "tags"
position = { codec = "demo.positions" }
"#;
    let reason = "no_markers = \"The scripts are encrypted.\"\n";
    let layout = parse_world_map(&format!("{reason}{image_only}")).expect("a reason is enough");
    assert_eq!(layout.notes, vec!["No markers: The scripts are encrypted."]);
    let layout = parse_world_map(&format!("{image_only}{layer}")).expect("a layer is enough");
    assert!(layout.notes.is_empty());
    for (text, expected) in [
        (image_only.to_string(), "does not say why"),
        (format!("no_markers = \" \"\n{image_only}"), "does not say why"),
        (format!("{reason}{image_only}{layer}"), "one or the other"),
    ]
    {
        let error = parse_world_map(&text).expect_err("refused").to_string();
        assert!(error.contains(expected), "{expected}: {error}");
    }
}

#[test]
fn a_layer_lists_its_items_without_positions_and_says_why()
{
    let image_only = r#"
[image]
source = { codec = "demo.radar" }

[transform]
image_y_down = true
"#;
    let unplaced = r#"
[[layer]]
category = "photos"
no_positions = "  the animals roam the whole country  "
"#;
    let reason = "no_markers = \"The scripts are encrypted.\"\n";
    let layout = parse_world_map(&format!("{reason}{image_only}{unplaced}")).expect("a reason and an unplaced layer parse");
    let [layer] = layout.layers.as_slice() else
    {
        panic!("one layer");
    };
    assert_eq!(layer.category, "photos");
    assert_eq!(layer.positions, super::schema::PositionSource::NoPositions("the animals roam the whole country".to_string()));
    assert_eq!(layout.notes, vec!["No markers: The scripts are encrypted."]);
    // The layer has no places, so the package still has to say why it has none.
    assert!(parse_world_map(&format!("{image_only}{unplaced}")).expect_err("refused").to_string().contains("does not say why"));
    let both = format!("{reason}{image_only}\n[[layer]]\ncategory = \"photos\"\nposition = {{ codec = \"demo.positions\" }}\nno_positions = \"why\"\n");
    assert!(parse_world_map(&both).expect_err("refused").to_string().contains("both"));
    let neither = format!("{reason}{image_only}\n[[layer]]\ncategory = \"photos\"\n");
    assert!(parse_world_map(&neither).expect_err("refused").to_string().contains("needs either"));
    let empty = format!("{reason}{image_only}\n[[layer]]\ncategory = \"photos\"\nno_positions = \" \"\n");
    assert!(parse_world_map(&empty).expect_err("refused").to_string().contains("empty `no_positions`"));
}

fn position(id: Option<&str>, world: [f64; 2]) -> MarkerPosition
{
    return MarkerPosition { id: id.map(str::to_string), world, ..MarkerPosition::default() };
}

/// The place shown for each item.
fn shown(places: &ItemPlaces) -> Vec<Option<[f64; 2]>>
{
    return places.places.iter().map(|place| return place.as_ref().map(|place| return place.world)).collect();
}

#[test]
fn world_map_places_items_by_name_or_by_order_and_says_what_is_left()
{
    let named = [
        position(Some("spot-c"), [3.0, 3.0]),
        position(Some("added-by-a-mod"), [9.0, 9.0]),
        position(Some("spot-a"), [1.0, 1.0]),
    ];
    let places = place_items(&["spot-a", "spot-c"], &["Spot A", "Spot C"], &named, false);
    assert_eq!(shown(&places), vec![Some([1.0, 1.0]), Some([3.0, 3.0])]);
    assert_eq!(places.gap, None);
    let places = place_items(&["spot-a", "spot-b", "spot-c"], &["Spot A", "Spot B", "Spot C"], &named, false);
    assert_eq!(shown(&places), vec![Some([1.0, 1.0]), None, Some([3.0, 3.0])]);
    let gap = places.gap.expect("spot-b has no place");
    assert!(gap.contains("1 of 3") && gap.contains("Spot B"), "{gap}");

    let ordered = [position(None, [1.0, 1.0]), position(None, [2.0, 2.0])];
    let places = place_items(&["first", "second"], &["First", "Second"], &ordered, false);
    assert_eq!(shown(&places), vec![Some([1.0, 1.0]), Some([2.0, 2.0])]);
    assert_eq!(places.gap, None);
    let places = place_items(&["first", "second", "third"], &["First", "Second", "Third"], &ordered, false);
    assert!(places.places.is_empty(), "order says nothing when the counts differ");
    let gap = places.gap.expect("the counts differ");
    assert!(gap.contains("2 positions for 3"), "{gap}");
}

#[test]
fn a_shared_place_holds_the_numbered_items_of_its_id()
{
    let shops = [position(Some("chop01"), [1.0, 1.0]), position(Some("chop02"), [2.0, 2.0])];
    let ids = ["chop01-1", "chop01-10", "chop02-1", "chop02-boat", "chop03-1", "chop01"];
    let places = place_items(&ids, &ids, &shops, true);
    assert_eq!(shown(&places), vec![Some([1.0, 1.0]), Some([1.0, 1.0]), Some([2.0, 2.0]), None, None, Some([1.0, 1.0])]);
    let gap = places.gap.expect("two have no place");
    assert!(gap.contains("2 of 6") && gap.contains("chop02-boat"), "{gap}");
    let places = place_items(&ids, &ids, &shops, false);
    assert_eq!(places.places.iter().flatten().count(), 1, "only a shared layer reads ids this way");
}

#[test]
fn an_item_can_begin_at_several_places_and_end_at_another()
{
    let jump = MarkerPosition { end: Some([9.0, 9.0]), ..position(Some("jump"), [1.0, 1.0]) };
    let stands = [[2.0, 2.0], [3.0, 3.0], [4.0, 4.0]].map(|world| return position(Some("taxi"), world));
    let van = |world: [f64; 2]| return MarkerPosition { end: Some(world.map(|side| return side + 0.5)), ..position(Some("van"), world) };
    let vans = place_items(&["van"], &["Van"], &[van([5.0, 5.0]), van([6.0, 6.0])], false);
    let van = vans.places.first().and_then(Option::as_ref).expect("the van has a place");
    assert_eq!((van.end, van.others.as_slice()), (Some([5.5, 5.5]), [([6.0, 6.0], Some([6.5, 6.5]))].as_slice()), "each place has its own end");
    let positions: Vec<MarkerPosition> = std::iter::once(jump).chain(stands).collect();
    let places = place_items(&["jump", "taxi-1", "taxi-2"], &["Jump", "Taxi 1", "Taxi 2"], &positions, true);
    assert_eq!(shown(&places), [Some([1.0, 1.0]), Some([2.0, 2.0]), Some([2.0, 2.0])], "the first is the one shown");
    let more: Vec<(usize, Option<[f64; 2]>)> = places.places.iter().flatten().map(|place| return (place.others.len(), place.end)).collect();
    assert_eq!(more, [(0, Some([9.0, 9.0])), (2, None), (2, None)]);
}

#[test]
fn places_with_numbers_are_not_further_places()
{
    let met = [[1.0, 1.0], [2.0, 2.0], [3.0, 3.0]].map(|world| return position(Some("ann"), world));
    let met: Vec<MarkerPosition> =
        (1..).zip(met).map(|(number, place)| return MarkerPosition { number: Some(number), ..place }).collect();
    let places = place_items(&["ann"], &["Ann"], &met, false);
    assert_eq!(shown(&places), [Some([1.0, 1.0])]);
    assert!(places.places.iter().flatten().all(|place| return place.others.is_empty()));
}

#[test]
fn a_layer_says_what_chooses_among_numbered_places()
{
    let layer = |chosen_by: &str| {
        return parse_world_map(&format!(
            "[image]\nsource = {{ codec = \"demo.map\", name = \"map\" }}\n[transform]\nimage_y_down = true\nworld_min = [0.0, 0.0]\nworld_max = [1.0, 1.0]\n\
             [[layer]]\ncategory = \"rides\"\nposition = {{ codec = \"demo.rides\" }}\n{chosen_by}\n"
        ))
        .map(|layout| return layout.layers.into_iter().next().expect("one layer").chosen_by);
    };
    assert_eq!(layer("").expect("the map parses"), None);
    assert_eq!(layer("chosen_by = \"step\"").expect("the map parses"), Some(ChosenBy::Step));
    let fields = ChosenBy::Fields { place: "at[{}]".to_string(), end: Some("to[{}]".to_string()) };
    assert_eq!(layer("chosen_by = { place = \"at[{}]\", end = \"to[{}]\" }").expect("the map parses"), Some(fields));
    for (chosen_by, expected) in [("\"turn\"", "only by `step`"), ("{ place = \"\" }", "without a name")]
    {
        let error = layer(&format!("chosen_by = {chosen_by}")).expect_err("refused").to_string();
        assert!(error.contains(expected) && error.contains("rides"), "{error}");
    }
}

#[test]
fn items_at_one_place_are_named_by_what_their_names_share()
{
    let cases: [(&[&str], Option<&str>); 7] = [
        (&["Suburbs Chop Shop: Compton", "Suburbs Chop Shop: Churchill"], Some("Suburbs Chop Shop")),
        (&["Crowd Control (Marina), level 1", "Crowd Control (Marina), level 2"], Some("Crowd Control (Marina)")),
        (&["Boat race (Prison)", "Boat race (Prison), gold"], Some("Boat race (Prison)")),
        (&["Café: a", "Cafè: b"], None),
        (&["Franklin and Lamar", "Repossession"], None),
        (&["Alone"], Some("Alone")),
        (&[], None),
    ];
    for (names, expected) in cases
    {
        assert_eq!(common_name(names), expected, "{names:?}");
    }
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

#[test]
fn world_map_user_pairs_that_fit_nothing_leave_the_package_pairs()
{
    let mut layout = parse_world_map(CALIBRATION_LAYOUT).expect("calibration layout parses");
    let package_pairs = layout.transform.calibration.clone();
    let above_each_other = [
        CalibrationPoint { world: [5.0, 5.0], pixel: [50.0, 50.0] },
        CalibrationPoint { world: [5.0, 9.0], pixel: [50.0, 90.0] },
    ];
    apply_user_calibration(&mut layout, &above_each_other);
    assert_eq!(layout.transform.calibration, package_pairs);
    assert!(layout.notes.iter().any(|note| note.contains("were not used")), "{:?}", layout.notes);
}

/// The bounds layout with a table added.
fn with_table(table: &str) -> Result<super::schema::WorldMapLayout, AppError>
{
    return parse_world_map(&format!("{BOUNDS_LAYOUT}\n{table}"));
}

#[test]
fn routes_take_their_speeds_in_kilometres_an_hour()
{
    let routes = with_table(
        "[routes]\nair_speed = 180\nroads = { codec = \"demo.roads\" }\n\
         speeds = { highway = 90, street = 54, lane = 36, off_road = 18 }",
    );
    let routes = routes.expect("the routes parse").routes;
    let speeds = routes.roads.expect("roads").speeds;
    let expected = [(routes.air_speed, 50.0), (Some(speeds.highway), 25.0), (Some(speeds.lane), 10.0), (Some(speeds.off_road), 5.0)];
    for (speed, metres) in expected
    {
        assert!(speed.is_some_and(|speed| return (speed - metres).abs() < 1e-9), "{speed:?} is not {metres}");
    }
}

#[test]
fn lengths_are_in_metres_where_the_package_says_so_or_tells_a_speed()
{
    let is_in_metres = |table: &str| return with_table(table).expect("the routes parse").routes.is_in_metres;
    assert!(!is_in_metres(""));
    assert!(is_in_metres("[routes]\nunit = \"metre\""));
    assert!(is_in_metres("[routes]\nair_speed = 180"));
    let refused = with_table("[routes]\nunit = \"foot\"").expect_err("refused").to_string();
    assert!(refused.contains("foot"), "{refused}");
}

#[test]
fn routes_refuse_roads_without_speeds_and_a_speed_of_nothing()
{
    let without = with_table("[routes]\nroads = { codec = \"demo.roads\" }").expect_err("refused").to_string();
    assert!(without.contains("belong together"), "{without}");
    let standing = with_table("[routes]\nair_speed = 0").expect_err("refused").to_string();
    assert!(standing.contains("air_speed"), "{standing}");
}

#[test]
fn places_that_serve_an_item_name_the_items_and_what_they_are()
{
    let places = |rest: &str| return with_table(&format!("[[places]]\nposition = {{ codec = \"demo.houses\" }}\n{rest}"));
    let spec = places("name = \"Houses to rob\"\nitems = [\"jobs/burglar-*\"]\nnote = \"At night only\"").expect("it parses").useful_places.remove(0);
    assert_eq!((spec.name.as_str(), spec.codec.as_deref(), spec.note.as_deref()), ("Houses to rob", Some("demo.houses"), Some("At night only")));
    assert!(spec.serves("jobs", "burglar-1") && !spec.serves("jobs", "taxi"));
    let items = ["jobs/taxi".to_string()];
    assert_eq!(spec.unknown_items(&items).collect::<Vec<_>>(), ["jobs/burglar-*"]);
    for (rest, word) in [("name = \" \"\nitems = [\"a/b\"]", "empty name"), ("name = \"Houses\"\nitems = []", "`items`"), ("name = \"Houses\"", "`listed_under`"), ("name = \"Houses\"\nitems = [\"a/b\"]\nsymbol = \"H\"", "needs `listed_under`"), ("name = \"Houses\"\nlisted_under = \"Doors\"\nsymbol = \"HH\"", "one character")]
    {
        let reason = places(rest).expect_err("refused").to_string();
        assert!(reason.contains(word), "{reason}");
    }
}

#[test]
fn a_closed_area_says_what_is_bad_about_it_and_what_opens_it()
{
    let closed = |rest: &str| return with_table(&format!("[[closed]]\nname = \"North\"\narea = {{ codec = \"demo.areas\", name = \"N\" }}\n{rest}"));
    let spec = closed("stars = 4\nuntil = \"missions/bridge\"").expect("it parses").closed.remove(0);
    assert_eq!((spec.codec.as_deref(), spec.area.as_str(), spec.stars, spec.is_barred), (Some("demo.areas"), "N", 4, false));
    assert_eq!((spec.after, spec.until), (None, Some(("missions".to_string(), "bridge".to_string()))));
    assert!(closed("barriers = { codec = \"demo.bars\" }").expect("it parses").closed.remove(0).is_barred);
    let own = with_table("[[closed]]\nname = \"North\"\narea = { name = \"N\" }\nafter = \"missions/war\"\nbarred = true").expect("it parses").closed.remove(0);
    assert_eq!((own.codec, own.after, own.is_barred), (None, Some(("missions".to_string(), "war".to_string())), true));
    let raided = closed("effect = \"Raiders\"\nafter = \"a/b\"\nuntil = \"c/d\"\nonly_with = \"e\"").expect("it parses").closed.remove(0);
    assert_eq!(raided.categories().collect::<Vec<_>>(), ["a", "c", "e"]);
    let refused = [
        ("", "`stars`"),
        ("stars = 7", "`stars`"),
        ("stars = 1\nuntil = \"bridge\"", "category/item"),
        ("stars = 1\nafter = \"war\"", "`after`"),
        ("effect = \" \"", "`effect`"),
    ];
    for (rest, reason) in refused
    {
        let error = closed(rest).expect_err(rest).to_string();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn world_map_players_are_told_apart_by_name()
{
    let lone = with_table("[[player]]\nposition = [\"player.x\", \"player.y\"]").expect("one needs no name");
    assert_eq!(lone.players.first().and_then(|player| return player.name.clone()), None);
    let two = |first: &str, second: &str| {
        return with_table(&format!(
            "[[player]]\nname = \"{first}\"\nposition = [\"a.x\", \"a.y\"]\n\
             [[player]]\nname = \"{second}\"\nposition = [\"b.x\", \"b.y\"]"
        ));
    };
    assert_eq!(two("Ann", "Ben").expect("two names").players.len(), 2);
    for (first, second) in [("Ann", "Ann"), ("Ann", "")]
    {
        let error = two(first, second).expect_err("refused").to_string();
        assert!(error.contains("all different"), "{error}");
    }
}

#[test]
fn world_map_shows_the_player_where_the_save_says_and_in_its_district()
{
    use crate::world_map::areas::Districts;
    use crate::world_map::{Grounded, Landmarks, NamedArea, PlayerPlace, player_places};

    let layout = with_table(
        "[[player]]\nname = \"Ann\"\nposition = [\"ann.x\", \"ann.y\"]\nplayed = { field = \"who\", equals = 1 }\n\
         [[player]]\nname = \"Ben\"\nposition = [\"ben.x\", \"ben.y\"]\n\
         [[player]]\nname = \"Cat\"\nposition = [\"cat.x\", \"cat.y\"]\n\
         [[player]]\nname = \"Dan\"\nposition = [\"ben.x\", \"ben.y\"]\nhome = [\"ann.x\", \"ann.y\"]\nplayed = { field = \"who\", equals = 2 }",
    )
    .expect("players parse");
    let fields: String = ["ann.x", "ann.y", "ben.x", "ben.y"]
        .iter()
        .enumerate()
        .map(|(index, path)| {
            return format!("[[format.field]]\npath = \"{path}\"\nat = {}\ntype = \"f32\"\n", index.saturating_mul(4));
        })
        .collect();
    let save = crate::save_layout::parse_save_layout(&format!(
        "[[format]]\nid = \"demo\"\nmatch = {{ size = 16 }}\nendian = \"little\"\n{fields}"
    ))
    .expect("the save layout parses");
    let mut bytes = Vec::new();
    for number in [12.5f32, -3.0, 0.0, 0.0]
    {
        bytes.extend_from_slice(&number.to_le_bytes());
    }
    let format = save.match_file("slot", 16).expect("the format matches");
    let annotated = format.interpret(&bytes).expect("the save is read");
    let harbour = NamedArea {
        name: "Harbour".to_string(),
        region: None,
        outline: vec![[0.0, -10.0], [20.0, -10.0], [20.0, 10.0], [0.0, 10.0]],
    };
    let landmarks = Landmarks { districts: Districts::new(vec![harbour]), ..Landmarks::default() };
    let ground = Grounded { markers: &[], landmarks: &landmarks };
    let progress = crate::progress::parse_progress(
        "[game_percent]\nfield = \"ann.x\"",
    )
    .expect("the checklist parses");
    let places = player_places(&layout.players, &annotated, &progress, &ground);
    // Ben is at the origin, where the game puts whoever is not there yet, and
    // the save has nothing about Cat. Dan is not there either, but has a house.
    let ann = PlayerPlace {
        name: Some("Ann".to_string()),
        world: [12.5, -3.0],
        area: Some("Harbour".to_string()),
        is_start: false,
        is_home: false,
        is_played: false, is_live: false,
    };
    let dan = PlayerPlace { name: Some("Dan".to_string()), is_home: true, ..ann.clone() };
    assert_eq!(places, vec![ann, dan]);
}

#[test]
fn world_map_shows_the_player_at_the_item_a_record_stands_for()
{
    use crate::world_map::{Grounded, Landmarks, player_places};

    let layout = with_table("[[player]]\nitem = { category = \"homes\", array = \"homes\", index = \"home\" }")
        .expect("the player parses");
    assert!(with_table("[[player]]\nname = \"Ann\"").is_err(), "neither a position nor an item");
    let save = crate::save_layout::parse_save_layout(
        "[[format]]\nid = \"demo\"\nmatch = { size = 4 }\nendian = \"little\"\n\
         [[format.field]]\npath = \"home\"\nat = 0\ntype = \"u8\"\n\
         [[format.array]]\npath = \"homes\"\nat = 1\ncount = 3\nstride = 1\nelement = { type = \"u8\" }",
    )
    .expect("the save layout parses");
    let format = save.match_file("slot", 4).expect("the format matches");
    let annotated = format.interpret(&[2, 0, 0, 1]).expect("the save is read");
    let progress = crate::progress::parse_progress(
        "[[category]]\nid = \"homes\"\nname = \"Homes\"\nitems = { count = 3, id_format = \"home-{}\" }\n\
         state = { array = \"homes\" }",
    )
    .expect("the checklist parses");
    let marker = |item: &str, world: [f64; 2]| {
        return MapMarker {
            package: "demo".to_string(),
            category: "homes".to_string(),
            item_id: item.to_string(),
            item_name: item.to_string(),
            state: MarkerState::Done,
            world: Some(world),
            area: None,
            region: None,
            beside: None,
            standing: None,
            person: None,
            icon: None,
            characters: Vec::new(),
            others: Vec::new(),
            numbered: None,
            end: None,
            is_left_out: false,
            is_perhaps_missing: false,
            is_needed: None,
        };
    };
    let markers = [marker("home-1", [1.0, 1.0]), marker("home-2", [3.0, 4.0])];
    let mut landmarks = Landmarks::default();
    let shown = |players: &[super::schema::PlayerSpec], landmarks: &Landmarks| {
        let ground = Grounded { markers: &markers, landmarks };
        let places = player_places(players, &annotated, &progress, &ground);
        return places.iter().map(|place| return place.world).collect::<Vec<_>>();
    };
    assert_eq!(shown(&layout.players, &landmarks), [[3.0, 4.0]]);
    // Indoors the map shows the door the player came in by.
    let indoors = with_table(
        "[[player]]\nitem = { category = \"homes\", array = \"homes\", index = \"home\" }\n\
         inside = { field = \"homes[2]\", position = { codec = \"demo.doors\" } }",
    )
    .expect("the door parses");
    let door = |world: [f64; 2]| return MarkerPosition { id: None, world, ..MarkerPosition::default() };
    landmarks.doors.insert("demo.doors".to_string(), vec![door([7.0, 7.0]), door([8.0, 9.0])]);
    assert_eq!(shown(&indoors.players, &landmarks), [[8.0, 9.0]]);
}

#[test]
fn world_map_names_the_markers_beyond_the_edge_of_the_picture()
{
    let layout = parse_world_map(BOUNDS_LAYOUT).expect("bounds layout parses");
    let marker = |name: &str, world: Option<[f64; 2]>| {
        return MapMarker {
            package: "demo".to_string(),
            category: "tags".to_string(),
            item_id: name.to_string(),
            item_name: name.to_string(),
            state: MarkerState::Missing,
            world,
            area: None,
            region: None,
            beside: None,
            standing: None,
            person: None,
            icon: None,
            characters: Vec::new(),
            others: Vec::new(),
            numbered: None,
            end: None,
            is_left_out: false,
            is_perhaps_missing: false,
            is_needed: None,
        };
    };
    let mut markers = vec![
        marker("centre", Some([0.0, 0.0])),
        marker("corner", Some([1000.0, -1000.0])),
        marker("unplaced", None),
    ];
    assert_eq!(outside_picture(&layout.transform, &markers, [200, 100]), None);
    markers.push(marker("far island", Some([1200.0, 0.0])));
    let note = outside_picture(&layout.transform, &markers, [200, 100]).expect("one is outside");
    assert!(note.starts_with("1 marker(s)") && note.contains("far island"), "{note}");
}
