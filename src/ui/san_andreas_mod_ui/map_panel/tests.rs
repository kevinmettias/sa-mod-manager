use super::*;
use crate::capabilities::progress::parse_progress_with_codecs;
use crate::capabilities::save_layout::UsedPackage;
use crate::capabilities::world_map::MapImage;
use crate::capabilities::world_map::schema::parse_world_map;
use crate::prelude::fs;

const WORLD_MAP: &str = r#"
[image]
source = { codec = "demo.map" }

[transform]
world_min = [-100.0, -100.0]
world_max = [100.0, 100.0]
image_y_down = true

[[layer]]
category = "tags"
position = { codec = "demo.positions" }

[[layer]]
category = "jumps"
position = { codec = "demo.positions" }
"#;

fn marker(category: &str, item: &str, name: &str, state: MarkerState, world: Option<[f64; 2]>) -> MapMarker
{
    return MapMarker {
        package: "demo".to_string(),
        category: category.to_string(),
        item_id: item.to_string(),
        item_name: name.to_string(),
        state,
        world,
    };
}

/// A square map of 200 by 200 pixels whose middle is the world's origin, with
/// one marker of every state and one without a position.
pub(in crate::ui) fn sample_map() -> ShownMap
{
    let model = WorldMapModel {
        package: UsedPackage {
            id: "demo".to_string(),
            version: "0.1.0".to_string(),
            content_identity: "identity".to_string(),
        },
        layout: parse_world_map(WORLD_MAP).expect("the sample map parses"),
        progress: ProgressReport {
            package: None,
            game_percent: None,
            true_percent_by_item: 0.0,
            true_percent_by_category: 0.0,
            categories: Vec::new(),
        },
        markers: vec![
            marker("tags", "tag-1", "Harbour wall", MarkerState::Done, Some([0.0, 0.0])),
            marker("tags", "tag-2", "Hilltop", MarkerState::Missing, Some([50.0, 50.0])),
            marker("jumps", "jump-1", "Bridge", MarkerState::Unknown, Some([-50.0, -50.0])),
            marker("jumps", "jump-2", "Quarry", MarkerState::Missing, None),
        ],
        image: None,
        image_source_identity: Some("picture".to_string()),
    };
    let image = MapImage { width: 200, height: 200, rgba: vec![80; 200 * 200 * 4] };
    return ShownMap::new(
        SaveLabel { path: PathBuf::from("X:/saves/slot"), origin: "sample".to_string() },
        model,
        MapPicture::build(&image).map(Arc::new),
        PathBuf::from("X:/game"),
    );
}

fn names(panel: &MapPanelState, map: &ShownMap) -> Vec<String>
{
    return map
        .model
        .markers
        .iter()
        .filter(|marker| return panel.shows(marker))
        .map(|marker| return marker.item_name.clone())
        .collect();
}

