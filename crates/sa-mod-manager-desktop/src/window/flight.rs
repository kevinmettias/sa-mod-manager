//! The world of a game in three dimensions, in the place of the map. The camera of the map
//! says which place is seen from how far away; what is added here is the way it looks and how
//! far it leans, so that all that moves the map moves this view as well.

mod how_high;
mod open_side;
mod painted_ground;
mod picture;
mod still_view;

pub(crate) use self::how_high::HowHigh;
pub(crate) use self::painted_ground::{GroundColors, PaintedGround};
pub(crate) use self::still_view::{StillRows, StillView};

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use eframe::egui::{self, Pos2, Vec2, pos2};
use sa_mod_manager_world_flight::{Camera, Drawing, GroundPaint, Heights, LEAST_TILT, Loading, MOST_TILT, PackedTexture, Progress, Scene, Shape, Sky, Weather, WorldParts};

use super::map_panel::ShownMap;
use super::map_satellite::WorldAsked;
use crate::capabilities::world_map::satellite::Satellite;
use crate::workspace::free_memory;

/// How far the camera leans when the view is opened.
const FIRST_TILT: f32 = 0.92;
/// So long after somebody looked at it the last time the graphics card gets its memory back.
const KEPT: Duration = Duration::from_secs(90);
/// So much memory has to be free before a world is read, and so much stays free while it is:
/// a program that asks for more than there is ends on the spot.
const FREE_TO_OPEN: u64 = 3 << 30;
const LEFT_FREE: u64 = 1 << 30;
/// Behind the player it leans so far, and the place in the middle is ahead of them by this
/// share of what is seen.
const TILT_BEHIND: f32 = 1.24;
const AHEAD: f32 = 0.3;
/// The chest of the player, and not their feet, has to be seen.
const CHEST: f32 = 1.2;
/// So many metres around the player, who has to see the road, and around a place are cut open.
const OPEN_AROUND_PLAYER: f32 = 24.0;
const OPEN_AROUND_PLACE: f32 = 11.0;
/// Around a place that is visited the camera leans so far, and goes around it once, by so much
/// in a second.
const TILT_OF_VISIT: f32 = 1.0;
const ROUND: f32 = 0.16;
/// It turns back so far before a house that stands in the way.
const BEFORE_A_HOUSE: f32 = 0.12;
/// A place that somebody wants to see is shown with so many metres around it.
pub(crate) const VISIT_HIGH: f32 = 85.0;
/// From the street a place is seen from so many metres around it, the camera near the ground
/// and leaning toward the horizon, as somebody standing there would see it.
pub(crate) const STREET_HIGH: f32 = 26.0;
const TILT_OF_STREET: f32 = 1.40;
/// The camera comes to where it was sent this much of the way in a second, over and over.
const HASTE: f32 = 7.0;
/// The ground below the camera is the lowest one within so many metres: a street, and not
/// the roofs beside it.
const STREET: f32 = 24.0;
/// Nobody goes so many metres from one picture to the next: they are somewhere else now.
const FAR_IN_A_PICTURE: f32 = 40.0;
/// Two points of the map that are closer together are the same place.
pub(crate) const SAME_PLACE: f32 = 1e-5;

/// The way the camera looks: 0 to the north and growing clockwise, and how far it leans.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pose
{
    pub(crate) heading: f32,
    pub(crate) tilt: f32,
}

#[derive(Default)]
pub(crate) struct Flight
{
    pub(crate) is_wanted: bool,
    /// What is shown, on its way to what is wanted.
    shown: Pose,
    pub(crate) wanted: Pose,
    /// The height of the ground that is looked at, eased.
    level: Option<f32>,
    of: Option<WorldAsked>,
    state: State,
    /// It was drawn since the last time somebody asked, and when that was.
    is_drawn: bool,
    seen: Option<Instant>,
    /// What is painted on the ground.
    pub(crate) ground: PaintedGround,
    /// What was shown the last time, for a picture of it.
    still: Option<StillView>,
    /// The view goes along with the player of the running game, and whether it turns with them.
    is_along: bool,
    /// Where they were in the last picture, and how high.
    under_way: Option<(Pos2, f32)>,
    /// How high the running game says they are.
    told_height: Option<f32>,
    is_behind: bool,
    visit: Option<Visit>,
    /// The hour of the day the world is shown at, from 0 to 24; none is the light the map has
    /// always had.
    hour: Option<f32>,
    /// The weather over the world.
    weather: Weather,
}

/// A place that is seen from close by, because somebody wants to know what it looks like there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Visit
{
    /// On the map, 0 to 1 on both axes.
    place: Pos2,
    /// How high it lies, when the game's files say so.
    height: Option<f32>,
    /// The camera is not on its way there yet.
    is_new: bool,
    /// So far it still goes around it by itself, as an angle, and to which side.
    left: f32,
    side: f32,
    /// Somebody looks around there, and the camera goes nowhere by itself any more.
    is_held: bool,
    /// Seen from the street: low near the ground and leaning toward the horizon.
    is_street: bool,
}

#[derive(Default)]
enum State
{
    #[default]
    None,
    Opening(Receiver<Result<Flown, String>>),
    There(Arc<Flown>),
    Failed(String),
}

