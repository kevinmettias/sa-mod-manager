#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use std::sync::{Arc, MutexGuard};
use std::time::{Duration, Instant};

use sa_mod_manager_world_scene::{Face, Model, PackedTexture, Placed, Shape, Surface, WaterFace, World};

use super::*;
use super::super::test_card::card;
use crate::{Heights, Loading, Progress, Scene, WorldParts};

/// Blocks of houses in plain colours on a green field.
struct Village;

fn quad(shape: &mut Shape, corners: [[f32; 3]; 4], color: [u8; 4])
{
    let (first, surface) = (u32::try_from(shape.places.len()).expect("a few"), u32::try_from(shape.surfaces.len()).expect("a few"));
    shape.places.extend(corners);
    shape.on_texture.extend([[0.0; 2]; 4]);
    shape.light.extend([[255; 4]; 4]);
    shape.surfaces.push(Surface { texture: String::new(), color, is_solid: true });
    shape.faces.extend([[0, 1, 2], [0, 2, 3]].map(|corners| return Face { corners: corners.map(|corner| return corner + first), surface }));
}

impl WorldParts for Village
{
    fn shapes(&self, names: &[&str], _: f32) -> Result<Vec<Shape>, String>
    {
        let shape = |name: &&str| {
            let mut shape = Shape::default();
            if *name == "field"
            {
                quad(&mut shape, [[-400.0, -400.0, 0.0], [400.0, -400.0, 0.0], [400.0, 400.0, 0.0], [-400.0, 400.0, 0.0]], [90, 140, 70, 255]);
                return shape;
            }
            let (low, high) = ([-12.0, -12.0, 0.0], [12.0, 12.0, 60.0]);
            let at = |x: usize, y: usize, z: usize| return [[low, high][x][0], [low, high][y][1], [low, high][z][2]];
            quad(&mut shape, [at(0, 0, 1), at(1, 0, 1), at(1, 1, 1), at(0, 1, 1)], [200, 90, 60, 255]);
            quad(&mut shape, [at(0, 0, 0), at(1, 0, 0), at(1, 0, 1), at(0, 0, 1)], [220, 210, 190, 255]);
            quad(&mut shape, [at(1, 0, 0), at(1, 1, 0), at(1, 1, 1), at(1, 0, 1)], [160, 170, 200, 255]);
            quad(&mut shape, [at(1, 1, 0), at(0, 1, 0), at(0, 1, 1), at(1, 1, 1)], [120, 120, 130, 255]);
            quad(&mut shape, [at(0, 1, 0), at(0, 0, 0), at(0, 0, 1), at(0, 1, 1)], [190, 180, 90, 255]);
            return shape;
        };
        return Ok(names.iter().map(shape).collect());
    }

    fn textures(&self, places: &[&str]) -> Result<Vec<Vec<PackedTexture>>, String>
    {
        return Ok(vec![Vec::new(); places.len()]);
    }
}

fn village() -> World
{
    let model = |shape: &str, reach: f32| return Model { shape: shape.to_string(), reach, middle: [0.0; 3], ..Model::default() };
    let at = |model: u32, x: f32, y: f32| return Placed { model, place: [x, y, 2.0], turn: [0.0, 0.0, 0.0, 1.0] };
    let steps = [-300.0, -180.0, -60.0, 60.0, 180.0, 300.0];
    let mut placed = vec![at(0, 0.0, 0.0)];
    placed.extend(steps.into_iter().flat_map(|x| return steps.map(|y| return at(1, x, y))));
    placed.push(at(1, 560.0, 0.0));
    let water = vec![WaterFace { corners: [[-900.0, -900.0, 0.0], [900.0, -900.0, 0.0], [0.0, 900.0, 0.0]] }];
    return World { models: vec![model("field", 570.0), model("house", 64.0)], placed, water, ..World::default() };
}