fn temp_root(name: &str) -> PathBuf
{
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| return duration.as_nanos());
    let root = std::env::temp_dir().join(format!("sa-mod-manager-map-panel-{name}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&root).expect("create the scratch game folder");
    return root;
}

#[test]
fn markers_are_filtered_by_category_state_and_name()
{
    let map = sample_map();
    let mut panel = MapPanelState::default();
    assert_eq!(names(&panel, &map).len(), 4);
    panel.only_missing = true;
    assert_eq!(names(&panel, &map), ["Hilltop", "Quarry"]);
    panel.hidden_categories.insert("jumps".to_string());
    assert_eq!(names(&panel, &map), ["Hilltop"]);
    panel.only_missing = false;
    panel.search = " WALL ".to_string();
    assert_eq!(names(&panel, &map), ["Harbour wall"]);
}

#[test]
fn a_filter_never_changes_which_marker_is_selected()
{
    let map = sample_map();
    let mut panel = MapPanelState::default();
    let hilltop = map.model.markers.get(1).expect("the second marker");
    panel.look_at(&map, hilltop);
    panel.only_missing = true;
    assert_eq!(panel.selected_marker(&map).map(|marker| return marker.item_id.as_str()), Some("tag-2"));
}

#[test]
fn a_marker_is_placed_with_north_up_and_the_camera_goes_to_it()
{
    let map = sample_map();
    let mut panel = MapPanelState::default();
    let hilltop = map.model.markers.get(1).expect("the second marker");
    let point = map.place(hilltop).expect("the marker has a position");
    assert!((point.x - 0.75).abs() < 0.001 && (point.y - 0.25).abs() < 0.001, "{point:?}");
    let [x, y] = map.world_at(point).expect("the way back");
    assert!((x - 50.0).abs() < 0.01 && (y - 50.0).abs() < 0.01, "{x}, {y}");
    panel.look_at(&map, hilltop);
    assert_eq!(panel.camera.center, point);
    assert!(panel.camera.zoom >= MARKER_ZOOM);
}

#[test]
fn a_link_waits_for_the_map_and_clears_what_would_hide_its_marker()
{
    let mut panel = MapPanelState::default();
    panel.search = "nothing".to_string();
    panel.hidden_categories.insert("jumps".to_string());
    panel.follow_link("demo:jumps:jump-1".to_string());
    panel.open_link();
    assert!(panel.selected.is_none(), "there is no map yet");

    panel.show(Ok(sample_map()));
    panel.open_link();
    let map = panel.map.clone().expect("the map is shown");
    let selected = panel.selected_marker(&map).expect("the linked marker is selected");
    assert_eq!(selected.item_name, "Bridge");
    assert!(panel.shows(selected));

    panel.follow_link("demo:jumps:jump-2".to_string());
    panel.open_link();
    assert!(panel.notice.as_ref().is_some_and(|notice| return notice.contains("no position")), "{:?}", panel.notice);
    panel.follow_link("demo:jumps:jump-9".to_string());
    panel.open_link();
    assert!(panel.notice.as_ref().is_some_and(|notice| return notice.contains("jump-9")), "{:?}", panel.notice);
}

#[test]
fn a_newer_save_changes_the_states_and_keeps_the_map()
{
    let mut map = sample_map();
    let progress = parse_progress_with_codecs(
        r#"
[[category]]
id = "tags"
name = "Tags"
item = [{ id = "tag-2", name = "Hilltop" }, { id = "tag-1", name = "Harbour wall" }]
state = { count_field = "tags" }
"#,
        None,
        None,
    );
    let Ok(progress) = progress else
    {
        panic!("the sample checklist parses: {:?}", progress.err());
    };
    let report = |states: Vec<Option<bool>>| {
        return ProgressReport {
            package: None,
            game_percent: None,
            true_percent_by_item: 0.0,
            true_percent_by_category: 0.0,
            categories: vec![crate::capabilities::progress::CategoryProgress {
                id: "tags".to_string(),
                name: "Tags".to_string(),
                done: 1,
                missing: 1,
                unknown: 0,
                total: 2,
                percent: 50.0,
                count: None,
                unknown_reason: None,
                missing_items: Vec::new(),
                unknown_items: Vec::new(),
                left_out_items: Vec::new(),
                item_states: states,
            }],
        };
    };
    restate(&mut map.model.markers, &progress, &report(vec![Some(true), Some(false)]));
    let states: Vec<MarkerState> = map.model.markers.iter().map(|marker| return marker.state).collect();
    assert_eq!(
        states,
        [MarkerState::Missing, MarkerState::Done, MarkerState::Unknown, MarkerState::Unknown],
        "states go by item id, and an item no longer listed is unknown"
    );
}

#[test]
fn two_placed_markers_move_the_map_and_undoing_them_reads_it_again()
{
    let root = temp_root("calibration");
    let mut panel = MapPanelState::default();
    panel.add_calibration_pair(&root, egui::pos2(0.5, 0.5));
    assert!(panel.notice.is_some(), "there is nothing to calibrate yet");
    assert!(calibration::load(&root).is_empty());

    panel.show(Ok(sample_map()));
    panel.add_calibration_pair(&root, egui::pos2(0.5, 0.5));
    assert!(calibration::load(&root).is_empty(), "no marker was picked");

    let map = panel.map.clone().expect("the map");
    let first = map.model.markers.first().expect("the first marker");
    panel.select(first);
    panel.add_calibration_pair(&root, egui::pos2(0.25, 0.25));
    let map = panel.map.clone().expect("the map");
    assert_eq!(map.place(first), Some(egui::pos2(0.5, 0.5)), "one pair places nothing yet");

    let second = map.model.markers.get(1).expect("the second marker");
    panel.select(second);
    panel.add_calibration_pair(&root, egui::pos2(0.75, 0.75));
    let map = panel.map.clone().expect("the map");
    let placed = map.place(first).expect("placed by hand");
    assert!((placed - egui::pos2(0.25, 0.25)).length() < 0.001, "{placed:?}");

    let path = calibration::calibration_path(&root);
    assert!(path.is_file());
    assert!(path.starts_with(root.join(".sa-mod-manager")), "kept with the user's own data");
    panel.clear_calibration(&root);
    assert!(!path.exists());
    assert!(panel.from_files, "the package's own transform has to be read again");
    fs::remove_dir_all(&root).expect("remove the scratch game folder");
}
