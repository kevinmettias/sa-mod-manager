//! Checks against an install, run only where
//! `SA_MOD_MANAGER_REAL_GTA_IV_ROOT` names one. The install is only read.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::PathBuf;

use super::*;
use crate::{HostFileSource, MapImage};

/// The world bounds of the map image, on both axes.
const HALF_WORLD: f64 = 3000.0;
/// The shipped quarters are 512 pixels a side.
const SHIPPED_QUARTERS_SIDE: u32 = 1024;

type Reader = fn(&Scripts<'_, HostFileSource<'static>>) -> Result<ItemPlaces, CodecError>;

/// Every kind of place with the number of items that have one.
const EDITIONS: [(Edition, &[(&str, usize, Reader)]); 3] = [
    (
        Edition::Base,
        &[
            ("story missions", 91, story_missions::story_missions),
            ("races", 9, odd_jobs::races),
            ("minigames", 4, activities::minigames),
            ("exports", 10, odd_jobs::exotic_exports),
            ("assassinations", 9, odd_jobs::assassinations),
            ("friends", 19, activities::friend_activities),
            ("meetings", 22, characters::random_characters_met),
            ("girlfriends", 5, characters::girlfriends),
            ("cab jobs", 11, cab_jobs::cab_jobs),
            ("drug deliveries", 10, odd_jobs::drug_deliveries),
            ("car thefts", 30, odd_jobs::car_thefts),
            ("stunt jumps", 50, script_positions::stunt_jumps),
            ("helicopter tours", 5, script_positions::helicopter_tours),
            ("bridges", 14, script_positions::bridges),
            ("feats", 3, activities::feats),
            ("pigeons", 200, script_positions::pigeons),
            ("most wanted", 30, script_positions::most_wanted),
            ("pickups", 217, pickups::pickups),
            ("city places", 58, city_places::city_places),
        ],
    ),
    (
        Edition::LostAndDamned,
        &[
            ("story missions", 22, story_missions::lost_and_damned_missions),
            ("bike thefts", 10, odd_jobs::bike_thefts),
            ("dirty laundry", 4, odd_jobs::dirty_laundry),
            ("minigames", 4, activities::lost_and_damned_minigames),
            ("friends", 7, activities::lost_and_damned_friend_activities),
            ("meetings", 3, characters::lost_and_damned_characters),
            ("seagulls", 50, script_positions::seagulls),
            ("gang wars", 25, odd_jobs::gang_wars),
            ("bike races", 12, odd_jobs::bike_races),
            ("stunt jumps", 50, script_positions::stunt_jumps),
            ("helicopter tours", 5, script_positions::helicopter_tours),
            ("bridges", 14, script_positions::bridges),
            ("feats", 3, activities::lost_and_damned_feats),
            ("pickups", 217, pickups::pickups),
            ("city places", 64, city_places::city_places),
        ],
    ),
    (
        Edition::BalladOfGayTony,
        &[
            ("story missions", 26, story_missions::gay_tony_missions),
            ("scores", 25, story_missions::gay_tony_scores),
            ("club shifts", 8, activities::club_shifts),
            ("minigames", 7, activities::gay_tony_minigames),
            ("friends", 7, activities::gay_tony_friend_activities),
            ("meetings", 5, characters::gay_tony_characters),
            ("seagulls", 50, script_positions::seagulls),
            ("drug wars", 25, odd_jobs::drug_wars),
            ("triathlons", 3, activities::triathlons),
            ("base jumps", 15, odd_jobs::base_jumps),
            ("stunt jumps", 50, script_positions::stunt_jumps),
            ("helicopter tours", 5, script_positions::helicopter_tours),
            ("bridges", 14, script_positions::bridges),
            ("feats", 7, activities::gay_tony_feats),
            ("booty calls", 10, activities::booty_calls),
            ("pickups", 216, pickups::pickups),
            ("city places", 68, city_places::city_places),
        ],
    ),
];

/// An install without its close-zoom tiles.
struct WithoutTiles<'a>(HostFileSource<'a>);

impl FileSource for WithoutTiles<'_>
{
    fn file_len(&self, path: &str) -> Result<Option<u64>, String>
    {
        if path.ends_with("radar.img")
        {
            return Ok(None);
        }
        return self.0.file_len(path);
    }

    fn read_range(&self, path: &str, offset: u64, length: usize) -> Result<Vec<u8>, String>
    {
        return self.0.read_range(path, offset, length);
    }

