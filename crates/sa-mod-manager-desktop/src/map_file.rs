//! The map of a game written to a picture file, in 4K, 8K or another size. It is
//! painted as the window paints it, so it stays sharp when it is larger than the
//! picture the game has. The world seen from above is written in the same way, and so is the
//! 3D view of it, from where the camera stands.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use eframe::egui;

use crate::capabilities::world_map::MapImage;
use crate::capabilities::world_map::drawing::MapDrawing;
use crate::prelude::AppError;
use crate::window::{ManagerWindow, MapPicture, ShownMap, StillView, TaskResult, WorldAsked, painted_world};
use self::picture_formats::{PictureFormat, PictureRows, write_jpeg};

mod picture_formats;

/// Larger pictures are opened by few programs.
const LONGEST_SIDE: usize = 16_384;
/// The longer side when nobody asks for one: 8K.
const USUAL_SIDE: usize = 8192;
const SHORTEST_SIDE: usize = 256;

/// Write the map to a new PNG or JPEG whose longer side is `longest`, and say how large it
/// got. Without a side it is 8K, or as large as a small map can get. A file that
/// exists is left alone.
///
/// # Errors
/// When the size is out of reach, the file exists or it cannot be written.
pub fn write_map_picture(image: &MapImage, drawing: Option<MapDrawing>, output: &Path, longest: Option<usize>) -> Result<[u32; 2], AppError>
{
    is_new(output)?;
    let Some(picture) = MapPicture::build_drawn(image, drawing) else
    {
        return Err(AppError::Usage("the picture of this map has no pixels".to_string()));
    };
    return write_picture(&picture, output, longest.unwrap_or_else(|| return picture.longest_side().min(USUAL_SIDE)), &|_| {});
}

/// The same for the world of a game, seen from above. `told` hears how much is done, 0 to 1:
/// first of painting the world, when nobody has looked at it before, and then of the file.
///
/// # Errors
/// As above, and when the world cannot be read.
pub fn write_satellite_picture(world: &WorldAsked, game_root: &Path, (output, longest): (&Path, Option<usize>), told: &(dyn Fn(f32) + Sync)) -> Result<[u32; 2], AppError>
{
    is_new(output)?;
    let tell = |share: f32| {
        told(share);
        return true;
    };
    let picture = painted_world(world, game_root, &tell).map_err(AppError::Usage)?;
    return write_picture(&picture, output, longest.unwrap_or_else(|| return picture.longest_side().min(USUAL_SIDE)), told);
}

/// The same as the bytes of a JPEG, whose longer side is no more than `longest`.
pub(crate) fn picture_in_memory(picture: &MapPicture, longest: usize) -> Result<Vec<u8>, String>
{
    let size = picture.size_with(longest.min(picture.longest_side()));
    let mut bytes = Vec::new();
    write_jpeg(picture.whole(size), &mut bytes, sides_of(size).map_err(|err| return err.to_string())?, &|_| {})?;
    return Ok(bytes);
}

fn is_new(output: &Path) -> Result<(), AppError>
{
    return if output.exists() { Err(AppError::Usage(format!("{} exists already; name a new file", output.display()))) } else { Ok(()) };
}

/// The same for a picture the window has; it takes the place of a file with this
/// name once it is whole.
fn write_picture(picture: &MapPicture, output: &Path, longest: usize, told: &dyn Fn(f32)) -> Result<[u32; 2], AppError>
{
    let most = picture.longest_side().min(LONGEST_SIDE);
    if !(SHORTEST_SIDE..=most).contains(&longest)
    {
        return Err(AppError::Usage(format!("the longer side of this map can have {SHORTEST_SIDE} to {most} pixels, not {longest}")));
    }
    let size = picture.size_with(longest);
    return write_rows(sides_of(size)?, output, told, || return Ok(picture.whole(size)));
}

fn sides_of([width, height]: [usize; 2]) -> Result<[u32; 2], AppError>
{
    let side = |length: usize| return u32::try_from(length).map_err(|err| return AppError::Usage(err.to_string()));
    return Ok([side(width)?, side(height)?]);
}

/// Write the 3D view as it was shown, in a picture whose longer side is `longest`.
fn write_still(view: &StillView, output: &Path, longest: usize, told: &dyn Fn(f32)) -> Result<[u32; 2], AppError>
{
    let sides = sides_of(view.size_with(longest.clamp(SHORTEST_SIDE, LONGEST_SIDE)))?;
    return write_rows(sides, output, told, || return view.rows(sides).ok_or_else(|| return AppError::Usage("the graphics card has not drawn the world yet".to_string())));
}

fn write_rows<R: PictureRows>(sides: [u32; 2], output: &Path, told: &dyn Fn(f32), rows: impl FnOnce() -> Result<R, AppError>) -> Result<[u32; 2], AppError>
{
    let Some(format) = PictureFormat::of(output) else
    {
        return Err(AppError::Usage(format!("the map is written as a PNG or a JPEG; {} ends in neither .png nor .jpg", output.display())));
    };
    let rows = rows()?;
    let unfinished = output.with_extension(format!("{}.part", format.ending()));
    let written = format.write(rows, &unfinished, sides, told).and_then(|()| return fs::rename(&unfinished, output).map_err(|err| return err.to_string()));
    if let Err(reason) = written
    {
        // Half a picture is of no use; that it is left over is no second error to tell.
        drop(fs::remove_file(&unfinished));
        return Err(AppError::Usage(format!("write {}: {reason}", output.display())));
    }
    return Ok(sides);
}