/// A world that is read and drawn.
pub(crate) struct Flown
{
    scene: Scene,
    heights: Arc<Heights>,
    /// The height of the sea.
    sea: f32,
    loading: Mutex<Loading>,
    drawing: Mutex<Option<Drawing>>,
    /// Where the upper left corner of the map lies in the world, and how far that reaches.
    corner: [f32; 2],
    sides: [f32; 2],
    /// Why the graphics card cannot draw it.
    refusal: OnceLock<&'static str>,
    /// Something of it was left out because the PC had too little memory.
    is_short: Arc<AtomicBool>,
}

/// Reads the world out of the game's files, as long as the PC has memory for it.
struct Parts
{
    satellite: Satellite,
    /// Set once something was left out because there was too little.
    is_short: Arc<AtomicBool>,
}

impl Parts
{
    fn has_room(&self) -> Result<(), String>
    {
        let room = is_enough_free(LEFT_FREE, free_memory());
        self.is_short.fetch_or(room.is_err(), Ordering::Relaxed);
        return room;
    }
}

impl WorldParts for Parts
{
    fn shapes(&self, names: &[&str], least: f32) -> Result<Vec<Shape>, String>
    {
        self.has_room()?;
        return self.satellite.shapes(names, least).map_err(|reason| return reason.to_string());
    }

    fn textures(&self, places: &[&str]) -> Result<Vec<Vec<PackedTexture>>, String>
    {
        self.has_room()?;
        return self.satellite.textures(places).map_err(|reason| return reason.to_string());
    }
}

/// An error in plain words when less memory is free than this.
fn is_enough_free(least: u64, free: Option<u64>) -> Result<(), String>
{
    let Some(free) = free.filter(|free| return *free < least) else
    {
        return Ok(());
    };
    // cast: allow the memory of a computer is told to a tenth of a gigabyte
    let gigabytes = |bytes: u64| return bytes as f64 / f64::from(1 << 30);
    return Err(format!(
        "only {:.1} GB of memory are free, and it needs {:.0} GB. Close the game or other programs, and switch it on again",
        gigabytes(free),
        gigabytes(least)
    ));
}

fn locked<T>(what: &Mutex<T>) -> MutexGuard<'_, T>
{
    return what.lock().unwrap_or_else(PoisonError::into_inner);
}

impl Flight
{
    /// Show the world or the map again.
    pub(crate) fn turn(&mut self)
    {
        self.is_wanted = !self.is_wanted;
        if self.is_wanted
        {
            // It begins as the map is seen, and leans over from there.
            (self.shown, self.wanted) = (Pose::default(), Pose { heading: 0.0, tilt: FIRST_TILT });
            let is_incomplete = matches!(&self.state, State::There(flown) if flown.lacks_something());
            if is_incomplete || matches!(self.state, State::Failed(_))
            {
                (self.state, self.of) = (State::None, None);
            }
        }
    }

    /// Go close to this place of the map as soon as the world is there, and around it.
    pub(crate) fn visit(&mut self, place: Pos2, height: Option<f32>)
    {
        self.go_close(place, height, false);
    }

    /// The same from the street: the camera stands low near the ground and looks toward the
    /// horizon, as somebody there would see the place.
    pub(crate) fn street(&mut self, place: Pos2, height: Option<f32>)
    {
        self.go_close(place, height, true);
    }

    fn go_close(&mut self, place: Pos2, height: Option<f32>, is_street: bool)
    {
        if !self.is_wanted
        {
            self.turn();
        }
        self.visit = Some(Visit { place, height, is_new: true, left: std::f32::consts::TAU, side: 1.0, is_held: false, is_street });
    }

    /// So many metres around the place that is visited are shown: more from above, fewer from
    /// the street.
    pub(crate) fn visit_high(&self) -> f32
    {
        return if self.visit.is_some_and(|visit| return visit.is_street) { STREET_HIGH } else { VISIT_HIGH };
    }

    /// The place to go to now, told once.
    pub(crate) fn begin_visit(&mut self) -> Option<Pos2>
    {
        let visit = self.visit.as_mut().filter(|visit| return visit.is_new)?;
        visit.is_new = false;
        self.wanted.tilt = if visit.is_street { TILT_OF_STREET } else { TILT_OF_VISIT };
        return Some(visit.place);
    }

    /// The place that is visited: it has to be seen, whatever stands before it.
    pub(crate) fn visited(&self) -> Option<Pos2>
    {
        return self.visit.map(|visit| return visit.place);
    }

    pub(crate) fn end_visit(&mut self)
    {
        self.visit = None;
    }

    /// Stay where it is: somebody looks more closely.
    pub(crate) fn stand_still(&mut self)
    {
        self.go_nowhere();
        if let Some(visit) = &mut self.visit
        {
            visit.is_held = true;
        }
    }

    /// Do not go around the place that is visited.
    pub(crate) fn go_nowhere(&mut self)
    {
        if let Some(visit) = &mut self.visit
        {
            visit.left = 0.0;
        }
    }

