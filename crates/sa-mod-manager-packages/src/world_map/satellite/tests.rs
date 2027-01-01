use std::sync::Arc;

use sa_mod_manager_foundation::test_support::test_fixture_root;
use sa_mod_manager_world_scene::{Face, Model, PackedTexture, PixelForm, Placed, Shape, Surface, World};

use super::super::schema::parse_world_map;
use super::*;

const MAP: &str = r#"
no_markers = "a sample"

[image]
source = { owner_file = true }
satellite = { codec = "demo.world" }

[transform]
world_min = [-600.0, -600.0]
world_max = [600.0, 600.0]
image_y_down = true
"#;

/// A red square of 200 by 200 metres, a hundred metres to the right of the middle and
/// two hundred above it, on a green plain.
struct Plain
{
    asked: Arc<AtomicUsize>,
    has_shapes: bool,
}

fn square(half: f32, color: [u8; 4]) -> Shape
{
    return Shape {
        places: vec![[-half, -half, 0.0], [half, -half, 0.0], [half, half, 0.0], [-half, half, 0.0]],
        on_texture: vec![[0.0; 2]; 4],
        light: vec![[255; 4]; 4],
        surfaces: vec![Surface { color, ..Surface::default() }],
        faces: vec![Face { corners: [0, 1, 2], surface: 0 }, Face { corners: [0, 2, 3], surface: 0 }],
        textures: Vec::new(),
    };
}

impl WorldFiles for Plain
{
    fn world(&self) -> Result<Option<World>, AppError>
    {
        let model = |shape: &str, reach: f32| return Model { shape: shape.to_string(), reach, ..Model::default() };
        let placed = |model: u32, place: [f32; 3]| return Placed { model, place, ..Placed::default() };
        let world = World {
            models: vec![model("plain", 1000.0), model("square", 150.0)],
            placed: vec![placed(0, [0.0; 3]), placed(1, [100.0, 200.0, 1.0])],
            ..World::default()
        };
        return Ok(Some(world));
    }

    fn shapes(&self, names: &[&str], _: f32) -> Result<Option<Vec<Shape>>, AppError>
    {
        self.asked.fetch_add(names.len(), Ordering::Relaxed);
        if !self.has_shapes
        {
            return Err(AppError::Usage("the archive is torn".to_string()));
        }
        let shape = |name: &&str| return if *name == "plain" { square(700.0, [30, 200, 30, 255]) } else { square(100.0, [200, 30, 30, 255]) };
        return Ok(Some(names.iter().map(shape).collect()));
    }

    fn textures(&self, names: &[&str], _: Option<u32>) -> Result<Option<Vec<Vec<PackedTexture>>>, AppError>
    {
        return Ok(Some(names.iter().map(|_| return Vec::new()).collect()));
    }
}

fn source() -> SatelliteSource
{
    return parse_world_map(MAP).expect("the map parses").satellite.expect("it has a satellite view");
}

/// The plain under a picture of 600 by 600 points, two metres each.
fn satellite(folder: &Path, identity: &str, has_shapes: bool) -> (Satellite, Arc<AtomicUsize>)
{
    let asked = Arc::new(AtomicUsize::new(0));
    let files = Plain { asked: Arc::clone(&asked), has_shapes };
    return (Satellite::over(Box::new(files), identity, &source(), folder, [600, 600]).expect("it opens"), asked);
}

/// Red, green and blue of the point at a place of the world, in the picture of one level.
fn point_at(satellite: &Satellite, level: usize, world: [f32; 2]) -> [u8; 3]
{
    let step = 1200.0 / pyramid::counted(satellite.pyramid().level_size(level)[0]);
    // cast: allow the places in here lie on the picture
    let [column, row] = [(world[0] + 600.0) / step, (600.0 - world[1]) / step].map(|at| return at as usize);
    let place = TilePlace { level, column: column / 510, row: row / 510 };
    let tile = satellite.tile(place).expect("it is read").expect("it is on the picture");
    // The first point of each row and the first row are the border.
    let mut rows = tile.points.chunks(tile.width).skip(row % 510).skip(1);
    return *rows.next().and_then(|row| return row.iter().skip(column % 510).nth(1)).expect("it is in the tile");
}

