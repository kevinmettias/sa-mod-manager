use super::*;
use crate::capabilities::progress::{ProgressReport, parse_progress_with_codecs};
use crate::capabilities::save_layout::UsedPackage;
use crate::capabilities::world_map::{MapImage, MarkerState, PlayerPlace};
use crate::capabilities::world_map::drawing::{Corner, MapDrawing};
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
}

/// Width and height of the sample map's picture.
const SAMPLE_SIZE: [u32; 2] = [200, 200];

/// A square map of 200 by 200 pixels whose middle is the world's origin, with
/// one marker of every state and one without a position.
pub(crate) fn sample_map() -> ShownMap
{
    let model = WorldMapModel {
        beside_save: None,
        package: UsedPackage {
            id: "demo".to_string(),
            version: "0.1.0".to_string(),
            content_identity: "identity".to_string(),
        },
        layout: parse_world_map(WORLD_MAP).expect("the sample map parses"),
        progress: ProgressReport {
            package: None,
            save_doubt: None,
            count_doubt: None,
            game_percent: None,
            campaign: None,
            save_name: None,
            played_seconds: None,
            true_percent_by_item: 0.0,
            true_percent_by_category: 0.0,
            categories: Vec::new(),
            story: None,
            skills: Vec::new(),
            steps: std::collections::BTreeMap::new(),
        },
        gains: Default::default(),
        markers: vec![
            marker("tags", "tag-1", "Harbour wall", MarkerState::Done, Some([0.0, 0.0])),
            marker("tags", "tag-2", "Hilltop", MarkerState::Missing, Some([50.0, 50.0])),
            marker("jumps", "jump-1", "Bridge", MarkerState::Unknown, Some([-50.0, -50.0])),
            marker("jumps", "jump-2", "Quarry", MarkerState::Missing, None),
        ],
        players: Vec::new(),
        unmarkable: Default::default(),
        venues: Vec::new(),
        landmarks: Default::default(),
        closed: Default::default(),
        territories: None,
        explored: None,
        image: None,
        image_source_identity: Some("picture".to_string()),
        icons: Default::default(),
    };
    let image = MapImage { width: 200, height: 200, rgba: vec![80; 200 * 200 * 4] };
    return ShownMap::new(
        SaveLabel { place: PathBuf::from("X:/saves/slot").into(), path: PathBuf::from("X:/saves/slot"), origin: "sample".to_string(), is_picked: false, doubt: None },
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
        .filter(|marker| return panel.shows(map, marker))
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
fn a_district_is_gone_to_where_its_markers_are()
{
    let mut map = sample_map();
    for index in [0, 1]
    {
        map.model.markers.get_mut(index).expect("the sample has it").area = Some("Harbour".to_string());
    }
    let (canvas, picture) = (egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0)), egui::vec2(200.0, 200.0));
    let mut panel = MapPanelState::default();
    panel.go_to_district("Harbour".to_string());
    panel.outline_if_wanted(&map, canvas, picture);
    let part = panel.outlined.pop().expect("the district is framed").part();
    assert!(part.min.distance(egui::pos2(0.5, 0.25)) < 0.02 && part.max.distance(egui::pos2(0.75, 0.5)) < 0.02, "{part:?}");
    assert!(panel.camera.zoom > 2.0 && panel.camera.center.distance(part.center()) < 0.001, "{:?}", panel.camera);

    panel.go_to_district("Nowhere".to_string());
    panel.outline_if_wanted(&map, canvas, picture);
    assert_eq!((panel.outlined.len(), panel.notice.as_deref()), (0, Some("Nowhere has no place on the map.")));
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
fn gang_territory_and_unseen_squares_lie_where_the_world_has_them()
{
    use crate::capabilities::world_map::{Explored, ExploredPart, ExploredParts, ExploredSquares, Gang, Territories, Territory};
    let mut map = sample_map();
    let square = |from: f64, to: f64| return vec![vec![[from, from], [to, from], [to, to], [from, to]]];
    let turf = |item: &str, holder: Option<usize>, outlines: Vec<Vec<[f64; 2]>>| {
        return Territory { category: "turf".to_string(), item: item.to_string(), name: item.to_string(), holder, outlines };
    };
    let gang = |name: &str, color: [u8; 3], is_yours: bool| return Gang { name: name.to_string(), color, is_yours };
    map.model.territories = Some(Territories {
        category: Some("turf".to_string()),
        gangs: vec![gang("Us", [0, 200, 0], true), gang("Them", [200, 0, 0], false)],
        held: vec![turf("ours", Some(0), square(-100.0, 0.0)), turf("theirs", Some(1), square(0.0, 100.0)), turf("cave", Some(1), Vec::new())],
        not_counted: None,
    });
    let world = ([-100.0, -100.0], [100.0, 100.0]);
    let seen = vec![true, true, false, false];
    map.model.explored =
        Some(Explored::Squares(ExploredSquares { columns: 2, rows: 2, seen, world_min: world.0, world_max: world.1, reach: world }));
    map.lay_overlays();
    let drawn: Vec<bool> = map.turf.iter().map(|shape| return shape.is_yours).collect();
    assert_eq!(drawn, [false, true], "the player's own is drawn last, and what has no outline not at all");
    let ours = map.turf.last().and_then(|shape| return shape.parts.first()).expect("it has a part").bounds;
    assert_eq!((ours.min, ours.max), (egui::pos2(0.0, 0.5), egui::pos2(0.5, 1.0)), "the south-west of the picture");
    assert_eq!(map.unseen.squares, [[egui::pos2(0.5, 0.0), egui::pos2(1.0, 0.0), egui::pos2(1.0, 1.0), egui::pos2(0.5, 1.0)]], "two squares, one below the other, are one piece");
    assert_eq!(
        map.unseen.borders,
        [[egui::pos2(0.5, 0.5), egui::pos2(0.5, 0.0)], [egui::pos2(0.5, 1.0), egui::pos2(0.5, 0.5)]],
        "a line between the two halves"
    );

    let part = |name: &str, is_seen: bool, outlines: Vec<Vec<[f64; 2]>>| {
        return ExploredPart { item: name.to_string(), name: name.to_string(), is_seen, outlines };
    };
    let parts = vec![part("seen", true, square(-100.0, 0.0)), part("not seen", false, square(0.0, 100.0)), part("cave", false, Vec::new())];
    map.model.explored = Some(Explored::Parts(ExploredParts { category: "quarters".to_string(), parts }));
    map.lay_overlays();
    let covered: Vec<egui::Rect> = map.unseen.parts.iter().map(|part| return part.bounds).collect();
    assert_eq!(covered, [egui::Rect::from_min_max(egui::pos2(0.5, 0.0), egui::pos2(1.0, 0.5))], "the north-east of the picture");
    assert!(map.unseen.squares.is_empty() && map.unseen.borders.is_empty());
}

#[test]
fn the_marker_of_a_territory_stands_on_its_ground()
{
    use crate::capabilities::world_map::{Territories, Territory};
    let mut map = sample_map();
    let square = vec![vec![[-100.0, -100.0], [0.0, -100.0], [0.0, 0.0], [-100.0, 0.0]]];
    let turf = |marker: &MapMarker| {
        let (item, name) = (marker.item_id.clone(), marker.item_name.clone());
        return Territory { category: "turf".to_string(), item, name, holder: None, outlines: square.clone() };
    };
    let (outside, inside) = ([60.0, 60.0], [-90.0, -10.0]);
    for (marker, world) in map.model.markers.iter_mut().zip([outside, inside])
    {
        marker.category = "turf".to_string();
        marker.world = Some(world);
    }
    let held = map.model.markers.iter().take(2).map(turf).collect();
    // Ground that is won by something to do leaves the marker at the place to do it.
    map.model.territories = Some(Territories { category: None, gangs: Vec::new(), held, not_counted: None });
    map.lay_overlays();
    assert_eq!(map.model.markers.first().and_then(|marker| return marker.world), Some(outside));
    map.model.territories.as_mut().expect("set above").category = Some("turf".to_string());
    map.lay_overlays();
    let places: Vec<[f64; 2]> = map.model.markers.iter().take(2).filter_map(|marker| return marker.world).collect();
    let [moved, kept] = places.as_slice() else { panic!("{places:?}") };
    assert!((moved[0] + 50.0).hypot(moved[1] + 50.0) < 1.0, "in the middle of its ground: {moved:?}");
    assert_eq!(*kept, inside, "it was on its ground already");
}

#[test]
fn a_region_shows_only_what_lies_in_it_and_is_a_filter()
{
    let mut map = sample_map();
    if let Some(first) = map.model.markers.first_mut()
    {
        first.region = Some("Harbour".to_string());
    }
    let mut panel = MapPanelState { region: Some("Harbour".to_string()), ..MapPanelState::default() };
    assert_eq!(names(&panel, &map), ["Harbour wall"]);
    panel.region = Some(crate::capabilities::world_map::regions::ELSEWHERE.to_string());
    assert_eq!(names(&panel, &map), ["Hilltop", "Bridge"], "what has no place is not elsewhere");
    assert!(panel.is_filtered());
    panel.clear_filters();
    assert_eq!(names(&panel, &map).len(), 4);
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
    assert!(panel.shows(&map, selected));

    panel.follow_link("demo:jumps:jump-2".to_string());
    panel.open_link();
    assert!(panel.notice.as_ref().is_some_and(|notice| return notice.contains("no position")), "{:?}", panel.notice);
    panel.follow_link("demo:jumps:jump-9".to_string());
    panel.open_link();
    assert!(panel.notice.as_ref().is_some_and(|notice| return notice.contains("no known place")), "{:?}", panel.notice);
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
            save_doubt: None,
            count_doubt: None,
            game_percent: None,
            campaign: None,
            save_name: None,
            played_seconds: None,
            true_percent_by_item: 0.0,
            true_percent_by_category: 0.0,
            story: None,
            skills: Vec::new(),
            steps: std::collections::BTreeMap::new(),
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
                not_counted: None,
                missing_items: Vec::new(),
                unknown_items: Vec::new(),
                left_out_items: Vec::new(),
                marked_by_hand: Vec::new(),
                item_states: states,
            }],
        };
    };
    let newer = report(vec![Some(true), Some(false)]);
    for marker in &mut map.model.markers
    {
        marker.restate(&progress, &newer);
    }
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
    assert!(calibration::load(&root, SAMPLE_SIZE).is_empty());

    panel.show(Ok(sample_map()));
    panel.add_calibration_pair(&root, egui::pos2(0.5, 0.5));
    assert!(calibration::load(&root, SAMPLE_SIZE).is_empty(), "no marker was picked");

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