    /// As long as nobody has taken hold of it, a place that is visited is looked at from a side
    /// where nothing stands before it. The world is still being read then, and a house can
    /// turn up.
    fn seek_the_open(&mut self)
    {
        let Some(visit) = self.visit.filter(|visit| return !visit.is_new && !visit.is_held && !self.is_along) else
        {
            return;
        };
        let Some(flown) = self.world().map(Arc::clone) else
        {
            return;
        };
        let place = flown.foot(visit.place, visit.height, true);
        let away = Camera::above(place, VISIT_HIGH).distance;
        if !flown.is_open_from(place, self.wanted, away)
        {
            self.wanted = flown.open_pose(place, self.wanted, away);
        }
        let is_open = |side: f32| return flown.is_open_from(place, Pose { heading: self.wanted.heading + side * BEFORE_A_HOUSE, ..self.wanted }, away);
        let side = [visit.side, -visit.side].into_iter().find(|side| return is_open(*side));
        if let Some(visit) = &mut self.visit
        {
            // Between two houses it stands still.
            (visit.side, visit.left) = side.map_or((visit.side, 0.0), |side| return (side, visit.left));
        }
    }

    /// Let the world go once nobody has looked at it for a while: a game may want the memory
    /// of the graphics card. This is asked in every frame, on whatever page the window is.
    pub(crate) fn let_go_unseen(&mut self, context: &egui::Context)
    {
        if !matches!(self.state, State::There(_))
        {
            return;
        }
        if std::mem::take(&mut self.is_drawn) || self.seen.is_none()
        {
            self.seen = Some(Instant::now());
        }
        match self.seen.and_then(|seen| return KEPT.checked_sub(seen.elapsed()))
        {
            Some(left) => context.request_repaint_after(left.saturating_add(Duration::from_secs(1))),
            None => self.forget(),
        }
    }

    /// Open the world when it is wanted.
    pub(super) fn follow(&mut self, context: &egui::Context, map: Option<&ShownMap>, game_root: &Path, focus: Pos2)
    {
        if !self.is_wanted
        {
            return;
        }
        let asked = map.and_then(ShownMap::world_asked);
        if let Some(asked) = asked && self.of.as_ref() != Some(&asked)
        {
            self.state = State::Opening(opened(context, asked.clone(), game_root.to_path_buf(), focus));
            (self.of, self.level) = (Some(asked), None);
        }
        let State::Opening(receiver) = &self.state else
        {
            return;
        };
        self.state = match receiver.try_recv()
        {
            Ok(Ok(flown)) => State::There(Arc::new(flown)),
            Ok(Err(reason)) => State::Failed(reason),
            Err(TryRecvError::Disconnected) => State::Failed("opening it ended with an error; the log of the manager has it".to_string()),
            Err(TryRecvError::Empty) => return,
        };
    }

    /// Let the world go, because another game is opened. The way it is looked at stays.
    pub(super) fn forget(&mut self)
    {
        (self.state, self.of, self.level, self.seen, self.still) = (State::None, None, None, None, None);
    }

    /// The world, once there is something of it to draw.
    pub(crate) fn world(&self) -> Option<&Arc<Flown>>
    {
        return match &self.state
        {
            State::There(flown) if self.is_wanted => Some(flown),
            _ => None,
        };
    }

    /// The world when it was read, also while the flat map is shown.
    pub(crate) fn known_world(&self) -> Option<&Flown>
    {
        return match &self.state
        {
            State::There(flown) => Some(flown),
            _ => None,
        };
    }

    /// Whether there is so much of it that it can take the place of the map.
    pub(crate) fn is_ready(&self) -> bool
    {
        return self.world().is_some() && self.failure().is_none() && !matches!(self.progress(), Some(Progress::FromAfar(_)));
    }

    /// Take what was read of the world while the map is still shown over this area.
    pub(crate) fn take_unseen(&mut self, context: &egui::Context, area: egui::Rect) -> Option<egui::PaintCallback>
    {
        let taking = self.world().filter(|_| return self.failure().is_none())?.taking(context, area);
        self.is_drawn = true;
        return Some(taking);
    }

    /// How far it is, or why there is none, while somebody waits for it.
    pub(crate) fn in_words(&self) -> Option<String>
    {
        if !self.is_wanted
        {
            return None;
        }
        if let Some(reason) = self.failure()
        {
            return Some(format!("There is no 3D view: {reason}"));
        }
        if let State::There(flown) = &self.state
            && let Some(reason) = locked(&flown.loading).failure()
        {
            return Some(format!("There is no 3D view: {reason}"));
        }
        return match self.progress()?
        {
            Progress::FromAfar(share) => Some(format!("The 3D view comes as soon as the world is read from the game's files: {:.0}%", share * 100.0)),
            _ if self.world().is_some_and(|flown| return flown.lacks_something()) => Some("Parts of the world are missing: this PC has too little memory for them. Close another program, and press T twice to read it again.".to_string()),
            Progress::Near => Some("Reading what is near\u{2026}".to_string()),
            Progress::Done => None,
        };
    }

    /// The view that is shown now, for a picture of it.
    pub(crate) fn still(&self) -> Option<&StillView>
    {
        return self.still.as_ref().filter(|_| return self.world().is_some() && self.failure().is_none());
    }

