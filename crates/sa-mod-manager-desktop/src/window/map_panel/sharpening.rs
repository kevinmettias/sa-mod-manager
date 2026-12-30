//! The shapes of a map, which make it sharp from close by. Where they are drawn out of
//! the game's files for the first time, they take longer than the rest of the map. The
//! map is then shown as the game has it, and becomes sharp when they are there.

use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use eframe::egui;

use super::{MapPanelState, MapPicture, ShownMap};
use crate::capabilities::world_map::WorldMapModel;
use crate::capabilities::world_map::drawing::{MapDrawing, placed_on, read_drawing, unread_note};

/// How long a map waits for its shapes before it is shown without them.
const PATIENCE: Duration = Duration::from_millis(1200);

/// The shapes, or what the notes of the map say about it when they cannot be read.
pub(super) type ReadShapes = Result<MapDrawing, String>;

/// What came of waiting for them.
pub(super) enum Shapes
{
    /// The map has none.
    None,
    Read(ReadShapes),
    Late(LateShapes),
}

/// Shapes that are still being read. The copies of a map share them, and the first that
/// asks gets them.
#[derive(Clone)]
pub(super) struct LateShapes
{
    coming: Arc<Mutex<Option<Receiver<ReadShapes>>>>,
}

/// A picture that is shown while its shapes are painted over it.
pub(super) struct Sharpening
{
    blurred: Arc<MapPicture>,
    sharper: Sharper,
}

enum Sharper
{
    Coming(Receiver<Result<MapPicture, String>>),
    There(Arc<MapPicture>),
}

impl Shapes
{
    /// Read the shapes that go over a picture of this size, and wait for them a little.
    pub(super) fn of(model: &WorldMapModel, game_root: &Path, files_root: &Path, size: [u32; 2]) -> Self
    {
        let Some(source) = model.layout.drawing.clone() else
        {
            return Self::None;
        };
        let (package, game_root, files_root) = (model.package.id.clone(), game_root.to_path_buf(), files_root.to_path_buf());
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let read = read_drawing(&package, &source, &game_root, &files_root).and_then(|drawing| return placed_on(drawing, &source, size));
            // error: allow nobody waits for the shapes of a map that was closed
            let _ = sender.send(read.map_err(|reason| return unread_note(&reason)));
        });
        return match receiver.recv_timeout(PATIENCE)
        {
            Ok(read) => Self::Read(read),
            Err(_) => Self::Late(LateShapes::of(receiver)),
        };
    }
}

impl LateShapes
{
    pub(super) fn of(coming: Receiver<ReadShapes>) -> Self
    {
        return Self { coming: Arc::new(Mutex::new(Some(coming))) };
    }

    fn take(&self) -> Option<Receiver<ReadShapes>>
    {
        return self.coming.lock().unwrap_or_else(PoisonError::into_inner).take();
    }
}

impl Sharpening
{
    /// Paint the shapes over the picture as soon as they are there.
    fn begin(context: &egui::Context, blurred: &Arc<MapPicture>, shapes: Receiver<ReadShapes>) -> Self
    {
        let (sender, receiver) = channel();
        let (context, picture) = (context.clone(), Arc::clone(blurred));
        std::thread::spawn(move || {
            let read = shapes.recv().unwrap_or_else(|_| return Err("The shapes of the map were not read to their end".to_string()));
            // error: allow as above
            let _ = sender.send(read.map(|drawing| return picture.with_drawing(drawing)));
            context.request_repaint();
        });
        return Self { blurred: Arc::clone(blurred), sharper: Sharper::Coming(receiver) };
    }

    /// Give a map that shows the blurred picture the sharp one.
    fn sharpen(&self, map: &mut Option<Arc<ShownMap>>)
    {
        let Sharper::There(sharper) = &self.sharper else
        {
            return;
        };
        let is_blurred = |map: &Arc<ShownMap>| return map.picture.as_ref().is_some_and(|picture| return Arc::ptr_eq(picture, &self.blurred));
        if let Some(map) = map.as_mut().filter(|map| return is_blurred(map))
        {
            let map = Arc::make_mut(map);
            // The coast is another one on the sharp picture, so the land is counted again.
            (map.picture, map.land_search) = (Some(Arc::clone(sharper)), Arc::default());
            map.identity = super::next_identity();
        }
    }
}

impl ShownMap
{
    /// The map with its sharp picture, however long that takes. Only for a map that nobody
    /// waits to see: what is counted on it is then the same every time.
    pub(in super::super) fn once_sharp(mut self) -> Self
    {
        let shapes = self.late_shapes.as_ref().and_then(LateShapes::take);
        // error: allow without its shapes the map stays as the game has it
        let drawing = shapes.and_then(|shapes| return shapes.recv().ok()?.ok());
        if let Some((drawing, picture)) = drawing.zip(self.picture.as_ref())
        {
            self.picture = Some(Arc::new(picture.with_drawing(drawing)));
            self.identity = super::next_identity();
        }
        return self;
    }
}

impl MapPanelState
{
    /// Whether the map gets sharper in a moment.
    pub(crate) fn is_sharpening(&self) -> bool
    {
        return matches!(&self.sharpening, Some(Sharpening { sharper: Sharper::Coming(_), .. }));
    }

    /// Take the sharp picture when it is there. A read that began before has the blurred
    /// one, so that is known until no read is left.
    pub(super) fn follow_sharpening(&mut self, context: &egui::Context)
    {
        let late = self.map.as_ref().and_then(|map| return map.late_shapes.as_ref()?.take().zip(map.picture.clone()));
        if let Some((shapes, picture)) = late
        {
            self.sharpening = Some(Sharpening::begin(context, &picture, shapes));
        }
        let Some(sharpening) = &mut self.sharpening else
        {
            return;
        };
        if let Sharper::Coming(receiver) = &sharpening.sharper
        {
            match receiver.try_recv()
            {
                Ok(Ok(picture)) => sharpening.sharper = Sharper::There(Arc::new(picture)),
                Ok(Err(note)) =>
                {
                    if let Some(map) = &mut self.map
                    {
                        Arc::make_mut(map).model.layout.notes.push(note);
                    }
                    self.sharpening = None;
                    return;
                }
                Err(_) => return,
            }
        }
        sharpening.sharpen(&mut self.map);
        sharpening.sharpen(&mut self.last_read);
        if !self.load.is_running()
        {
            self.sharpening = None;
        }
    }
}