#[test]
fn a_marker_placed_again_moves_and_does_not_break_the_map()
{
    let root = temp_root("placed-again");
    let mut panel = MapPanelState::default();
    panel.show(Ok(sample_map()));
    let map = panel.map.clone().expect("the map");
    let marker = |index: usize| return map.model.markers.get(index).expect("a marker").clone();
    panel.select(&marker(0));
    panel.add_calibration_pair(&root, egui::pos2(0.4, 0.4));
    panel.add_calibration_pair(&root, egui::pos2(0.5, 0.5));
    let placed = calibration::load(&root, SAMPLE_SIZE);
    assert_eq!(placed.len(), 1, "the second click corrects the first");
    assert_eq!(placed.first().map(|pair| return pair.pixel), Some([100.0, 100.0]));
    assert!(panel.map.as_ref().is_some_and(|map| return map.can_place_markers()));

    panel.select(&marker(1));
    panel.add_calibration_pair(&root, egui::pos2(0.75, 0.25));
    assert_eq!(calibration::load(&root, SAMPLE_SIZE).len(), 2);

    // The third marker lies on the line through the first two.
    panel.select(&marker(2));
    panel.add_calibration_pair(&root, egui::pos2(0.25, 0.75));
    assert!(panel.notice.as_ref().is_some_and(|notice| return notice.contains("Nothing was saved")), "{:?}", panel.notice);
    assert_eq!(calibration::load(&root, SAMPLE_SIZE).len(), 2);
    let map = panel.map.clone().expect("the map");
    assert!(map.can_place_markers(), "the markers are still on the map");
    fs::remove_dir_all(&root).expect("remove the scratch game folder");
}

