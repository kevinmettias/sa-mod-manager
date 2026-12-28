//! The map of a game written to a picture file, in 4K, 8K or another size. It is
//! painted as the window paints it, so it stays sharp when it is larger than the
//! picture the game has.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui;

use crate::capabilities::world_map::MapImage;
use crate::capabilities::world_map::drawing::MapDrawing;
use crate::prelude::AppError;
use crate::window::{ManagerWindow, MapPicture, ShownMap, TaskResult};

/// Larger pictures are opened by few programs.
const LONGEST_SIDE: usize = 16_384;
/// The longer side when nobody asks for one: 8K.
const USUAL_SIDE: usize = 8192;
const SHORTEST_SIDE: usize = 256;

/// Write the map to a new PNG whose longer side is `longest`, and say how large it
/// got. Without a side it is 8K, or as large as a small map can get. A file that
/// exists is left alone.
///
/// # Errors
/// When the size is out of reach, the file exists or it cannot be written.
pub fn write_map_picture(image: &MapImage, drawing: Option<MapDrawing>, output: &Path, longest: Option<usize>) -> Result<[u32; 2], AppError>
{
    if output.exists()
    {
        return Err(AppError::Usage(format!("{} exists already; name a new file", output.display())));
    }
    let Some(picture) = MapPicture::build_drawn(image, drawing) else
    {
        return Err(AppError::Usage("the picture of this map has no pixels".to_string()));
    };
    return write_picture(&picture, output, longest.unwrap_or_else(|| return picture.longest_side().min(USUAL_SIDE)));
}

/// The same for a picture the window has; it takes the place of a file with this
/// name once it is whole.
fn write_picture(picture: &MapPicture, output: &Path, longest: usize) -> Result<[u32; 2], AppError>
{
    if !output.extension().is_some_and(|ending| return ending.eq_ignore_ascii_case("png"))
    {
        return Err(AppError::Usage(format!("the map is written as a PNG; {} does not end in .png", output.display())));
    }
    let most = picture.longest_side().min(LONGEST_SIDE);
    if !(SHORTEST_SIDE..=most).contains(&longest)
    {
        return Err(AppError::Usage(format!("the longer side of this map can have {SHORTEST_SIDE} to {most} pixels, not {longest}")));
    }
    let size = picture.size_with(longest);
    let side = |length: usize| return u32::try_from(length).map_err(|err| return AppError::Usage(err.to_string()));
    let sides = [side(size[0])?, side(size[1])?];
    let unfinished = output.with_extension("png.part");
    let written = write_rows(picture, &unfinished, size, sides).and_then(|()| return fs::rename(&unfinished, output).map_err(|err| return err.to_string()));
    if let Err(reason) = written
    {
        // Half a picture is of no use; that it is left over is no second error to tell.
        drop(fs::remove_file(&unfinished));
        return Err(AppError::Usage(format!("write {}: {reason}", output.display())));
    }
    return Ok(sides);
}

fn write_rows(picture: &MapPicture, output: &Path, size: [usize; 2], [width, height]: [u32; 2]) -> Result<(), String>
{
    let file = File::create(output).map_err(|err| return err.to_string())?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(|err| return err.to_string())?;
    let mut rows = writer.stream_writer().map_err(|err| return err.to_string())?;
    picture.whole(size, |strip| return rows.write_all(strip).map_err(|err| return err.to_string()))?;
    rows.finish().map_err(|err| return err.to_string())?;
    // The end of the file is written here, and a full disk may show only now.
    return writer.finish().map_err(|err| return err.to_string());
}

impl ManagerWindow
{
    /// Ask where the map shall go and write it there while the window goes on.
    pub(crate) fn save_map_picture(&mut self, map: &ShownMap, longest: usize, context: &egui::Context)
    {
        let Some(picture) = map.picture.as_ref().map(Arc::clone) else
        {
            return;
        };
        if let Some(task) = &self.task
        {
            self.last_error = Some(format!("The map can be saved when this is done: {}", task.label));
            return;
        }
        let name = format!("{}-map-{}k.png", map.model.package.id, longest.div_euclid(1024));
        let Some(output) = rfd::FileDialog::new().set_title("Save the map as a picture").set_file_name(name).add_filter("PNG", &["png"]).save_file() else
        {
            return;
        };
        self.spawn_task(context, "saving the map as a picture", move || {
            return TaskResult::MapWritten(written(&picture, output, longest));
        });
    }
}

fn written(picture: &MapPicture, output: PathBuf, longest: usize) -> Result<(PathBuf, [u32; 2]), AppError>
{
    let size = write_picture(picture, &output, longest)?;
    return Ok((output, size));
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
        assert!(refused(&folder.join("map.jpg"), 600).contains(".png"));
        assert!(refused(&folder.join("large.png"), 5000).contains("256 to 2400"), "eight times the map and no more");
        assert!(refused(&folder.join("missing").join("map.png"), 600).contains("write "));

        assert_eq!(write_map_picture(&map, None, &folder.join("usual.png"), None).expect("written"), [2400, 1600], "8K is out of reach for it");
        fs::remove_file(folder.join("usual.png")).expect("cleaned up");

        // Who chose a file in the dialog has agreed to replace it.
        let picture = MapPicture::build(&map).expect("a picture");
        assert_eq!(write_picture(&picture, &file, 1200).expect("replaced"), [1200, 800]);
        assert_eq!(image::image_dimensions(&file).expect("a picture"), (1200, 800));
        assert_eq!(fs::read_dir(&folder).expect("a folder").count(), 1, "nothing unfinished is left");
        fs::remove_dir_all(&folder).expect("cleaned up");
    }
}