    fn find_sha256_window(
        &self,
        path: &str,
        range: Range<u64>,
        fingerprint: &[u8; 32],
        step: u32,
    ) -> Result<Option<u64>, String>
    {
        return self.0.find_sha256_window(path, range, fingerprint, step);
    }
}

/// The summed color of the pixel at a fraction of the image's width and height.
fn brightness(image: &MapImage, [x, y]: [f64; 2]) -> f64
{
    let side = f64::from(image.width);
    let place = |fraction: f64| (fraction * side).clamp(0.0, side - 1.0) as usize;
    let start = (place(y) * image.width as usize + place(x)) * 4;
    return image
        .rgba
        .get(start..start + 3)
        .expect("pixel inside the image")
        .iter()
        .map(|channel| f64::from(*channel))
        .sum();
}

/// The mean difference between two images of the same map once every quarter
/// of the first is put back `outwards` pixels from the middle.
fn difference(quarters: &MapImage, tiles: &MapImage, outwards: f64) -> f64
{
    let side = f64::from(quarters.width);
    let mut sum = 0.0;
    let mut count = 0.0;
    for row in (8..quarters.height - 8).step_by(3)
    {
        for column in (8..quarters.width - 8).step_by(3)
        {
            let [x, y] = [column, row].map(|pixel| (f64::from(pixel) + 0.5) / side);
            let read = |place: f64| place + outwards / side * if place < 0.5 { 1.0 } else { -1.0 };
            sum += (brightness(quarters, [read(x), read(y)]) - brightness(tiles, [x, y])).abs();
            count += 1.0;
        }
    }
    return sum / count;
}

/// Whether the area, a box, has the place inside.
fn holds(area: &areas::Area, place: &[f64; 2]) -> bool
{
    let [[left, bottom], _, [right, top], _] = area.outline;
    let [x, y] = *place;
    return (left..=right).contains(&x) && (bottom..=top).contains(&y);
}

