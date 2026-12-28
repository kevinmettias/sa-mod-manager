//! A drawing that is kept until what it was made from changes. A whole city takes
//! seconds to draw and a fraction of one to read again.

use std::fs;
use std::path::{Path, PathBuf};

use sa_mod_manager_content_identity::{sha256_bytes, sha256_file};
use sa_mod_manager_foundation::atomic::write_bytes_atomic;
use sa_mod_manager_foundation::state::state_directory;
use sa_mod_manager_plugin_contract::CodecOperation;

use super::{DrawingSource, MapDrawing};
use crate::adapter_codecs::CodecSet;

/// What a file with a drawing begins with, before the identity of what it was made from.
/// Another number when the same bytes would be drawn otherwise.
const KIND: &str = "map drawing 1 ";

/// The file one drawing is kept in.
pub(super) struct Place
{
    file: PathBuf,
    /// The first line of the file.
    head: String,
}

impl Place
{
    /// Where the drawing of this source is kept; none when nothing says what it is made
    /// from.
    pub(super) fn of(source: &DrawingSource, codecs: &CodecSet, game_root: &Path, install_root: &Path) -> Option<Self>
    {
        let files = codecs.source_identity(&source.codec, install_root, None, None).ok()??;
        // The same files are drawn otherwise by another version of the package.
        let module = sha256_file(codecs.find(&source.codec, CodecOperation::MapDrawing, install_root)?.module).ok()?;
        let identity = sha256_bytes(format!("{files} {module}").as_bytes());
        // An id has a dot and no other character that a file name cannot have.
        let file = state_directory(game_root).join("cache").join("map").join(format!("{}.shapes", source.codec));
        return Some(Self { file, head: format!("{KIND}{identity}\n") });
    }

    /// The drawing, when it is there and made from the same files.
    pub(super) fn read(&self) -> Option<MapDrawing>
    {
        let bytes = fs::read(&self.file).ok()?;
        return MapDrawing::from_bytes(bytes.strip_prefix(self.head.as_bytes())?).ok();
    }

    /// Keep a drawing in the place of an older one. When that fails, it is made again
    /// the next time.
    pub(super) fn keep(&self, drawing: &MapDrawing)
    {
        let bytes = [self.head.as_bytes(), &drawing.to_bytes()].concat();
        let folder = self.file.parent().map_or(Ok(()), fs::create_dir_all);
        if folder.is_ok()
        {
            // error: allow what is kept only saves time
            let _ = write_bytes_atomic(&self.file, &bytes);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::super::Corner;
    use super::*;

    #[test]
    fn a_drawing_is_kept_until_what_it_was_made_from_changes()
    {
        let root = std::env::temp_dir().join(format!("sa-kept-drawing-{}", std::process::id()));
        let place = |identity: &str| return Place { file: root.join("cache").join("map").join("demo.shapes"), head: format!("{KIND}{identity}\n") };
        let corner = |x: f32, y: f32| return Corner { place: [x, y], color: [1, 2, 3] };
        let drawing = MapDrawing::flat(vec![corner(0.0, 0.0), corner(4.0, 0.0), corner(0.0, 4.0)], vec![[0, 1, 2]]);
        assert_eq!(place("one").read(), None);
        place("one").keep(&drawing);
        assert_eq!(place("one").read(), Some(drawing.clone()));
        assert_eq!(place("two").read(), None);
        // A file that is cut short is none.
        let file = place("one").file;
        let bytes = fs::read(&file).expect("it is there");
        fs::write(&file, bytes.get(..bytes.len() - 5).expect("a part")).expect("written");
        assert_eq!(place("one").read(), None);
        place("two").keep(&drawing);
        assert_eq!(place("two").read(), Some(drawing));
        fs::remove_dir_all(&root).expect("removed");
    }
}