fn is_red(satellite: &Satellite, level: usize, world: [f32; 2]) -> bool
{
    let [red, green, _] = point_at(satellite, level, world);
    return red > green;
}

/// A hall of 400 by 400 metres that is only seen from close by, and a simple version of it.
struct Hall;

/// One plain colour, blue first, that says that nothing of it is there.
fn see_through(name: &str, color: [u8; 3]) -> PackedTexture
{
    let [red, green, blue] = color;
    return PackedTexture { name: name.to_string(), width: 1, height: 1, form: PixelForm::Bgra, is_open: true, sizes: vec![vec![blue, green, red, 0]] };
}

impl WorldFiles for Hall
{
    fn world(&self) -> Result<Option<World>, AppError>
    {
        let model = |shape: &str| return Model { shape: shape.to_string(), textures: "doors walls".to_string(), reach: 300.0, ..Model::default() };
        let placed = |model: u32| return Placed { model, ..Placed::default() };
        return Ok(Some(World { models: vec![model("hall"), model("simple")], placed: vec![placed(0)], near_only: 1, far: vec![placed(1)], ..World::default() }));
    }

    fn shapes(&self, names: &[&str], _: f32) -> Result<Option<Vec<Shape>>, AppError>
    {
        let shape = |name: &&str| {
            let mut shape = square(200.0, [255; 4]);
            shape.surfaces = vec![Surface { texture: "wall".to_string(), color: [255; 4], is_solid: true }];
            if *name == "simple"
            {
                shape.textures = vec![see_through("wall", [30, 200, 30])];
            }
            return shape;
        };
        return Ok(Some(names.iter().map(shape).collect()));
    }

    fn textures(&self, names: &[&str], _: Option<u32>) -> Result<Option<Vec<Vec<PackedTexture>>>, AppError>
    {
        let set = |name: &&str| return vec![if *name == "walls" { see_through("wall", [200, 30, 30]) } else { see_through("door", [30, 30, 200]) }];
        return Ok(Some(names.iter().map(set).collect()));
    }
}

#[test]
fn from_afar_the_simple_version_is_seen_and_a_texture_comes_from_the_nearest_place()
{
    let folder = test_fixture_root("satellite-hall");
    let hall = Satellite::over(Box::new(Hall), "files 1", &source(), &folder, [600, 600]).expect("it opens");
    hall.make(&|_| return true).expect("it is painted");
    let [red, green, blue] = point_at(&hall, hall.whole_level(), [20.0, 20.0]);
    assert!(green > red && green > blue, "its own texture, and no hole in it: {red} {green} {blue}");
    let [red, green, blue] = point_at(&hall, hall.pyramid().finest(), [20.0, 20.0]);
    assert!(red > green && red > blue, "the one of the second set: {red} {green} {blue}");
}

/// A red hall, a green version of it that names it as what it stands for, and above both a blue
/// one for the whole district. Far away, and not in the picture, stand more that wear the same.
struct District
{
    asked: Arc<Mutex<Vec<String>>>,
}

impl WorldFiles for District
{
    fn world(&self) -> Result<Option<World>, AppError>
    {
        let models = ["hall", "simple", "district", "elsewhere"].map(|shape| return Model { shape: shape.to_string(), reach: 300.0, ..Model::default() }).to_vec();
        let placed = |model: u32, height: f32, simple: Option<u32>| return Placed { model, place: [0.0, 0.0, height], simple, ..Placed::default() };
        let elsewhere = Placed { place: [90_000.0, 0.0, 0.0], ..placed(3, 0.0, None) };
        return Ok(Some(World { models, placed: vec![placed(0, 0.0, Some(1))], near_only: 1, far: vec![placed(2, 20.0, None), placed(1, 10.0, Some(0)), elsewhere], ..World::default() }));
    }

    fn shapes(&self, names: &[&str], _: f32) -> Result<Option<Vec<Shape>>, AppError>
    {
        self.asked.lock().expect("nobody failed").extend(names.iter().map(|name| return (*name).to_string()));
        let color = |name: &str| return match name { "hall" => [200, 30, 30, 255], "simple" => [30, 200, 30, 255], _ => [30, 30, 200, 255] };
        return Ok(Some(names.iter().map(|name| return square(200.0, color(name))).collect()));
    }