#[test]
fn a_real_install_gives_the_map_and_every_marker()
{
    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_IV_ROOT").map(PathBuf::from) else
    {
        eprintln!("real_data gta-iv map: skipped (SA_MOD_MANAGER_REAL_GTA_IV_ROOT is not set)");
        return;
    };
    // The readers in the table are for one type of source, so it lives as long
    // as the test program.
    let files = HostFileSource::new(Box::leak(root.clone().into_boxed_path()));

    let map = PauseMap::open(&files).expect("read the map").expect("the install has a map");
    assert_eq!(map.skipped(), None);
    let tiles = map.decode(&files, 1536).expect("decode the map");
    let on_land = |[x, y]: &[f64; 2]| {
        let place = [0.5 + x / HALF_WORLD / 2.0, 0.5 - y / HALF_WORLD / 2.0];
        return brightness(&tiles, place) > 6.0;
    };
    for (edition, readers) in EDITIONS
    {
        let scripts = Scripts::open(&files, edition).expect("the edition has scripts");
        for (name, count, read) in readers
        {
            let places = read(&scripts).expect(name);
            let positions: Vec<[f64; 2]> = match &places
            {
                ItemPlaces::Listed(positions) => positions.clone(),
                ItemPlaces::Raised(places) => places.iter().map(|(place, _)| return *place).collect(),
                ItemPlaces::Spans(spans) => spans.iter().map(|span| return span.start).collect(),
                ItemPlaces::Named(items) => items.iter().map(|(_, position)| *position).collect(),
                ItemPlaces::Chosen(choices) => choices.iter().map(|choice| choice.place).collect(),
                ItemPlaces::Told(told) => told.iter().map(|spot| spot.place).collect(),
            };
            let on_land = positions.iter().filter(|position| on_land(position)).count();
            eprintln!("{edition:?} {name}: {} found, {on_land} on drawn land", positions.len());
            assert_eq!(positions.len(), *count, "{name}");
            // Three quarters of the image is open sea.
            assert!(on_land * 10 >= count * 7, "{name}: {on_land} of {count} on land");
            if let ItemPlaces::Spans(spans) = &places
            {
                let lengths = || return spans.iter().map(|Span { start, end }| return (end[0] - start[0]).hypot(end[1] - start[1]));
                let (shortest, longest) = (lengths().fold(f64::MAX, f64::min), lengths().fold(0.0, f64::max));
                eprintln!("{edition:?} {name}: {shortest:.0} to {longest:.0} m long");
                assert!(shortest > 10.0 && longest < 250.0, "{name}: {shortest} to {longest}");
            }
        }
    }

    for edition in [Edition::Base, Edition::LostAndDamned, Edition::BalladOfGayTony]
    {
        tell_things(&city_things::city_things(&files, edition).expect("the things in the city"), edition);
        assert!(!city_things::city_thing_files(&files, edition).expect("the files").archives.is_empty());
    }

    let areas = areas::areas(&files).expect("read the areas");
    let names: BTreeSet<&str> = areas.iter().map(|area| return area.name.as_str()).collect();
    eprintln!("areas: {} outlines, {} names", areas.len(), names.len());
    assert!(areas.len() > 200 && names.len() > 60, "{names:?}");
    let scripts = Scripts::open(&files, Edition::Base).expect("the base game has scripts");
    let pigeons = script_positions::pigeons(&scripts).expect("read the pigeons");
    let ItemPlaces::Raised(pigeons) = pigeons else
    {
        panic!("{pigeons:?}");
    };
    let in_an_area = pigeons.iter().filter(|(place, _)| return areas.iter().any(|area| return holds(area, place))).count();
    eprintln!("areas: {in_an_area} of {} pigeons inside one", pigeons.len());
    assert!(in_an_area * 100 >= pigeons.len() * 95, "{in_an_area} pigeons");

    let ItemPlaces::Named(police) = police_cars::police_cars(&files).expect("find the police cars") else
    {
        panic!("the police cars have the id of the work");
    };
    let region_of = |place: &[f64; 2]| {
        return areas.iter().find(|area| return holds(area, place)).and_then(|area| return area.region);
    };
    let regions: Vec<Option<&str>> = police.iter().map(|(_, place)| return region_of(place)).collect();
    eprintln!("police stations: {} in {regions:?}", police.len());
    assert_eq!(police.len(), 12);
    assert!(police.iter().all(|(_, place)| return on_land(place)));
    let ItemPlaces::Chosen(fares) = cab_jobs::cab_jobs(&scripts).expect("find the depot") else
    {
        panic!("the save chooses the customer");
    };
    let depot = fares.iter().find(|fare| return fare.number.is_none()).expect("the depot has no number");
    assert_eq!(region_of(&depot.place), Some("Broker"));
    // The islands that are open from the start come first.
    assert!(regions.iter().take(5).all(|region| return matches!(region, Some("Broker" | "Dukes" | "Bohan"))));

    let roads = roads::roads(&files).expect("read the roads");
    let corners: Vec<[f64; 2]> = roads.iter().flat_map(|road| return road.line.clone()).collect();
    let on_drawn_land = corners.iter().filter(|corner| return on_land(corner)).count();
    eprintln!("roads: {} with {} corners, {on_drawn_land} on drawn land", roads.len(), corners.len());
    assert!(roads.len() > 2000 && on_drawn_land * 100 >= corners.len() * 98, "{} roads", roads.len());

    let without_tiles = WithoutTiles(HostFileSource::new(&root));
    let map = PauseMap::open(&without_tiles).expect("read the quarters").expect("quarters");
    let quarters = map.decode(&without_tiles, 4096).expect("decode the quarters");
    if quarters.width == SHIPPED_QUARTERS_SIDE
    {
        let [moved, stored] = [0.0, 2.0].map(|outwards| difference(&quarters, &tiles, outwards));
        eprintln!("quarters against tiles: {moved:.1} as decoded, {stored:.1} as stored");
        assert!(moved * 1.5 < stored, "{moved} as decoded, {stored} as stored");
    }
}

/// Prints how many places of each kind there are, and the names of the rooms.
fn tell_things(places: &ItemPlaces, edition: Edition)
{
    let ItemPlaces::Told(told) = places else
    {
        panic!("things have a kind");
    };
    let mut kinds: std::collections::BTreeMap<&str, Vec<String>> = std::collections::BTreeMap::new();
    for spot in told
    {
        let [x, y] = spot.place;
        kinds.entry(spot.kind).or_default().push(format!("{} ({x:.0} {y:.0}) {}", spot.name, spot.note.as_deref().unwrap_or_default()));
    }
    for (kind, places) in &kinds
    {
        eprintln!("{edition:?} thing {kind}: {} {}", places.len(), places.join("; "));
    }
    for kind in ["arcade-machine", "food-stand", "cash-machine", "telescope", "train-station", "room", "stairs", "cable-car"]
    {
        assert!(kinds.contains_key(kind), "{edition:?} has no {kind}");
    }
}
