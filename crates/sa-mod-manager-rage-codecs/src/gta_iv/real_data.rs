//! Checks against an install, run only where
//! `SA_MOD_MANAGER_REAL_GTA_IV_ROOT` names one. The install is only read.

use std::ops::Range;
use std::path::PathBuf;

use super::*;
use crate::{HostFileSource, MapImage};

/// The world bounds of the map image, on both axes.
const HALF_WORLD: f64 = 3000.0;
/// The shipped quarters are 512 pixels a side.
const SHIPPED_QUARTERS_SIDE: u32 = 1024;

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

#[test]
fn a_real_install_gives_the_map_and_every_marker()
{
    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_IV_ROOT").map(PathBuf::from) else
    {
        eprintln!("real_data gta-iv map: skipped (SA_MOD_MANAGER_REAL_GTA_IV_ROOT is not set)");
        return;
    };
    let files = HostFileSource::new(&root);

    let map = PauseMap::open(&files).expect("read the map").expect("the install has a map");
    assert_eq!(map.skipped(), None);
    let tiles = map.decode(&files, 1536).expect("decode the map");
    for (name, count, positions) in [
        ("stunt jumps", 50, stunt_jump_positions(&files)),
        ("pigeons", 200, pigeon_positions(&files)),
        ("most wanted", 30, most_wanted_positions(&files)),
    ]
    {
        let positions = positions.expect(name);
        let on_land = positions
            .iter()
            .map(|[x, y]| [0.5 + x / HALF_WORLD / 2.0, 0.5 - y / HALF_WORLD / 2.0])
            .filter(|place| brightness(&tiles, *place) > 6.0)
            .count();
        eprintln!("{name}: {} found, {on_land} on drawn land", positions.len());
        assert_eq!(positions.len(), count, "{name}");
        // Three quarters of the image is open sea.
        assert!(on_land * 10 >= count * 9, "{name}: {on_land} of {count} on land");
    }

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