    fn textures(&self, names: &[&str], _: Option<u32>) -> Result<Option<Vec<Vec<PackedTexture>>>, AppError>
    {
        return Ok(Some(names.iter().map(|_| return Vec::new()).collect()));
    }
}

#[test]
fn of_versions_that_lie_over_each_other_only_the_closest_one_is_painted()
{
    let folder = test_fixture_root("satellite-district");
    let asked = Arc::new(Mutex::new(Vec::new()));
    let district = Satellite::over(Box::new(District { asked: Arc::clone(&asked) }), "files 1", &source(), &folder, [600, 600]).expect("it opens");
    assert_eq!(district.world().expect("it is read").far.len(), 3, "whoever draws it otherwise gets all of them");
    district.make(&|_| return true).expect("it is painted");
    let [red, green, blue] = point_at(&district, district.whole_level(), [20.0, 20.0]);
    assert!(green > red && green > blue, "{red} {green} {blue}");
    assert!(!asked.lock().expect("nobody failed").iter().any(|name| return name == "elsewhere" || name == "district"), "what is not in the picture is not read for it");
    let [red, green, blue] = point_at(&district, district.pyramid().finest(), [20.0, 20.0]);
    assert!(red > green && red > blue, "close by it is there itself: {red} {green} {blue}");
}

#[test]
fn the_world_lies_under_the_map_in_every_size_and_is_painted_once()
{
    let folder = test_fixture_root("satellite-whole");
    let (first, asked) = satellite(&folder, "files 1", true);
    assert!(!first.is_made());
    let furthest = Mutex::new(0.0_f32);
    let told = |share: f32| {
        let mut furthest = furthest.lock().expect("nobody failed");
        *furthest = furthest.max(share);
        return true;
    };
    first.make(&told).expect("it is painted");
    assert!((*furthest.lock().expect("nobody failed") - 1.0).abs() < 0.001);
    assert!(first.is_made() && asked.load(Ordering::Relaxed) >= 2);
    let (again, asked) = satellite(&folder, "files 1", true);
    assert!(again.is_made());
    for level in again.whole_level()..=again.pyramid().coarsest()
    {
        assert!(is_red(&again, level, [100.0, 200.0]), "level {level}");
        assert!(!is_red(&again, level, [100.0, -200.0]) && !is_red(&again, level, [-100.0, 200.0]), "level {level}");
    }
    assert_eq!(asked.load(Ordering::Relaxed), 0, "all of it was kept");
}

#[test]
fn the_closest_tiles_add_detail_without_enlarging_the_overview()
{
    let map = Pyramid::of([2048, 3072], 9000.0, CLOSEST_STEP);
    assert_eq!(map.level_size(Pyramid::BASE_LEVEL), [2048, 3072]);
    assert_eq!(map.level_size(map.finest()), [524_288, 786_432]);
    assert_eq!(map.level_size(map.coarsest()), [256, 384]);
    let folder = test_fixture_root("satellite-scale");
    let (plain, _) = satellite(&folder, "same", true);
    assert_eq!(plain.pyramid().level_size(plain.whole_level()), [1200, 1200]);
    assert_eq!(plain.pyramid().level_size(plain.pyramid().finest()), [76_800, 76_800]);
}

#[test]
fn what_is_seen_from_close_by_is_painted_when_it_is_asked_for()
{
    let folder = test_fixture_root("satellite-close");
    let (first, asked) = satellite(&folder, "files 1", true);
    let finest = first.pyramid().finest();
    assert!(finest < first.whole_level());
    assert!(is_red(&first, finest, [20.0, 120.0]) && !is_red(&first, finest, [-10.0, 90.0]));
    assert!(asked.load(Ordering::Relaxed) > 0 && !first.is_made());
    let (again, asked) = satellite(&folder, "files 1", true);
    assert!(is_red(&again, finest, [20.0, 120.0]));
    assert_eq!(asked.load(Ordering::Relaxed), 0);
}