#[test]
fn a_damaged_file_of_placed_markers_is_told_and_left_alone()
{
    let root = temp_root("damaged-pairs");
    let path = calibration::calibration_path(&root);
    fs::create_dir_all(path.parent().expect("a folder")).expect("create the map folder");
    fs::write(&path, "[[pair]\n").expect("write a damaged file");
    let mut panel = MapPanelState::default();
    panel.show(Ok(sample_map()));
    let map = panel.map.clone().expect("the map");
    panel.select(map.model.markers.first().expect("the first marker"));
    panel.add_calibration_pair(&root, egui::pos2(0.25, 0.25));
    assert!(panel.notice.as_ref().is_some_and(|notice| return notice.contains("calibration.toml")), "{:?}", panel.notice);
    assert_eq!(fs::read_to_string(&path).expect("the file is there"), "[[pair]\n");

    // The fixture has no game files, so the picture is one that a map before had.
    let mut kept = read_fixture(&root, None);
    kept.picture = sample_map().picture;
    kept.model.markers.clear();
    let notes = read_fixture(&root, Some(&kept)).model.notes().to_vec();
    assert!(notes.iter().any(|note| return note.contains("were not used") && note.contains("calibration.toml")), "{notes:?}");
    fs::remove_dir_all(&root).expect("remove the scratch game folder");
}

