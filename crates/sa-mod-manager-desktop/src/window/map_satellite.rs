//! The satellite view of the map: the world of the game itself, seen from above. The first
//! time it is painted from the game's files, which takes a while; until then the map stays
//! as it is and says how far that is.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;

use super::map_panel::ShownMap;
use super::map_picture::MapPicture;
use sa_mod_manager_world_flight::Sky;
use crate::capabilities::world_map::satellite::{Satellite, SatelliteSource};
use crate::game_launch::RunningGame;

/// How often the world being painted looks whether the game is running, and how long it
/// rests between two looks while it is. Painting the whole world uses several threads;
/// while somebody plays, those belong to the game.
const GAME_CHECK: Duration = Duration::from_secs(2);
const PAUSE_STEP: Duration = Duration::from_millis(400);

/// The world that is shown: of which package, out of which files, under how large a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldAsked
{
    pub package: String,
    pub source: SatelliteSource,
    pub files_root: PathBuf,
    pub size: [u32; 2],
}

#[derive(Default)]
pub(crate) struct SatelliteView
{
    /// The user has chosen it. A game without one shows its map.
    pub(crate) is_wanted: bool,
    of: Option<WorldAsked>,
    state: State,
    /// The light of the sky that is asked for, such as a time of day.
    sky: Sky,
    /// The light that the picture there now was painted in.
    painted_sky: Sky,
}

#[derive(Default)]
enum State
{
    #[default]
    None,
    Coming(Coming),
    There(Arc<MapPicture>),
    Failed(String),
}

struct Coming
{
    told: Arc<Told>,
    receiver: Receiver<Result<MapPicture, String>>,
}

/// What the thread that paints says, and whether anybody still wants it.
#[derive(Default)]
struct Told
{
    /// How much is painted, of a thousand. Nothing while what is there is opened.
    thousandths: AtomicU32,
    is_dropped: AtomicBool,
}

impl Drop for Coming
{
    fn drop(&mut self)
    {
        self.told.is_dropped.store(true, Ordering::Relaxed);
    }
}

impl SatelliteView
{
    /// Begin to paint when it is wanted, and take what is painted.
    pub(super) fn follow(&mut self, context: &egui::Context, map: Option<&ShownMap>, game_root: &Path)
    {
        let asked = map.filter(|_| return self.is_wanted).and_then(ShownMap::world_asked);
        if let Some(asked) = asked && (self.of.as_ref() != Some(&asked) || self.painted_sky != self.sky)
        {
            self.state = State::Coming(Coming::begin(context, asked.clone(), game_root.to_path_buf(), self.sky));
            self.of = Some(asked);
            self.painted_sky = self.sky;
        }
        if !self.is_wanted && matches!(self.state, State::Coming(_))
        {
            // Nobody waits for it any more. What was painted by then is not kept.
            *self = Self::default();
        }
        let State::Coming(coming) = &self.state else
        {
            return;
        };
        self.state = match coming.receiver.try_recv()
        {
            Ok(Ok(picture)) => State::There(Arc::new(picture)),
            Ok(Err(reason)) => State::Failed(reason),
            Err(TryRecvError::Disconnected) => State::Failed("painting it ended with an error; the log of the manager has it".to_string()),
            Err(TryRecvError::Empty) => return,
        };
    }

    /// The picture to draw in the place of the map's own.
    pub(crate) fn over(&self, own: &Arc<MapPicture>) -> Arc<MapPicture>
    {
        return match &self.state
        {
            State::There(picture) if self.is_wanted && picture.size() == own.size() => Arc::clone(picture),
            _ => Arc::clone(own),
        };
    }

    /// The world itself, when it is painted, whether it is shown or not.
    pub(crate) fn picture(&self) -> Option<&Arc<MapPicture>>
    {
        return match &self.state
        {
            State::There(picture) => Some(picture),
            _ => None,
        };
    }

    /// Show the world instead of the map, or the map again. What failed is tried anew.
    pub(crate) fn turn(&mut self)
    {
        self.is_wanted = !self.is_wanted;
        if self.is_wanted && matches!(self.state, State::Failed(_))
        {
            self.forget();
        }
    }

    pub(crate) fn is_coming(&self) -> bool
    {
        return matches!(self.state, State::Coming(_));
    }

    /// How much of it is painted, from 0 to 1, while it is painted for the first time.
    pub(crate) fn share_painted(&self) -> Option<f32>
    {
        let State::Coming(coming) = &self.state else
        {
            return None;
        };
        let thousandths = u16::try_from(coming.told.thousandths.load(Ordering::Relaxed)).unwrap_or(u16::MAX);
        return (thousandths > 0).then(|| return f32::from(thousandths) / 1000.0);
    }

    /// Why there is none, when it was asked for.
    pub(crate) fn failure(&self) -> Option<&str>
    {
        return match &self.state
        {
            State::Failed(reason) if self.is_wanted => Some(reason),
            _ => None,
        };
    }

    /// Paint it again, when the files of the game are read again or it failed.
    pub(crate) fn forget(&mut self)
    {
        *self = Self { is_wanted: self.is_wanted, sky: self.sky, painted_sky: self.sky, ..Self::default() };
    }