#[test]
fn a_cache_only_read_never_renders_and_a_damaged_tile_can_be_replaced()
{
    let folder = test_fixture_root("satellite-saved-only");
    let (first, asked) = satellite(&folder, "one", true);
    let place = TilePlace { level: first.pyramid().finest(), column: 1, row: 1 };
    assert!(!first.has_saved_tile(place));
    assert!(first.saved_tile(place).is_none());
    assert_eq!(asked.load(Ordering::Relaxed), 0);
    first.tile(place).expect("paint").expect("on map");
    assert!(first.has_saved_tile(place));

    let (again, asked) = satellite(&folder, "one", true);
    assert!(again.has_saved_tile(place));
    assert!(again.saved_tile(place).is_some());
    again.tiles.keep(place, &Piece { width: 1, height: 1, points: vec![[0; 3]] }).expect("short tile");
    assert!(again.saved_tile(place).is_none());
    assert!(!again.has_saved_tile(place));
    assert_eq!(asked.load(Ordering::Relaxed), 0);
    again.tile(place).expect("replace").expect("on map");
    assert!(again.has_saved_tile(place));
    assert!(asked.load(Ordering::Relaxed) > 0);
}

#[test]
fn what_is_painted_for_a_file_is_not_kept()
{
    let folder = test_fixture_root("satellite-passing");
    let (first, _) = satellite(&folder, "files 1", true);
    let level = first.pyramid().finest();
    let place = TilePlace { level, column: 1, row: 1 };
    let passing = first.passing_tile(place).expect("it is painted").expect("it is on the picture");
    let (again, asked) = satellite(&folder, "files 1", true);
    let kept = again.tile(place).expect("it is painted").expect("it is on the picture");
    assert!(asked.load(Ordering::Relaxed) > 0, "nothing was kept, so it is painted again");
    assert_eq!([passing.width, passing.height], [kept.width, kept.height]);
    assert_eq!(passing.points, kept.points);
    assert!(first.passing_tile(TilePlace { level, column: 10_000, row: 0 }).expect("nothing went wrong").is_none());
}

#[test]
fn other_files_of_the_game_are_painted_anew_and_only_two_worlds_are_kept()
{
    let folder = test_fixture_root("satellite-others");
    for identity in ["files 1", "files 2", "files 3"]
    {
        let (world, _) = satellite(&folder, identity, true);
        assert!(!world.is_made(), "{identity}");
        world.make(&|_| return true).expect("it is painted");
    }
    assert!(satellite(&folder, "files 3", true).0.is_made());
    assert!(!satellite(&folder, "files 1", true).0.is_made());
}

#[test]
fn a_world_that_nobody_waits_for_or_that_cannot_be_read_is_not_made()
{
    let folder = test_fixture_root("satellite-torn");
    let (stopped, _) = satellite(&folder, "files 1", true);
    assert!(stopped.make(&|_| return false).is_err());
    assert!(!stopped.is_made());
    let (torn, _) = satellite(&folder, "files 2", false);
    let reason = torn.make(&|_| return true).expect_err("its shapes cannot be read").to_string();
    assert!(reason.contains("the archive is torn"), "{reason}");
    assert!(!torn.is_made());
}

#[test]
fn a_game_whose_numbers_grow_the_other_way_has_its_corner_told_the_same_way()
{
    let points = |world: [[f64; 2]; 2]| {
        let [upper, lower] = world;
        let map = MAP.replace("world_min = [-600.0, -600.0]\nworld_max = [600.0, 600.0]\n", "");
        let pairs = format!("calibration = [{{ world = {upper:?}, pixel = [0.0, 0.0] }}, {{ world = {lower:?}, pixel = [600.0, 600.0] }}]\n");
        let source = parse_world_map(&format!("{map}{pairs}")).expect("the map parses").satellite.expect("it has a satellite view");
        return straight_over(&MapTransform::fit(&source.transform, 600.0, 600.0).expect("it fits"), [600, 600]);
    };
    assert_eq!(points([[-600.0, 600.0], [600.0, -600.0]]), Some(([-600.0, 600.0], [1200.0, 1200.0])));
    // The first number grows to the left and the second one downwards, and the picture is a little too high.
    assert_eq!(points([[700.0, -500.0], [-500.0, 660.0]]), Some(([-700.0, 500.0], [1200.0, 1160.0])));
    assert_eq!(points([[700.0, -500.0], [-500.0, 100.0]]), None, "half as high as wide");
}