/// The San Andreas fixture save, picked in a window on `game_root`.
fn fixture_source() -> SaveSource
{
    let mut source = SaveSource::default();
    source.pick(
        crate::test_support::repository_root().join("packages/gta-sa/fixtures/progress_fixture.b"),
    );
    return source;
}

fn read_fixture(game_root: &Path, kept: Option<&ShownMap>) -> ShownMap
{
    let request = fixture_source().request(game_root);
    return match ShownMap::read(&request, &ManualMarks::default(), kept)
    {
        Ok(map) => map,
        Err(message) => panic!("the fixture has a map: {message}"),
    };
}

fn ids(map: &ShownMap) -> Vec<(String, String)>
{
    return map
        .model
        .markers
        .iter()
        .map(|marker| return (marker.category.clone(), marker.item_id.clone()))
        .collect();
}

#[test]
fn a_save_with_another_checklist_gets_its_own_markers_on_the_same_picture()
{
    let root = temp_root("other-checklist");
    let fresh = read_fixture(&root, None);
    assert!(!fresh.model.markers.is_empty());
    let picture = sample_map().picture;

    // What a GTA IV episode leaves behind: the package and the picture, but
    // none of the base game's markers.
    let mut kept = read_fixture(&root, None);
    kept.picture = picture.clone();
    kept.model.markers.clear();
    kept.model.layout.notes = vec!["No markers for `tags`".to_string()];
    let read = read_fixture(&root, Some(&kept));
    assert_eq!(ids(&read), ids(&fresh));
    assert!(!read.model.notes().iter().any(|note| return note.contains("No markers for")), "{:?}", read.model.notes());
    let same = |map: &ShownMap| return map.picture.as_ref().zip(picture.as_ref()).is_some_and(|(left, right)| return Arc::ptr_eq(left, right));
    assert!(same(&read), "the picture is not read again");
    assert!(read.can_place_markers());

    // And the other way: markers of items this save's checklist lacks.
    let mut kept = read_fixture(&root, None);
    kept.picture = picture.clone();
    kept.model.markers.push(marker("tags", "of-another-game", "Elsewhere", MarkerState::Missing, None));
    let read = read_fixture(&root, Some(&kept));
    assert_eq!(ids(&read), ids(&fresh));
    fs::remove_dir_all(&root).expect("remove the scratch game folder");
}

#[test]
fn a_read_that_still_runs_never_reaches_the_next_game()
{
    let context = egui::Context::default();
    let mut panel = MapPanelState::default();
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let (finished, done) = std::sync::mpsc::channel::<()>();
    panel.load.start_if_behind(&context, 1, move || {
        let _ = wait.recv_timeout(std::time::Duration::from_secs(20));
        let _ = finished.send(());
        return Ok(sample_map());
    });
    panel.close_game();
    let _ = release.send(());
    done.recv_timeout(std::time::Duration::from_secs(20)).expect("the old read ends");
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(!panel.is_loading());
    assert!(panel.load.take_finished().is_none(), "the old game's map is dropped");
}