    /// The camera that is shown now, in a part of the window with these sides.
    pub(crate) fn show_as(&mut self, camera: Camera, sides: Vec2)
    {
        self.still = self.world().map(|flown| return StillView { flown: Arc::clone(flown), camera, sides });
    }

    /// The light of the sky over the world at the hour chosen, or the map's own light.
    pub(crate) fn sky(&self) -> Sky
    {
        return self.hour.map_or_else(Sky::day, Sky::at_hour).in_weather(self.weather);
    }

    /// The weather over the world.
    pub(crate) fn weather(&self) -> Weather
    {
        return self.weather;
    }

    /// Go on to the next weather: clear, overcast, fog, and clear again.
    pub(crate) fn turn_the_weather(&mut self)
    {
        self.weather = self.weather.next();
    }

    /// The hour of the day, when somebody chose one.
    pub(crate) fn hour(&self) -> Option<f32>
    {
        return self.hour;
    }

    /// Move the time of day by so many hours. The first move starts at noon, and the day turns
    /// round at midnight.
    pub(crate) fn turn_the_hour(&mut self, by: f32)
    {
        let hour = self.hour.unwrap_or(12.0) + by;
        self.hour = Some(hour.rem_euclid(24.0));
    }

    /// Why there is none, when it was asked for.
    pub(crate) fn failure(&self) -> Option<&str>
    {
        return match &self.state
        {
            State::Failed(reason) => Some(reason),
            State::There(flown) => flown.refusal.get().copied(),
            _ => None,
        };
    }

    /// Whether something of it is still read.
    pub(crate) fn is_coming(&self) -> bool
    {
        return self.progress().is_some_and(|progress| return progress != Progress::Done);
    }

    /// How far the reading of the world is, while it is wanted.
    pub(crate) fn progress(&self) -> Option<Progress>
    {
        return match &self.state
        {
            State::There(flown) => Some(locked(&flown.loading).progress()),
            State::Opening(_) => Some(Progress::FromAfar(0.0)),
            State::None | State::Failed(_) => None,
        };
    }

    /// Turn and lean by so much, by hand.
    pub(crate) fn lean(&mut self, heading: f32, tilt: f32)
    {
        self.wanted.heading += heading;
        // Whoever looks around wants to see what is there.
        self.is_behind &= heading.abs() <= 0.0;
        self.stand_still();
        self.wanted.tilt = (self.wanted.tilt + tilt).clamp(LEAST_TILT, MOST_TILT);
    }

    /// Go along with the player from now on, or no longer. Returns whether that begins now: the
    /// view goes behind them then.
    pub(crate) fn go_behind(&mut self, is_along: bool) -> bool
    {
        let is_beginning = is_along && !self.is_along;
        self.is_along = is_along;
        self.is_behind = is_beginning || (self.is_behind && is_along);
        if is_beginning
        {
            self.wanted.tilt = TILT_BEHIND;
        }
        return is_beginning;
    }

    /// The player looks this way now. The view turns with them, the short way round.
    pub(crate) fn turn_along(&mut self, heading: f32)
    {
        if self.is_behind
        {
            self.wanted.heading = nearest_turn(heading, self.shown.heading);
        }
    }

    /// A click on the compass: north is up again. Along with the player the next click lets
    /// the view turn with them again.
    pub(crate) fn turn_compass(&mut self, is_along: bool)
    {
        self.is_behind = is_along && !self.is_behind;
        if !self.is_behind
        {
            self.wanted.heading = nearest_turn(0.0, self.shown.heading);
        }
    }

    pub(crate) fn pose(&self) -> Pose
    {
        return self.shown;
    }

    /// Go some of the way to what is wanted. Returns whether there is some left.
    pub(crate) fn step(&mut self, seconds: f32) -> bool
    {
        self.seek_the_open();
        let part = 1.0 - (-HASTE * seconds).exp();
        self.shown.heading += (self.wanted.heading - self.shown.heading) * part;
        self.shown.tilt += (self.wanted.tilt - self.shown.tilt) * part;
        let round = self.visit.as_mut().filter(|visit| return !visit.is_new && visit.left > 0.0).map(|visit| {
            let round = (ROUND * seconds).min(visit.left);
            visit.left -= round;
            return round * visit.side;
        });
        self.wanted.heading += round.unwrap_or(0.0);
        self.shown.heading += round.unwrap_or(0.0);
        let is_near = (self.wanted.heading - self.shown.heading).abs() < 1e-3 && (self.wanted.tilt - self.shown.tilt).abs() < 1e-3;
        if is_near
        {
            self.shown = self.wanted;
        }
        return !is_near || round.is_some();
    }

    /// Be there at once.
    pub(crate) fn arrive(&mut self)
    {
        self.shown = self.wanted;
        self.level = None;
    }