impl ManagerWindow
{
    /// Ask where the map shall go and write it there while the window goes on.
    pub(crate) fn save_map_picture(&mut self, map: &ShownMap, longest: usize, context: &egui::Context)
    {
        let Some(own) = &map.picture else
        {
            return;
        };
        let picture = self.map_panel.satellite.over(own);
        let is_world = !Arc::ptr_eq(&picture, own);
        let still = self.map_panel.flight.still().cloned();
        if let Some(task) = &self.task
        {
            self.last_error = Some(format!("The map can be saved when this is done: {}", task.label));
            return;
        }
        let (png, jpeg) = (("PNG, exact", ["png"].as_slice()), ("JPEG, smaller", ["jpg", "jpeg"].as_slice()));
        let (what, kind, formats) = match &still
        {
            Some(_) => ("the 3D view", "3d", [jpeg, png]),
            None if is_world => ("the satellite view", "satellite", [jpeg, png]),
            None => ("the map", "map", [png, jpeg]),
        };
        let name = format!("{}-{kind}-{}k.{}", map.model.package.id, longest.div_euclid(1024), formats[0].1.first().copied().unwrap_or_default());
        let dialog = rfd::FileDialog::new().set_title(format!("Save {what} as a picture")).set_file_name(name);
        let dialog = formats.into_iter().fold(dialog, |dialog, (name, endings)| return dialog.add_filter(name, endings));
        let Some(output) = dialog.save_file() else
        {
            return;
        };
        self.spawn_told_task(context, &format!("saving {what} as a picture"), move |share| {
            let told = |done| return share.tell(done);
            let size = still.as_ref().map_or_else(|| return write_picture(&picture, &output, longest, &told), |view| return write_still(view, &output, longest, &told));
            picture.rest();
            return TaskResult::MapWritten(size.map(|size| return (output, size)));
        });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_map_is_written_once_in_the_wanted_size()
    {
        let folder = std::env::temp_dir().join(format!("sa-mod-manager-map-file-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        let map = MapImage { width: 300, height: 200, rgba: [40, 90, 60, 255].repeat(300 * 200) };
        let file = folder.join("map.png");
        assert_eq!(write_map_picture(&map, None, &file, Some(600)).expect("written"), [600, 400]);
        let read = image::open(&file).expect("a picture").to_rgba8();
        assert_eq!(read.dimensions(), (600, 400));
        assert_eq!(read.get_pixel(599, 399).0, [40, 90, 60, 255]);

        let refused = |file: &Path, longest: usize| return write_map_picture(&map, None, file, Some(longest)).expect_err("refused").to_string();
        assert!(refused(&file, 600).contains("exists already"));
        assert!(refused(&folder.join("map.bmp"), 600).contains(".png"));
        assert!(refused(&folder.join("large.png"), 5000).contains("256 to 2400"), "eight times the map and no more");
        assert!(refused(&folder.join("missing").join("map.png"), 600).contains("write "));

        assert_eq!(write_map_picture(&map, None, &folder.join("usual.png"), None).expect("written"), [2400, 1600], "8K is out of reach for it");
        fs::remove_file(folder.join("usual.png")).expect("cleaned up");

        // Who chose a file in the dialog has agreed to replace it.
        let picture = MapPicture::build(&map).expect("a picture");
        assert_eq!(write_picture(&picture, &file, 1200, &|_| {}).expect("replaced"), [1200, 800]);
        assert_eq!(image::image_dimensions(&file).expect("a picture"), (1200, 800));
        assert_eq!(fs::read_dir(&folder).expect("a folder").count(), 1, "nothing unfinished is left");
        fs::remove_dir_all(&folder).expect("cleaned up");
    }

    #[test]
    fn a_jpeg_has_every_field_in_its_place_and_tells_how_far_it_is()
    {
        let folder = std::env::temp_dir().join(format!("sa-mod-manager-map-jpeg-{}", std::process::id()));
        fs::create_dir_all(&folder).expect("a folder");
        // The left half is red, and the lower right quarter is see-through.
        let point = |column: usize, row: usize| -> [u8; 4] { return if column < 150 { [200, 30, 30, 255] } else if row < 100 { [30, 30, 200, 255] } else { [0; 4] } };
        let rgba = (0..200).flat_map(|row| return (0..300).flat_map(move |column| return point(column, row))).collect();
        let picture = MapPicture::build(&MapImage { width: 300, height: 200, rgba }).expect("a picture");
        let (file, told) = (folder.join("map.JPG"), std::cell::RefCell::new(Vec::new()));
        // Higher than what is painted at a time on most computers, and no multiple of eight.
        assert_eq!(write_picture(&picture, &file, 2250, &|share| told.borrow_mut().push(share)).expect("written"), [2250, 1500]);
        let read = image::open(&file).expect("a picture").to_rgb8();
        assert_eq!(read.dimensions(), (2250, 1500));
        for (at, wanted) in [((10, 10), [200, 30, 30]), ((1000, 1499), [200, 30, 30]), ((2249, 0), [30, 30, 200]), ((1300, 700), [30, 30, 200]), ((2249, 1499), [255, 255, 255])]
        {
            let found = read.get_pixel(at.0, at.1).0;
            assert!(found.iter().zip(wanted).all(|(one, other): (&u8, u8)| return one.abs_diff(other) <= 6), "{found:?} at {at:?}");
        }
        let told = told.into_inner();
        assert!(told.is_sorted() && told.last().is_some_and(|share| return *share > 0.999), "{told:?}");
        fs::remove_dir_all(&folder).expect("cleaned up");
    }
}