#[test]
fn squares_beside_each_other_are_painted_after_each_other()
{
    let mut places: Vec<[usize; 2]> = (0..4).flat_map(|row| return (0..4).map(move |column| return [column, row])).collect();
    places.sort_by_key(|place| return along_a_z(*place));
    assert_eq!(places.get(..8), Some([[0, 0], [1, 0], [0, 1], [1, 1], [2, 0], [3, 0], [2, 1], [3, 1]].as_slice()));
}

#[test]
fn neighbouring_renders_share_texture_reads_even_when_their_sets_only_overlap()
{
    use sa_mod_manager_world_view::Solids;
    use std::sync::Barrier;

    struct Street
    {
        start: Barrier,
        seen: Mutex<Vec<String>>,
    }

    impl WorldFiles for Street
    {
        fn world(&self) -> Result<Option<World>, AppError>
        {
            return Ok(None);
        }

        fn shapes(&self, _: &[&str], _: f32) -> Result<Option<Vec<Shape>>, AppError>
        {
            self.start.wait();
            return Ok(Some(vec![square(2.0, [255; 4])]));
        }

        fn textures(&self, names: &[&str], _: Option<u32>) -> Result<Option<Vec<Vec<PackedTexture>>>, AppError>
        {
            // Each parallel request also has to cope with a partial reply.
            let names = names.iter().take(3);
            let mut seen = self.seen.lock().expect("reads");
            let answer = names.map(|name| {
                seen.push(name.to_string());
                return Vec::new();
            }).collect();
            return Ok(Some(answer));
        }
    }

    let shared = (0..60).map(|index| return index.to_string()).collect::<Vec<_>>().join(" ");
    let models = ["east", "west"].iter().map(|name| return Model { textures: format!("{shared} {name}"), ..Model::default() }).collect();
    let world = SortedWorld::of(Arc::new(World { models, ..World::default() }), true);
    let files = Street { start: Barrier::new(2), seen: Mutex::default() };
    let (shelf, readers) = (Mutex::default(), Readers::default());
    let read = |model| {
        let hands = shelf::Hands::new((&world, Wanted::OnePlace), (&shelf, &readers), &files);
        assert!(hands.solids(&[model], 0.0).first().is_some_and(Option::is_some));
    };
    std::thread::scope(|scope| {
        scope.spawn(|| read(0));
        read(1);
    });
    let mut seen = files.seen.into_inner().expect("textures");
    assert_eq!(seen.len(), 62);
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 62);
}

#[test]
fn of_the_whole_world_a_set_is_read_once_and_of_one_place_only_what_is_there()
{
    let folder = test_fixture_root("satellite-sets");
    let (whole, asked) = satellite(&folder, "files 1", true);
    whole.make(&|_| return true).expect("it is painted");
    assert_eq!(asked.load(Ordering::Relaxed), 2, "the plain and the square, once each");
    let (close, asked) = satellite(&folder, "files 2", true);
    let finest = close.pyramid().finest();
    assert!(!is_red(&close, finest, [-500.0, -500.0]));
    assert_eq!(asked.load(Ordering::Relaxed), 1, "the square stands far from there");
}

#[test]
fn a_map_that_is_not_straight_has_no_satellite_view()
{
    let files = Plain { asked: Arc::default(), has_shapes: true };
    let failed = Satellite::over(Box::new(files), "files", &source(), Path::new("nowhere"), [900, 600]);
    assert!(failed.is_err_and(|reason| return reason.to_string().contains("turned or stretched")));
}

#[test]
fn a_place_beside_the_picture_has_no_tile()
{
    let folder = test_fixture_root("satellite-beside");
    let (world, _) = satellite(&folder, "files 1", true);
    let coarsest = world.pyramid().coarsest();
    let beside = [TilePlace { level: coarsest, column: 1, row: 0 }, TilePlace { level: coarsest.saturating_add(1), column: 0, row: 0 }];
    for place in beside
    {
        assert_eq!(world.tile(place).expect("nothing failed"), None);
    }
}