    /// How high the player is who goes along: on a bridge they stay on that, and between houses
    /// on the street.
    fn height_under_way(&mut self, flown: &Flown, place: Pos2) -> f32
    {
        if let Some(height) = self.told_height
        {
            self.under_way = Some((place, height));
            return height;
        }
        let near = |before: &(Pos2, f32)| {
            let ([x, y], [was_x, was_y]) = (flown.in_world(place), flown.in_world(before.0));
            return (x - was_x).hypot(y - was_y) < FAR_IN_A_PICTURE;
        };
        let before = self.under_way.filter(near).map(|(_, height)| return height);
        let [_, _, height] = before.map_or_else(|| return flown.on_ground(place), |before| return flown.under_way(place, before));
        self.under_way = Some((place, height));
        return height;
    }

    /// The running game says how high the player is, or it does not.
    pub(crate) fn hear_height(&mut self, height: Option<f32>)
    {
        self.told_height = height;
    }

    /// How high the player is whom the view goes along with.
    pub(crate) fn height_of_player(&self) -> Option<f32>
    {
        return self.under_way.filter(|_| return self.is_along).map(|(_, height)| return height);
    }

    /// The camera over this place of the map that shows so many metres from its lower to its
    /// upper edge. The flag says whether it still moves by itself.
    pub(crate) fn camera(&mut self, middle: Pos2, high: f32, seconds: f32) -> Option<(Camera, bool)>
    {
        let flown = Arc::clone(self.world()?);
        self.is_drawn = true;
        let [x, y] = flown.in_world(middle);
        let (side, front) = self.shown.heading.sin_cos();
        let ahead = if self.is_behind { high * AHEAD } else { 0.0 };
        let place = [x + side * ahead, y + front * ahead];
        // The street is that of the player: a hill ahead would lift the view.
        let street = if self.is_along { self.height_under_way(&flown, middle) } else { flown.street([x, y]) };
        let visited = self.visit.filter(|_| return !self.is_along).map(|visit| return (visit.place, flown.foot(visit.place, visit.height, true)));
        // What is up on a roof is looked at there, and not at the street below it.
        let street = visited.filter(|(place, _)| return place.distance(middle) < SAME_PLACE).map_or(street, |(_, [_, _, height])| return height);
        let level = self.level.map_or(street, |level| return level + (street - level) * (1.0 - (-HASTE * 0.5 * seconds).exp()));
        let is_moving = (street - level).abs() > high * 1e-3;
        self.level = Some(if is_moving { level } else { street });
        let above = Camera::above([place[0], place[1], self.level.unwrap_or(street)], high);
        if !ONCE.swap(true, std::sync::atomic::Ordering::Relaxed) { eprintln!("FLIGHTDBG middle {:?} world {:?} street {} level {:?} high {} above {:?} tilt {} heading {}", middle, [x, y], street, self.level, high, above, self.shown.tilt, self.shown.heading); }
        // From close behind them houses would stand in the way.
        let visited = visited.map(|(_, [x, y, height])| return ([x, y, height + CHEST], OPEN_AROUND_PLACE));
        let open_to = if self.is_along { Some(([x, y, street + CHEST], OPEN_AROUND_PLAYER)) } else { visited };
        return Some((Camera { heading: self.shown.heading, tilt: self.shown.tilt, open_to, ..above }, is_moving));
    }
}

/// The same direction as `heading` with as many whole turns as `shown` has, so that the view
/// does not spin around.
fn nearest_turn(heading: f32, shown: f32) -> f32
{
    use std::f32::consts::{PI, TAU};
    return shown + (heading - shown + PI).rem_euclid(TAU) - PI;
}

fn opened(context: &egui::Context, asked: WorldAsked, game_root: PathBuf, focus: Pos2) -> Receiver<Result<Flown, String>>
{
    let (sender, receiver) = channel();
    let context = context.clone();
    std::thread::spawn(move || {
        // error: allow nobody waits for it any more
        let _ = sender.send(Flown::open(&context, &asked, &game_root, focus));
        context.request_repaint();
    });
    return receiver;
}

impl Flown
{
    fn open(context: &egui::Context, asked: &WorldAsked, game_root: &Path, focus: Pos2) -> Result<Self, String>
    {
        is_enough_free(FREE_TO_OPEN, free_memory())?;
        let satellite = Satellite::open(&asked.package, &asked.source, game_root, &asked.files_root, asked.size).map_err(|reason| return reason.to_string())?;
        let scene = Scene::of(satellite.world().map_err(|reason| return reason.to_string())?.clone());
        let (corner, sides) = satellite.ground();
        let heights = Arc::new(Heights::over([corner[0], corner[1] - sides[1]], [corner[0] + sides[0], corner[1]]));
        let middle = [corner[0] + focus.x * sides[0], corner[1] - focus.y * sides[1]];
        let tell = {
            let context = context.clone();
            move || context.request_repaint()
        };
        let is_short = Arc::new(AtomicBool::new(false));
        let loading = scene.read(Arc::new(Parts { satellite, is_short: Arc::clone(&is_short) }), &heights, (middle, Satellite::readers()), tell);
        return Ok(Self { sea: scene.sea_level(), scene, heights, loading: Mutex::new(loading), drawing: Mutex::default(), corner, sides, refusal: OnceLock::new(), is_short });
    }

    /// Whether some of it was left out because the PC or its graphics card has no room for it.
    fn lacks_something(&self) -> bool
    {
        return self.is_short.load(Ordering::Relaxed) || locked(&self.drawing).as_ref().is_some_and(Drawing::is_full);
    }