/// A PC without a graphics card that can draw the world has none.
fn drawn_village() -> Option<(Drawing, Loading, MutexGuard<'static, ()>)>
{
    let (device, queue, alone) = card()?;
    let scene = Scene::of(village());
    let heights = Arc::new(Heights::over([-900.0; 2], [900.0; 2]));
    let loading = scene.read(Arc::new(Village), &heights, ([0.0; 2], 2), || {});
    let mut drawing = Drawing::new(&device, &queue, &scene, wgpu::TextureFormat::Rgba8Unorm);
    let started = Instant::now();
    while drawing.take(&loading) || loading.progress() != Progress::Done
    {
        assert!(started.elapsed() < Duration::from_secs(20), "it never came to an end");
        std::thread::sleep(Duration::from_millis(5));
    }
    drawing.take(&loading);
    return Some((drawing, loading, alone));
}

fn all_rows(picture: &mut StillPicture, drawing: &Drawing) -> Vec<u8>
{
    let mut rows = Vec::new();
    while let Some(strip) = picture.strip(drawing)
    {
        rows.extend(strip.read().expect("the card hands it over"));
    }
    return rows;
}

/// What the window shows of it, read back the plain way.
fn shown(drawing: &mut Drawing, loading: &Loading, (camera, size): (&Camera, [u32; 2])) -> Vec<u8>
{
    let (device, queue) = (drawing.stage.device.clone(), drawing.stage.queue.clone());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    drawing.draw(&mut encoder, (camera, size), loading);
    let row = (size[0] * POINT_BYTES).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * size[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let canvas = drawing.look.canvas.as_ref().expect("it was drawn");
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
    let whole = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
    encoder.copy_texture_to_buffer(canvas.finished.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, whole);
    let drawn = queue.submit([encoder.finish()]);
    return Strip { device, buffer, drawn, row: [size[0] * POINT_BYTES, row] }.read().expect("the card hands it over");
}

#[test]
fn a_picture_in_parts_is_the_one_that_the_window_shows()
{
    let Some((mut drawing, loading, _alone)) = drawn_village() else
    {
        eprintln!("skipped: this PC has no graphics card that can draw a world");
        return;
    };
    // More than one part to the side and downwards, and none of them full at the edges.
    let size = [2500, 1300];
    let camera = Camera { target: [20.0, 10.0, 0.0], distance: 420.0, heading: 0.6, tilt: 1.05, open_to: None };
    let mut picture = drawing.still_picture(camera, size);
    let still = all_rows(&mut picture, &drawing);
    assert!((picture.share() - 1.0).abs() < 1e-6 && picture.strip(&drawing).is_none());
    assert_eq!(still.len(), 2500 * 1300 * 4);
    // Those of the window reach further, to stay while it moves, and are a little coarser for it.
    drawing.look.suns = KeptShadows::for_one_picture();
    let window = shown(&mut drawing, &loading, (&camera, size));
    let kinds: std::collections::BTreeSet<_> = window.chunks(4).map(|point| return [point[0] / 32, point[1] / 32, point[2] / 32]).collect();
    assert!(kinds.len() > 8, "there is something to compare: {}", kinds.len());
    let differing = still.chunks(4).zip(window.chunks(4)).filter(|(one, other)| return one.iter().zip(*other).any(|(one, other)| return one.abs_diff(*other) > 6)).count();
    assert!(differing < 2500 * 1300 / 1000, "{differing} points look different");
}

#[test]
fn a_card_that_reads_no_lists_draws_the_same()
{
    let Some((mut drawing, loading, _alone)) = drawn_village() else
    {
        eprintln!("skipped: this PC has no graphics card that can draw a world");
        return;
    };
    let camera = Camera { target: [20.0, 10.0, 0.0], distance: 420.0, heading: 0.6, tilt: 1.05, open_to: None };
    let first = shown(&mut drawing, &loading, (&camera, [800, 600]));
    drawing.stage.takes_lists = false;
    drawing.drawn = None;
    drawing.look.suns = KeptShadows::for_moving();
    assert!(first == shown(&mut drawing, &loading, (&camera, [800, 600])), "one call after the other");
}

#[test]
fn a_house_in_front_of_a_place_is_cut_open_when_that_has_to_be_seen()
{
    let Some((mut drawing, loading, _alone)) = drawn_village() else
    {
        return;
    };
    // Behind the house at 60, 60, on the field, seen from low above the ground.
    let place = [60.0, 90.0, 2.5];
    let camera = Camera { target: place, distance: 150.0, heading: 0.0, tilt: 1.2, open_to: None };
    let middle = |picture: &[u8]| return <[u8; 3]>::try_from(&picture[(100 * 320 + 160) * 4..(100 * 320 + 160) * 4 + 3]).expect("a point");
    let is_green = |[red, green, blue]: [u8; 3]| return green > red && green > blue;
    let hidden = middle(&shown(&mut drawing, &loading, (&camera, [320, 200])));
    assert!(!is_green(hidden), "the wall of the house is there: {hidden:?}");
    let opened = middle(&shown(&mut drawing, &loading, (&Camera { open_to: Some((place, 20.0)), ..camera }, [320, 200])));
    assert!(is_green(opened), "the field behind it: {opened:?}");
    // One house stands outside of the field, with only the sea below it.
    let place = [560.0, 30.0, 2.5];
    let mut at_sea = |y: f32, open_to: Option<([f32; 3], f32)>| {
        let camera = Camera { target: [560.0, y, 2.5], distance: 150.0, heading: 0.0, tilt: 1.2, open_to };
        return middle(&shown(&mut drawing, &loading, (&camera, [320, 200])));
    };
    let (floor, sea) = (at_sea(30.0, Some((place, 20.0))), at_sea(260.0, None));
    assert!(floor.iter().all(|part| return *part < 45), "a dark floor and not the sea: {floor:?}");
    assert!(sea[2] > 60, "where nothing is cut the sea stays: {sea:?}");
}

#[test]
fn the_window_shows_the_same_after_a_picture_was_taken()
{
    let Some((mut drawing, loading, _alone)) = drawn_village() else
    {
        return;
    };
    let camera = Camera { target: [0.0; 3], distance: 300.0, heading: 0.0, tilt: 0.7, open_to: None };
    let before = shown(&mut drawing, &loading, (&camera, [320, 200]));
    let other = Camera { heading: 2.0, distance: 900.0, ..camera };
    let still = all_rows(&mut drawing.still_picture(other, [64, 40]), &drawing);
    assert_eq!(still.len(), 64 * 40 * 4);
    assert!(before == shown(&mut drawing, &loading, (&camera, [320, 200])));
}