/// The shapes of a map can take longer than the rest of it. Then the map is there first,
/// also for the saves that are read until then.
#[test]
fn a_map_becomes_sharp_when_its_shapes_are_there()
{
    let context = egui::Context::default();
    let mut panel = MapPanelState::default();
    let (shapes, coming) = std::sync::mpsc::channel();
    let mut map = sample_map();
    map.late_shapes = Some(LateShapes::of(coming));
    let blurred = map.picture.clone().expect("a picture");
    let counted_blurred = Arc::clone(&map.land_search);
    let shown = |panel: &MapPanelState| return panel.map.as_ref().and_then(|map| return map.picture.clone()).expect("a picture");
    panel.show(Ok(map));
    panel.follow_sharpening(&context);
    assert!(panel.is_sharpening());
    assert!(Arc::ptr_eq(&shown(&panel), &blurred));

    // Another save is read meanwhile, with the picture that is there.
    let mut other = sample_map();
    other.picture = Some(Arc::clone(&blurred));
    panel.show(Ok(other));
    let corner = |x: f32, y: f32| return Corner { place: [x, y], color: [200, 30, 40] };
    let drawing = MapDrawing::flat(vec![corner(0.0, 0.0), corner(9.0, 0.0), corner(0.0, 9.0)], vec![[0, 1, 2]]);
    shapes.send(Ok(drawing)).expect("somebody waits for them");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while panel.is_sharpening() && std::time::Instant::now() < until
    {
        std::thread::sleep(std::time::Duration::from_millis(5));
        panel.follow_sharpening(&context);
    }
    assert!(!Arc::ptr_eq(&shown(&panel), &blurred));
    assert_eq!(shown(&panel).size(), blurred.size());
    let last = panel.last_read.as_ref().and_then(|map| return map.picture.clone()).expect("a picture");
    assert!(Arc::ptr_eq(&last, &shown(&panel)), "the next save is read with the sharp one");
    assert!(panel.map.as_ref().is_some_and(|map| return !Arc::ptr_eq(&map.land_search, &counted_blurred)), "its land is counted on the sharp one");
}

#[test]
fn a_map_that_nobody_waits_to_see_is_there_once_it_is_sharp()
{
    let (shapes, coming) = std::sync::mpsc::channel();
    let mut map = sample_map();
    map.late_shapes = Some(LateShapes::of(coming));
    let blurred = map.picture.clone().expect("a picture");
    let slow = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(30));
        let corner = |x: f32, y: f32| return Corner { place: [x, y], color: [200, 30, 40] };
        let drawing = MapDrawing::flat(vec![corner(0.0, 0.0), corner(9.0, 0.0), corner(0.0, 9.0)], vec![[0, 1, 2]]);
        return shapes.send(Ok(drawing)).is_ok();
    });
    let sharp = map.once_sharp().picture.expect("a picture");
    assert!(slow.join().expect("the shapes are read"));
    assert!(!Arc::ptr_eq(&sharp, &blurred));

    let as_it_is = sample_map();
    let picture = as_it_is.picture.clone().expect("a picture");
    assert!(as_it_is.once_sharp().picture.is_some_and(|same| return Arc::ptr_eq(&same, &picture)), "a map without shapes that come later stays as it is");
}