    /// Where a point of the map lies in the world.
    pub(crate) fn in_world(&self, point: Pos2) -> [f32; 2]
    {
        return [self.corner[0] + point.x * self.sides[0], self.corner[1] - point.y * self.sides[1]];
    }

    /// The other way round.
    pub(crate) fn on_map(&self, [x, y]: [f32; 2]) -> Pos2
    {
        return pos2((x - self.corner[0]) / self.sides[0], (self.corner[1] - y) / self.sides[1]);
    }

    /// Ground of the size of the map, with nothing painted on it.
    pub(crate) fn bare_ground(&self) -> GroundPaint
    {
        return GroundPaint::over(self.corner, self.sides);
    }

    /// How many metres of the world the map is wide and high.
    pub(crate) fn sides(&self) -> Vec2
    {
        return self.sides.into();
    }

    /// The top of what stands at a point of the map.
    pub(crate) fn on_top(&self, point: Pos2) -> [f32; 3]
    {
        let [x, y] = self.in_world(point);
        return [x, y, self.top_at([x, y])];
    }

    /// The same at a place of the world; on the sea it is the water.
    fn top_at(&self, place: [f32; 2]) -> f32
    {
        return self.heights.at(place).map_or(self.sea, |height| return height.max(self.sea));
    }

    /// The street at a point of the map, and not the roofs beside it.
    pub(crate) fn on_street(&self, point: Pos2) -> [f32; 3]
    {
        let place = self.in_world(point);
        return [place[0], place[1], self.street(place)];
    }

    pub(crate) fn heights(&self) -> &Heights
    {
        return &self.heights;
    }

    /// The lowest ground around a place of the world.
    pub(crate) fn street(&self, [x, y]: [f32; 2]) -> f32
    {
        let around = [[0.0, 0.0], [STREET, 0.0], [-STREET, 0.0], [0.0, STREET], [0.0, -STREET]];
        let heights = around.iter().filter_map(|[aside, ahead]| return self.heights.at([x + aside, y + ahead]));
        let lowest = heights.fold(f32::MAX, f32::min);
        return if lowest < f32::MAX { lowest.max(self.sea) } else { self.sea };
    }
}

/// Files with nothing in them.
#[cfg(test)]
struct Nothing;

#[cfg(test)]
impl WorldParts for Nothing
{
    fn shapes(&self, _: &[&str], _: f32) -> Result<Vec<Shape>, String>
    {
        return Ok(Vec::new());
    }

    fn textures(&self, _: &[&str]) -> Result<Vec<Vec<PackedTexture>>, String>
    {
        return Ok(Vec::new());
    }
}

