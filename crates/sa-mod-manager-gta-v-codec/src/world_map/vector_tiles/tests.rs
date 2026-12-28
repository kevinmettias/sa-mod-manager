//! The mesh reader on synthetic archives, with a few made-up meshes in the layout of
//! either game, and on the archive of an install that a variable names.

use super::*;
use crate::world_map::resource::{BLOCK_BYTES, starts_deflate_stream};

#[derive(Clone, Copy, PartialEq)]
enum Layout
{
    Enhanced,
    Legacy,
}

/// One mesh: corners with their height and colour, and the triangles between them.
struct Mesh
{
    name: &'static str,
    corners: Vec<([f32; 3], [u8; 3])>,
    indices: Vec<u16>,
}

const GROUND: [u8; 3] = [29, 30, 31];
const ROAD: [u8; 3] = [180, 170, 160];

fn mesh(name: &'static str, height: f32, color: [u8; 3]) -> Mesh
{
    let corner = |x: f32, y: f32| return ([x, y, height], color);
    return Mesh { name, corners: vec![corner(-10.0, 5.5), corner(20.0, 5.5), corner(-10.0, 70.0), corner(20.0, 70.0)], indices: vec![0, 1, 2, 2, 1, 3] };
}

/// Bytes that fill up as the parts of a dictionary are put into them.
#[derive(Default)]
struct System
{
    bytes: Vec<u8>,
}

impl System
{
    fn room(&mut self, length: usize) -> usize
    {
        let at = self.bytes.len().next_multiple_of(16);
        self.bytes.resize(at + length, 0);
        return at;
    }

    fn put(&mut self, at: usize, value: &[u8])
    {
        self.bytes[at..at + value.len()].copy_from_slice(value);
    }

    fn lead(&mut self, at: usize, to: usize)
    {
        self.put(at, &(0x5000_0000 + u64::try_from(to).expect("offset")).to_le_bytes());
    }

    /// A list at `at` that leads to these places.
    fn list(&mut self, at: usize, places: &[usize])
    {
        let entries = self.room(places.len() * 8);
        self.lead(at, entries);
        self.put(at + 8, &u16::try_from(places.len()).expect("count").to_le_bytes());
        for (index, place) in places.iter().enumerate()
        {
            self.lead(entries + index * 8, *place);
        }
    }

    fn drawable(&mut self, layout: Layout, mesh: &Mesh) -> usize
    {
        let corners = self.room(mesh.corners.len() * 16);
        for (index, (place, [red, green, blue])) in mesh.corners.iter().enumerate()
        {
            for (axis, number) in place.iter().enumerate()
            {
                self.put(corners + index * 16 + axis * 4, &number.to_le_bytes());
            }
            self.put(corners + index * 16 + 12, &[*red, *green, *blue, 255]);
        }
        let indices = self.room(mesh.indices.len() * 2);
        for (index, corner) in mesh.indices.iter().enumerate()
        {
            self.put(indices + index * 2, &corner.to_le_bytes());
        }
        let buffer = self.room(0x40);
        self.lead(buffer + if layout == Layout::Enhanced { 0x18 } else { 0x10 }, indices);
        let geometry = self.room(0x90);
        self.lead(geometry + INDEX_BUFFER, buffer);
        self.put(geometry + INDEX_COUNT, &u32::try_from(mesh.indices.len()).expect("count").to_le_bytes());
        self.put(geometry + CORNER_COUNT, &u16::try_from(mesh.corners.len()).expect("count").to_le_bytes());
        self.put(geometry + CORNER_STRIDE, &16u16.to_le_bytes());
        self.lead(geometry + CORNER_DATA, corners);
        let model = self.room(0x30);
        self.list(model + GEOMETRIES, &[geometry]);
        let models = self.room(0x10);
        self.list(models, &[model]);
        let name = self.room(mesh.name.len() + 1);
        self.put(name, mesh.name.as_bytes());
        let drawable = self.room(0xd0);
        self.lead(drawable + MODELS, models);
        self.lead(drawable + DRAWABLE_NAME, name);
        return drawable;
    }
}

fn dictionary(layout: Layout, meshes: &[Mesh]) -> Vec<u8>
{
    let mut system = System::default();
    system.room(0x40);
    let drawables: Vec<usize> = meshes.iter().map(|mesh| return system.drawable(layout, mesh)).collect();
    let hashes = system.room(meshes.len() * 4);
    system.lead(HASHES, hashes);
    system.put(HASH_COUNT, &u16::try_from(meshes.len()).expect("count").to_le_bytes());
    system.list(DRAWABLES, &drawables);
    // Other data in the dictionary; it makes the stream long enough for its own code.
    let filler: Vec<u8> = (0..4096_u32).map(|step| return step.wrapping_mul(2_654_435_761).to_be_bytes()[0] & 0x3f).collect();
    let at = system.room(filler.len());
    system.put(at, &filler);
    return system.bytes;
}

fn archive(dictionaries: &[Vec<u8>]) -> Vec<u8>
{
    let mut bytes = vec![0xa5; BLOCK_BYTES * 3];
    for dictionary in dictionaries
    {
        let mut stored = vec![0x5a; RESOURCE_HEADER];
        stored.extend(miniz_oxide::deflate::compress_to_vec(dictionary, 6));
        assert!(starts_deflate_stream(&stored), "it must be a dynamic stream");
        bytes.extend(stored);
        bytes.resize(bytes.len().next_multiple_of(BLOCK_BYTES), 0);
    }
    return bytes;
}

fn read(bytes: &[u8]) -> Result<MapDrawing, CodecError>
{
    let size = u64::try_from(bytes.len()).expect("size");
    return read_map_drawing(size, &mut |offset, length| {
        let start = usize::try_from(offset).ok()?;
        return bytes.get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
    });
}

#[test]
fn both_games_give_the_same_shapes_with_the_highest_last()
{
    let drawings = [Layout::Enhanced, Layout::Legacy].map(|layout| {
        let first = dictionary(layout, &[mesh("minimap_0_2.#dd", 12.0, ROAD), mesh("minimap_0_2.#dd", -12.0, [87, 107, 116])]);
        let other = dictionary(layout, &[mesh("a_lamp_post", 99.0, [1, 2, 3])]);
        let second = dictionary(layout, &[mesh("minimap_0_3.#dd", 0.0, GROUND)]);
        return read(&archive(&[first, other, second])).expect("a drawing");
    });
    let [enhanced, legacy] = &drawings;
    assert_eq!(enhanced, legacy);
    let color = |triangle: &[u32; 3]| return enhanced.corners[triangle[0] as usize].color;
    let colors: Vec<[u8; 3]> = enhanced.triangles.iter().map(color).collect();
    assert_eq!(colors, [[87, 107, 116], [87, 107, 116], GROUND, GROUND, ROAD, ROAD]);
    assert_eq!(enhanced.corners.len(), 12, "the lamp post is not on the map");
    assert_eq!(enhanced.corners[1].place, [20.0, 5.5]);
}

#[test]
fn a_mesh_that_names_a_missing_corner_is_refused()
{
    let mut broken = mesh("minimap_1_1.#dd", 0.0, GROUND);
    broken.indices.extend([0, 1, 4]);
    let refused = read(&archive(&[dictionary(Layout::Enhanced, &[broken])])).expect_err("refused").to_string();
    assert!(refused.contains("not as the game has them"), "{refused}");
}

#[test]
fn an_archive_without_the_meshes_says_so()
{
    let other = dictionary(Layout::Enhanced, &[mesh("a_lamp_post", 0.0, GROUND)]);
    for bytes in [archive(&[other]), archive(&[]), Vec::new()]
    {
        let refused = read(&bytes).expect_err("refused").to_string();
        assert!(refused.contains("no map meshes"), "{refused}");
    }
}

/// The owner's own archive: all of the radar is found, and it reaches as far as the
/// land does.
#[test]
fn the_installed_archive_gives_the_whole_drawing()
{
    use std::io::{Read, Seek, SeekFrom};

    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_ROOT") else
    {
        eprintln!("gta_v drawing: skipped (SA_MOD_MANAGER_REAL_GTA_V_ROOT is not set)");
        return;
    };
    let mut file = std::fs::File::open(std::path::Path::new(&root).join(DRAWING_ARCHIVE)).expect("archive");
    let size = file.metadata().expect("size").len();
    let mut bytes_read = 0usize;
    let drawing = read_map_drawing(size, &mut |offset, length| {
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = vec![0u8; length];
        file.read_exact(&mut bytes).ok()?;
        bytes_read += length;
        return Some(bytes);
    })
    .expect("a drawing");
    eprintln!("gta_v drawing: {} triangles, {bytes_read} bytes read", drawing.triangles.len());
    assert!(drawing.triangles.len() > 140_000);
    let along = |axis: usize| {
        let places = drawing.corners.iter().map(move |corner| return corner.place[axis]);
        return places.fold([f32::INFINITY, f32::NEG_INFINITY], |[least, most], at| return [least.min(at), most.max(at)]);
    };
    assert!(along(0)[0] < -3900.0 && along(0)[1] > 4700.0, "{:?}", along(0));
    assert!(along(1)[0] < -4000.0 && along(1)[1] > 8000.0, "{:?}", along(1));
}