    /// Show the world in another light of the sky, such as another time of day. It is painted
    /// anew in it.
    pub(crate) fn set_sky(&mut self, sky: Sky)
    {
        self.sky = sky;
    }
}

impl Coming
{
    fn begin(context: &egui::Context, asked: WorldAsked, game_root: PathBuf, sky: Sky) -> Self
    {
        let (sender, receiver) = channel();
        let told = Arc::new(Told::default());
        let (context, tell) = (context.clone(), Arc::clone(&told));
        std::thread::spawn(move || {
            let made = made(&asked, &game_root, &context, &tell, sky);
            // error: allow nobody waits for it any more
            let _ = sender.send(made);
            context.request_repaint();
        });
        return Self { told, receiver };
    }
}

struct GamePause
{
    checked: Instant,
    is_game_running: bool,
}

fn made(asked: &WorldAsked, game_root: &Path, context: &egui::Context, told: &Told, sky: Sky) -> Result<MapPicture, String>
{
    let pause = Mutex::new(GamePause { checked: Instant::now(), is_game_running: false });
    let tell = |share: f32| {
        // cast: allow a share is between 0 and 1
        told.thousandths.fetch_max((share * 1000.0) as u32, Ordering::Relaxed);
        context.request_repaint();
        loop
        {
            if told.is_dropped.load(Ordering::Relaxed)
            {
                return false;
            }
            let is_game_running = {
                let mut pause = pause.lock().unwrap_or_else(PoisonError::into_inner);
                if pause.checked.elapsed() >= GAME_CHECK
                {
                    pause.checked = Instant::now();
                    pause.is_game_running = !RunningGame::all_of(game_root).is_empty();
                }
                pause.is_game_running
            };
            if !is_game_running
            {
                return true;
            }
            std::thread::sleep(PAUSE_STEP);
        }
    };
    return painted_world_in(asked, game_root, &tell, sky);
}

/// The world as a picture, painted first when nobody has looked at it before. `told` hears
/// how much of that is done, and says whether to go on.
pub(crate) fn painted_world(asked: &WorldAsked, game_root: &Path, told: &(dyn Fn(f32) -> bool + Sync)) -> Result<MapPicture, String>
{
    return painted_world_in(asked, game_root, told, Sky::day());
}

/// The same in the given light of the sky.
pub(crate) fn painted_world_in(asked: &WorldAsked, game_root: &Path, told: &(dyn Fn(f32) -> bool + Sync), sky: Sky) -> Result<MapPicture, String>
{
    let satellite = Satellite::open_in(&asked.package, &asked.source, game_root, &asked.files_root, asked.size, sky).map_err(|reason| return reason.to_string())?;
    if !satellite.is_made()
    {
        satellite.make(told).map_err(|reason| return reason.to_string())?;
    }
    return MapPicture::of_satellite(satellite);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn coming(receiver: Receiver<Result<MapPicture, String>>) -> SatelliteView
    {
        return SatelliteView { is_wanted: true, of: None, state: State::Coming(Coming { told: Arc::default(), receiver }), ..SatelliteView::default() };
    }

    fn follow(view: &mut SatelliteView)
    {
        view.follow(&egui::Context::default(), None, Path::new("nowhere"));
    }

    #[test]
    fn while_it_is_painted_the_map_stays_and_the_share_is_told()
    {
        let (_sender, receiver) = channel();
        let mut view = coming(receiver);
        follow(&mut view);
        assert!(view.is_coming() && view.share_painted().is_none(), "it is only opened");
        if let State::Coming(coming) = &view.state
        {
            coming.told.thousandths.store(420, Ordering::Relaxed);
        }
        assert!(view.share_painted().is_some_and(|share| return (share - 0.42).abs() < 0.001));
        assert!(view.picture().is_none() && view.failure().is_none());
    }

    #[test]
    fn nobody_paints_on_once_it_is_not_wanted_any_more()
    {
        let (_sender, receiver) = channel();
        let mut view = coming(receiver);
        let State::Coming(painter) = &view.state else
        {
            panic!("it is painted");
        };
        let told = Arc::clone(&painter.told);
        view.turn();
        follow(&mut view);
        assert!(!view.is_coming() && told.is_dropped.load(Ordering::Relaxed));
    }

    #[test]
    fn what_went_wrong_is_said_and_tried_again_when_it_is_wanted_again()
    {
        let (sender, receiver) = channel();
        sender.send(Err("the archive is torn".to_string())).expect("somebody waits");
        let mut view = coming(receiver);
        follow(&mut view);
        assert_eq!(view.failure(), Some("the archive is torn"));
        view.turn();
        assert_eq!(view.failure(), None, "nobody asked for it");
        view.turn();
        assert!(view.is_wanted && view.failure().is_none() && view.of.is_none(), "it begins anew");
    }

    #[test]
    fn a_painter_that_ended_without_a_word_is_not_waited_for()
    {
        let (sender, receiver) = channel();
        drop(sender);
        let mut view = coming(receiver);
        follow(&mut view);
        assert!(view.failure().is_some() && !view.is_coming());
    }
}