#[cfg(test)]
impl Flight
{
    /// Flat ground under the whole map, so many metres wide and high, seen from straight above.
    pub(crate) fn over_a_plain(side: f32) -> Self
    {
        let heights = Arc::new(Heights::over([0.0, 0.0], [side, side]));
        let corner = |x: f32, y: f32| return [x, y, 10.0];
        heights.cover([corner(0.0, 0.0), corner(side, 0.0), corner(side, side)]);
        heights.cover([corner(0.0, 0.0), corner(side, side), corner(0.0, side)]);
        let scene = Scene::of(sa_mod_manager_world_flight::World::default());
        let loading = scene.read(Arc::new(Nothing), &heights, ([0.0; 2], 1), || {});
        let flown = Flown { sea: 0.0, scene, heights, loading: Mutex::new(loading), drawing: Mutex::default(), corner: [0.0, side], sides: [side; 2], refusal: OnceLock::new(), is_short: Arc::default() };
        return Self { is_wanted: true, state: State::There(Arc::new(flown)), ..Self::default() };
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_world_is_not_read_where_the_memory_is_short()
    {
        assert_eq!(is_enough_free(FREE_TO_OPEN, None), Ok(()), "nobody can tell");
        assert_eq!(is_enough_free(FREE_TO_OPEN, Some(4 << 30)), Ok(()));
        let told = is_enough_free(FREE_TO_OPEN, Some(1 << 30)).expect_err("too little");
        assert!(told.starts_with("only 1.0 GB of memory are free, and it needs 3 GB."), "{told}");
    }

    #[test]
    fn the_hour_of_the_day_moves_round_and_the_map_light_is_there_until_then()
    {
        let mut flight = Flight::default();
        assert_eq!((flight.hour(), flight.sky()), (None, Sky::day()));
        flight.turn_the_hour(1.0);
        assert_eq!((flight.hour(), flight.sky()), (Some(13.0), Sky::at_hour(13.0)), "the first move begins at noon");
        flight.turn_the_hour(-14.0);
        assert_eq!(flight.hour(), Some(23.0));
        flight.turn_the_hour(2.0);
        assert_eq!(flight.hour(), Some(1.0), "midnight turns the day");
        assert_eq!((flight.weather(), flight.sky()), (Weather::Clear, Sky::at_hour(1.0)));
        flight.turn_the_weather();
        assert_eq!((flight.weather(), flight.sky()), (Weather::Overcast, Sky::at_hour(1.0).in_weather(Weather::Overcast)));
        flight.turn_the_weather();
        assert_eq!(flight.weather(), Weather::Fog);
        flight.turn_the_weather();
        assert_eq!(flight.weather(), Weather::Clear);
    }

    #[test]
    fn the_ground_is_told_by_the_places_of_the_map()
    {
        let flight = Flight::over_a_plain(1000.0);
        let flown = flight.world().expect("it is there");
        assert_eq!(flown.in_world(pos2(0.25, 0.25)), [250.0, 750.0], "north is up");
        assert!(flown.on_map([250.0, 750.0]).distance(pos2(0.25, 0.25)) < 1e-5);
        assert!((flown.on_top(pos2(0.5, 0.5))[2] - 10.0).abs() < 0.1 && (flown.on_street(pos2(0.5, 0.5))[2] - 10.0).abs() < 0.1);
        assert!(!matches!(flight.progress(), Some(Progress::FromAfar(_))), "there is nothing to read");
    }

    #[test]
    fn the_map_stays_until_the_world_is_there()
    {
        let context = egui::Context::default();
        let area = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        let mut flight = Flight { is_wanted: true, ..Flight::default() };
        assert!(!flight.is_ready() && flight.take_unseen(&context, area).is_none() && flight.in_words().is_none());
        let (_sender, receiver) = channel();
        flight.state = State::Opening(receiver);
        assert!(!flight.is_ready());
        assert_eq!(flight.in_words().as_deref(), Some("The 3D view comes as soon as the world is read from the game's files: 0%"));
        flight.state = State::Failed("torn".to_string());
        assert!(!flight.is_ready());
        assert_eq!(flight.in_words().as_deref(), Some("There is no 3D view: torn"));
        let mut flight = Flight::over_a_plain(1000.0);
        assert!(flight.is_ready() && flight.take_unseen(&context, area).is_some());
        flight.is_wanted = false;
        assert!(!flight.is_ready() && flight.in_words().is_none(), "nobody waits for it");
    }

    #[test]
    fn a_picture_of_it_has_the_shape_of_the_window()
    {
        let mut flight = Flight::over_a_plain(1000.0);
        assert!(flight.still().is_none(), "nobody saw it yet");
        let (camera, _) = flight.camera(pos2(0.5, 0.5), 500.0, 0.1).expect("a camera");
        flight.show_as(camera, egui::vec2(1200.0, 800.0));
        let still = flight.still().expect("it is shown");
        assert_eq!((still.size_with(8192), still.size_with(300)), ([8192, 5461], [300, 200]));
        assert!(still.rows([300, 200]).is_none(), "the graphics card has drawn nothing");
        flight.turn();
        assert!(flight.still().is_none(), "the map is shown again");
    }

    #[test]
    fn it_begins_as_the_map_is_seen_and_leans_over()
    {
        let mut flight = Flight::default();
        flight.turn();
        assert!(flight.is_wanted && flight.pose() == Pose::default());
        assert!(flight.step(0.1), "it is on its way");
        assert!(flight.pose().tilt > 0.0 && flight.pose().tilt < FIRST_TILT);
        flight.arrive();
        assert!(!flight.step(0.1));
        assert_eq!(flight.pose(), Pose { heading: 0.0, tilt: FIRST_TILT });
    }

    #[test]
    fn it_goes_when_nobody_has_looked_at_it_for_a_while_and_stays_as_long_as_it_is_drawn()
    {
        let context = egui::Context::default();
        let mut flight = Flight::over_a_plain(1000.0);
        let long_ago = Instant::now().checked_sub(KEPT.saturating_mul(2)).expect("the PC runs long enough");
        flight.seen = Some(long_ago);
        assert!(flight.camera(pos2(0.5, 0.5), 500.0, 0.1).is_some());
        flight.let_go_unseen(&context);
        assert!(flight.world().is_some(), "it was drawn just now");
        flight.seen = Some(long_ago);
        flight.let_go_unseen(&context);
        assert!(flight.world().is_none() && flight.is_wanted, "it is opened again when somebody comes back");
    }

    #[test]
    fn it_never_looks_up_from_below_the_ground()
    {
        let mut flight = Flight::default();
        flight.lean(0.4, 9.0);
        assert_eq!(flight.wanted, Pose { heading: 0.4, tilt: MOST_TILT });
        flight.lean(0.0, -9.0);
        assert_eq!(flight.wanted.tilt.to_bits(), LEAST_TILT.to_bits());
    }

    #[test]
    fn a_place_is_visited_once_around_and_held_open()
    {
        let mut flight = Flight { is_wanted: false, ..Flight::over_a_plain(1000.0) };
        flight.visit(pos2(0.25, 0.25), None);
        assert!(flight.is_wanted, "it is opened for that");
        flight.step(1.0);
        assert!(flight.visited().is_some() && flight.wanted.heading.abs() < 1e-6, "nobody is there yet");
        assert_eq!((flight.begin_visit(), flight.begin_visit()), (Some(pos2(0.25, 0.25)), None));
        assert!((0..20).all(|_| return flight.step(1.0)), "it goes around");
        assert!((flight.wanted.heading - 20.0 * ROUND).abs() < 1e-3);
        let (camera, _) = flight.camera(pos2(0.5, 0.5), 200.0, 0.1).expect("a camera");
        assert!(camera.open_to.is_some_and(|([x, y, _], _)| return (x - 250.0).abs() < 0.1 && (y - 750.0).abs() < 0.1));
        for _ in 0..60
        {
            flight.step(1.0);
        }
        assert!((flight.wanted.heading - std::f32::consts::TAU).abs() < 1e-3 && !flight.step(1.0), "once, and then it rests");
        flight.visit(pos2(0.5, 0.5), Some(40.0));
        assert_eq!(flight.visit_high(), VISIT_HIGH);
        flight.begin_visit();
        // From the street the same place is seen from much closer and near the horizon.
        flight.street(pos2(0.5, 0.5), Some(40.0));
        assert_eq!(flight.visit_high(), STREET_HIGH);
        flight.step(1.0);
        assert_eq!(flight.begin_visit(), Some(pos2(0.5, 0.5)));
        assert!((flight.wanted.tilt - TILT_OF_STREET).abs() < 1e-6 && STREET_HIGH < VISIT_HIGH);
        let (above, _) = flight.camera(pos2(0.5, 0.5), 200.0, 60.0).expect("a camera");
        assert!(above.open_to.is_some_and(|([_, _, height], _)| return (height - 40.0 - CHEST).abs() < 0.1), "it is looked at where it is");
        flight.lean(0.1, 0.0);
        let before = flight.wanted;
        flight.step(1.0);
        assert!(flight.wanted == before && flight.visited().is_some(), "a hand stops it, and the place stays open");
        flight.end_visit();
        assert!(flight.camera(pos2(0.5, 0.5), 200.0, 0.1).expect("a camera").0.open_to.is_none());
    }

    #[test]
    fn along_with_the_player_it_turns_with_them_until_somebody_looks_around()
    {
        let mut flight = Flight::over_a_plain(1000.0);
        flight.wanted.heading = 6.2;
        flight.arrive();
        assert!(flight.go_behind(true) && !flight.go_behind(true), "it begins once");
        flight.turn_along(0.1);
        assert!((flight.wanted.heading - (std::f32::consts::TAU + 0.1)).abs() < 1e-4, "the short way: {}", flight.wanted.heading);
        assert!((flight.wanted.tilt - TILT_BEHIND).abs() < 1e-6);
        flight.wanted.heading = 0.0;
        flight.arrive();
        let ahead = flight.camera(pos2(0.5, 0.5), 200.0, 0.1).expect("a camera").0.target;
        assert!((ahead[0] - 500.0).abs() < 0.1 && (ahead[1] - 560.0).abs() < 0.1, "the player is below the middle: {ahead:?}");
        flight.lean(0.0, 0.1);
        flight.turn_along(0.5);
        assert!((flight.wanted.heading - 0.5).abs() < 1e-4, "leaning does not end it");
        flight.lean(0.4, 0.0);
        flight.turn_along(2.0);
        assert!((flight.wanted.heading - 0.9).abs() < 1e-4, "somebody looks around");
        flight.arrive();
        flight.turn_compass(true);
        flight.turn_along(2.0);
        assert!((flight.wanted.heading - 2.0).abs() < 1e-4, "the compass brings it back behind the player");
        flight.turn_compass(true);
        flight.turn_along(2.0);
        assert!(flight.wanted.heading.abs() < 1e-4, "and then north up");
        flight.go_behind(false);
        flight.turn_compass(false);
        flight.turn_along(1.0);
        assert!(flight.wanted.heading.abs() < 1e-4, "nobody is followed");
    }

    #[test]
    fn the_view_is_as_high_as_the_game_says_the_player_is()
    {
        let mut flight = Flight::over_a_plain(1000.0);
        flight.go_behind(true);
        let mut level = |told: Option<f32>| {
            flight.hear_height(told);
            flight.arrive();
            return flight.camera(pos2(0.5, 0.5), 200.0, 0.1).expect("a camera").0.target[2];
        };
        assert!((level(None) - 10.0).abs() < 0.1, "on the ground, when nothing is said");
        assert!((level(Some(42.0)) - 42.0).abs() < 0.1, "on a bridge that the map does not know");
        assert!((level(None) - 10.0).abs() < 0.1);
    }

    #[test]
    fn a_world_with_gaps_says_so_and_is_read_again()
    {
        let mut flight = Flight::over_a_plain(1000.0);
        assert!(flight.in_words().is_none_or(|words| return !words.contains("missing")));
        flight.world().expect("it is there").is_short.store(true, Ordering::Relaxed);
        assert!(flight.is_ready() && flight.in_words().is_some_and(|words| return words.starts_with("Parts of the world are missing")));
        flight.turn();
        flight.turn();
        assert!(!flight.is_ready(), "it is read once more");
    }

    #[test]
    fn a_world_that_failed_is_tried_again_when_it_is_wanted_again()
    {
        let mut flight = Flight { is_wanted: true, state: State::Failed("torn".to_string()), ..Flight::default() };
        assert_eq!(flight.failure(), Some("torn"));
        flight.turn();
        flight.turn();
        assert!(flight.failure().is_none() && flight.is_wanted);
    }
}