#[test]
fn shapes_that_cannot_be_read_leave_the_map_as_it_is_and_say_why()
{
    let context = egui::Context::default();
    let mut panel = MapPanelState::default();
    let (shapes, coming) = std::sync::mpsc::channel();
    let mut map = sample_map();
    map.late_shapes = Some(LateShapes::of(coming));
    let picture = map.picture.clone().expect("a picture");
    panel.show(Ok(map));
    shapes.send(Err("no city here".to_string())).expect("somebody waits for them");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop
    {
        panel.follow_sharpening(&context);
        if !panel.is_sharpening() || std::time::Instant::now() > until
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let map = panel.map.as_ref().expect("the map");
    assert!(map.picture.as_ref().is_some_and(|shown| return Arc::ptr_eq(shown, &picture)));
    assert!(map.model.notes().iter().any(|note| return note == "no city here"), "{:?}", map.model.notes());
}

/// The map on the screen can be that of the save before.
#[test]
fn a_route_asked_for_while_a_save_is_read_starts_from_that_save()
{
    let context = egui::Context::default();
    let mut panel = MapPanelState::default();
    let (before, now) = ([1.0, 1.0], [30.0, 40.0]);
    let map_from = |place: [f64; 2]| {
        let mut map = sample_map();
        map.model.players = vec![PlayerPlace { name: None, world: place, area: None, is_start: false, is_home: false, is_played: true, is_live: false }];
        return map;
    };
    panel.show(Ok(map_from(before)));
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let read = map_from(now);
    panel.load.start_if_behind(&context, 1, move || {
        let _ = wait.recv_timeout(std::time::Duration::from_secs(20));
        return Ok(read);
    });
    panel.want_route(None);
    assert!(panel.route.is_none() && panel.route_wanted, "the save is still being read");
    let _ = release.send(());
    let result = loop
    {
        if let Some(result) = panel.load.take_finished()
        {
            break result;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    panel.show(result);
    panel.plan_wanted_route(None);
    assert_eq!(panel.route.as_ref().map(MapRoute::here), Some(now));
}

#[test]
fn a_link_the_shown_map_lacks_waits_for_the_save_being_read()
{
    let context = egui::Context::default();
    let mut panel = MapPanelState::default();
    let mut map = sample_map();
    map.model.markers.clear();
    panel.show(Ok(map));
    panel.load.start_if_behind(&context, 1, || return Ok(sample_map()));
    panel.follow_link("demo:tags:tag-2".to_string());
    panel.open_link();
    assert_eq!(panel.notice, None, "the save being read may have the marker");
    let started = std::time::Instant::now();
    while panel.map.as_ref().is_none_or(|map| return map.model.markers.is_empty())
    {
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "the read never ended");
        if let Some(result) = panel.load.take_finished()
        {
            panel.show(result);
        }
    }
    panel.open_link();
    assert_eq!(panel.selected.as_ref().map(|key| return key.item.as_str()), Some("tag-2"));
}

#[test]
fn a_save_that_cannot_be_read_hides_the_map_and_keeps_its_picture()
{
    let mut panel = MapPanelState::default();
    panel.show(Ok(sample_map()));
    panel.show(Err("half written".to_string()));
    assert!(panel.map.is_none(), "an older save's states are not shown for this one");
    assert!(panel.last_read.as_ref().is_some_and(|map| return map.picture.is_some()));
    panel.close_game();
    assert!(panel.last_read.is_none(), "another game has another picture");
}

/// Let the panel read until nothing is left to read.
fn follow(panel: &mut MapPanelState, source: &SaveSource, game_root: &Path)
{
    let context = egui::Context::default();
    let marks = ManualMarks::default();
    let started = std::time::Instant::now();
    loop
    {
        panel.follow(&context, source, MapReading { install_root: game_root, marks: &marks, is_running: false });
        if !panel.is_loading()
        {
            return;
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(120), "the read never ended");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn reload_takes_up_a_changed_map_file_of_the_users()
{
    let root = temp_root("own-map-file");
    let write_places = |first: &str| {
        let path = crate::capabilities::world_map::own_files::own_map_path(&root);
        fs::create_dir_all(path.parent().expect("a folder")).expect("create the map folder");
        fs::write(&path, format!("[[layer]]\ncategory = \"schools\"\npositions = [{first}, [2.0, 2.0], [3.0, 3.0]]\n"))
            .expect("write the map file");
    };
    let first_school = |panel: &MapPanelState| {
        let map = panel.map.clone().expect("a map");
        return map
            .model
            .markers
            .iter()
            .find(|marker| return marker.category == "schools")
            .and_then(|marker| return marker.world);
    };
    let mut source = fixture_source();
    let mut panel = MapPanelState::default();
    write_places("[1.0, 1.0]");
    follow(&mut panel, &source, &root);
    assert_eq!(first_school(&panel), Some([1.0, 1.0]));

    write_places("[9.0, 9.0]");
    source.read_again();
    follow(&mut panel, &source, &root);
    assert_eq!(first_school(&panel), Some([1.0, 1.0]), "a newer save keeps the map as it is");
    panel.reload_from_files();
    follow(&mut panel, &source, &root);
    assert_eq!(first_school(&panel), Some([9.0, 9.0]));
    fs::remove_dir_all(&root).expect("remove the scratch game folder");
}

#[test]
fn ground_that_the_picture_does_not_show_has_no_name_on_the_map()
{
    let root = temp_root("far-ground");
    let path = crate::capabilities::world_map::own_files::own_map_path(&root);
    fs::create_dir_all(path.parent().expect("a folder")).expect("create the map folder");
    let square = |name: &str, side: f64, from: f64| {
        let to = from + side;
        return format!("[[area]]\nname = \"{name}\"\noutline = [[{from:.1}, {from:.1}], [{to:.1}, {from:.1}], [{to:.1}, {to:.1}], [{from:.1}, {to:.1}]]\n");
    };
    fs::write(&path, square("Harbour", 200.0, 0.0) + &square("Far Country", 200.0, 90_000.0)).expect("write the map file");
    let mut map = read_fixture(&root, None);
    map.picture = sample_map().picture;
    map.fit_transform();
    let names: Vec<&str> = map.districts.iter().map(|district| return district.name.as_str()).collect();
    assert_eq!(names, ["Harbour"]);
    fs::remove_dir_all(&root).expect("remove the scratch game folder");
}

#[test]
fn places_for_a_category_that_the_game_does_not_have_are_told()
{
    let root = temp_root("unknown-category");
    let path = crate::capabilities::world_map::own_files::own_map_path(&root);
    fs::create_dir_all(path.parent().expect("a folder")).expect("create the map folder");
    fs::write(&path, "[[layer]]\ncategory = \"schols\"\npositions = [[1.0, 1.0]]\n").expect("write the map file");
    let map = read_fixture(&root, None);
    assert!(map.model.notes().iter().any(|note| return note.contains("`schols`")), "{:?}", map.model.notes());
    fs::remove_dir_all(&root).expect("remove the scratch game folder");
}

#[test]
fn a_search_lists_markers_and_gives_the_list_from_before_back()
{
    let mut panel = MapPanelState::default();
    let before = panel.listing;
    assert_ne!(before, MapListing::Markers);
    panel.search = "bar".to_string();
    panel.list_what_is_found();
    assert_eq!(panel.listing, MapListing::Markers);
    // The categories of what was found can be looked at too, for as long as somebody searches.
    panel.listing = MapListing::Categories;
    panel.search.push('n');
    panel.list_what_is_found();
    assert_eq!(panel.listing, MapListing::Categories);
    panel.listing = MapListing::Markers;
    panel.search.clear();
    panel.list_what_is_found();
    assert_eq!(panel.listing, before);
    // Who looked at the markers before still does.
    panel.listing = MapListing::Markers;
    panel.search = "barn".to_string();
    panel.list_what_is_found();
    panel.search.clear();
    panel.list_what_is_found();
    assert_eq!(panel.listing, MapListing::Markers);
}

#[test]
fn another_page_can_ask_for_one_category_alone_before_the_map_is_there()
{
    let mut panel = MapPanelState { region: Some("Los Santos".to_string()), only_now: true, ..MapPanelState::default() };
    panel.show_alone(vec!["tags".to_string()], true);
    let map = sample_map();
    let (canvas, picture) = (egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(400.0, 400.0)), vec2(200.0, 200.0));
    panel.fit_if_wanted(&map, canvas, picture);
    assert_eq!(panel.hidden_categories, BTreeSet::from(["jumps".to_string()]));
    assert_eq!((panel.region.as_ref(), panel.only_missing, panel.only_now), (None, true, false));
    // It is a wish for once: what the user shows again stays.
    panel.hidden_categories.clear();
    panel.fit_wanted = true;
    panel.fit_if_wanted(&map, canvas, picture);
    assert!(panel.hidden_categories.is_empty());
    panel.show_alone(vec!["tags".to_string(), "jumps".to_string()], true);
    panel.fit_if_wanted(&map, canvas, picture);
    assert!(panel.hidden_categories.is_empty(), "both were asked for");
}
