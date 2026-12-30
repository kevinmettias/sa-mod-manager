//! Where the player is while the game runs. A thread of its own looks into the running
//! game several times a second for as long as the map is on the screen, and only reads.
//! The mark goes from one place to the next without a jump, and the map can go along.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use eframe::egui;
use super::{MARKER_ZOOM, MapPanelState, ShownMap};
use super::super::completion_panel::from_where;
use super::super::graphics_memory::is_covered;
use super::super::map_camera::MapCamera;
use crate::capabilities::world_map::{LiveCounts, LivePlayer, LiveProgram};
use crate::game_launch::RunningGame;

/// How often the game is asked, and how often a game is looked for that was not found.
const LOOK: Duration = Duration::from_millis(100);
const LOOK_FOR_GAME: Duration = Duration::from_secs(3);

/// The thread ends when no map was drawn for so long. A window in which nothing moves
/// is drawn every few seconds.
const LEFT_ALONE: Duration = Duration::from_secs(10);

/// The time between two pictures while the player moves, and when the game lies over the
/// window: nobody sees them then, but a route still has to go on.
const FRAME: Duration = Duration::from_millis(33);
const FRAME_BEHIND: Duration = Duration::from_secs(1);

/// How often it is asked what it has counted.
const COUNT: Duration = Duration::from_secs(1);

/// How fast the mark goes to where the player was seen last: the larger, the sooner.
const FOLLOW_SPEED: f64 = 9.0;

/// From this many units on nobody walked or drove there: another save was loaded, or a
/// taxi was taken.
const JUMP: f64 = 150.0;

/// The lists count from a new place when the player is so far from the one before.
const NEW_PLACE: f64 = 40.0;

/// What the thread saw last, and until when it is wanted.
struct Watched
{
    until: Instant,
    player: Option<LivePlayer>,
    counts: Option<Arc<LiveCounts>>,
    /// The least way that can be seen on the screen, in units of the world.
    least: f64,
    /// The time until the next picture of something new.
    pause: Duration,
    is_over: bool,
}

/// Where the mark is drawn now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LiveMark
{
    pub(crate) world: [f64; 2],
    pub(crate) height: Option<f64>,
    pub(crate) forward: Option<[f64; 2]>,
    /// In a house, whose place on the map is that of its door.
    pub(crate) is_inside: bool,
}

#[derive(Default)]
pub(crate) struct LiveState
{
    watched: Option<Arc<Mutex<Watched>>>,
    seen: Option<LivePlayer>,
    counts: Option<Arc<LiveCounts>>,
    mark: Option<LiveMark>,
    /// The place the lists count from.
    stand: Option<[f64; 2]>,
    drawn: Option<Instant>,
    /// The map goes along with the player.
    pub(crate) is_followed: bool,
    /// What the map showed when it began to go along.
    began_at: Option<MapCamera>,
    /// A picture of the window shows this place, whatever runs.
    pub(super) posed: Option<LivePlayer>,
    /// Somebody looks at the map elsewhere, also when nothing of the window can be seen.
    pub(crate) is_looked_at_elsewhere: bool,
}

fn way([from_x, from_y]: [f64; 2], [to_x, to_y]: [f64; 2]) -> f64
{
    return (to_x - from_x).hypot(to_y - from_y);
}

/// The program of the game that runs, with what the package knows of this version.
fn find_game(root: &Path, programs: &[LiveProgram]) -> Option<(RunningGame, LiveProgram)>
{
    return RunningGame::all_of(root).into_iter().find_map(|game| {
        let program = programs.iter().find(|program| return program.is_it(&game))?;
        return Some((game, program.clone()));
    });
}

/// What a game has counted, looked at now and then.
#[derive(Default)]
struct Counting
{
    looked: Option<Instant>,
    last: Option<LiveCounts>,
}

impl Counting
{
    /// What it has counted, once it says the same twice: while it loads a save it has a part
    /// of that. Nothing where it is not time yet or nothing is known.
    fn look(&mut self, count: impl FnOnce() -> Option<LiveCounts>) -> Option<LiveCounts>
    {
        if self.looked.is_some_and(|looked| return looked.elapsed() < COUNT)
        {
            return None;
        }
        self.looked = Some(Instant::now());
        let now = count();
        let is_settled = now.is_some() && now == self.last;
        self.last.clone_from(&now);
        return now.filter(|_| return is_settled);
    }
}

/// Look into the game until nobody wants to know any more.
fn watch(watched: &Mutex<Watched>, root: &Path, programs: &[LiveProgram], context: &egui::Context)
{
    let mut game = None;
    let mut counting = Counting::default();
    loop
    {
        if game.is_none()
        {
            game = find_game(root, programs);
        }
        let counts = game.as_ref().and_then(|(game, program)| return counting.look(|| return program.counts(game)));
        let player = game.as_ref().and_then(|(game, program)| return program.player(game));
        // A game that was closed can no longer be read.
        if player.is_none() && game.as_ref().is_some_and(|(game, program)| return !program.is_it(game))
        {
            game = None;
        }
        let pause = {
            let mut watched = watched.lock().unwrap_or_else(PoisonError::into_inner);
            if Instant::now() > watched.until
            {
                watched.is_over = true;
                return;
            }
            if is_other(watched.player, player, watched.least)
            {
                watched.player = player;
                context.request_repaint_after(watched.pause);
            }
            if counts.is_some() && watched.counts.as_deref() != counts.as_ref()
            {
                watched.counts = counts.map(Arc::new);
                context.request_repaint_after(watched.pause);
            }
            watched.pause
        };
        // While the game lies over the window, the game is asked no more often than the
        // window is drawn: less reading of its memory while somebody plays.
        std::thread::sleep(if game.is_some() { pause.max(LOOK) } else { LOOK_FOR_GAME });
    }
}

/// Whether the picture would show a difference.
fn is_other(before: Option<LivePlayer>, now: Option<LivePlayer>, least: f64) -> bool
{
    let (Some(before), Some(now)) = (before, now) else
    {
        return before.is_some() != now.is_some();
    };
    let is_turned = match (before.forward, now.forward)
    {
        (Some(before), Some(now)) => way(before, now) > 0.03,
        (before, now) => before.is_some() != now.is_some(),
    };
    return is_turned || before.is_outdoors != now.is_outdoors || way(before.world, now.world) >= least;
}

impl LiveState
{
    /// Take what was seen of the game since, and see that somebody looks. `root` is that of
    /// a game that runs.
    fn follow(&mut self, context: &egui::Context, root: Option<&Path>, programs: &[LiveProgram])
    {
        self.seen = match (self.posed, root.filter(|_| return !programs.is_empty()))
        {
            (Some(posed), _) => Some(posed),
            (None, Some(root)) => self.look(context, root, programs),
            (None, None) =>
            {
                self.end();
                return;
            }
        };
        let seconds = self.drawn.replace(Instant::now()).map_or(0.0, |drawn| return drawn.elapsed().as_secs_f64());
        let seconds = if context.style().animation_time <= 0.0 { f64::INFINITY } else { seconds };
        let is_covered = is_covered(context);
        if let Some(watched) = &self.watched
        {
            watched.lock().unwrap_or_else(PoisonError::into_inner).pause = if is_covered { FRAME_BEHIND } else { Duration::ZERO };
        }
        if self.go_on(seconds)
        {
            context.request_repaint_after(if is_covered { FRAME_BEHIND } else { FRAME });
        }
    }

    fn look(&mut self, context: &egui::Context, root: &Path, programs: &[LiveProgram]) -> Option<LivePlayer>
    {
        if let Some(watched) = &self.watched
        {
            let mut watched = watched.lock().unwrap_or_else(PoisonError::into_inner);
            if !watched.is_over
            {
                watched.until = Instant::now().checked_add(LEFT_ALONE).unwrap_or(watched.until);
                self.counts.clone_from(&watched.counts);
                return watched.player;
            }
        }
        let until = Instant::now().checked_add(LEFT_ALONE)?;
        let watched = Arc::new(Mutex::new(Watched { until, player: None, counts: None, least: 1.0, pause: Duration::ZERO, is_over: false }));
        self.watched = Some(Arc::clone(&watched));
        let (root, programs, context) = (root.to_path_buf(), programs.to_vec(), context.clone());
        std::thread::spawn(move || watch(&watched, &root, &programs, &context));
        return self.seen;
    }

    /// The game was closed, or nobody wants to see the player.
    pub(super) fn end(&mut self)
    {
        if let Some(watched) = self.watched.take()
        {
            watched.lock().unwrap_or_else(PoisonError::into_inner).until = Instant::now();
        }
        *self = Self { is_looked_at_elsewhere: self.is_looked_at_elsewhere, ..Self::default() };
    }

    /// The player who was only made up is gone.
    pub(super) fn stand_nowhere(&mut self)
    {
        (self.posed, self.seen, self.mark, self.stand) = (None, None, None, None);
        (self.is_followed, self.began_at) = (false, None);
    }

    /// Bring the mark nearer to where the player was seen. Returns whether it is still
    /// on the way.
    fn go_on(&mut self, seconds: f64) -> bool
    {
        let Some(seen) = self.seen else
        {
            // It is loading. The mark waits where it is.
            return false;
        };
        if !seen.is_outdoors
        {
            // Inside of a house the numbers are of another place. The door stays marked.
            if let Some(mark) = &mut self.mark
            {
                (mark.is_inside, mark.forward) = (true, None);
            }
            return false;
        }
        let wanted = LiveMark { world: seen.world, height: seen.height, forward: seen.forward, is_inside: false };
        let Some(mark) = self.mark.filter(|mark| return !mark.is_inside && way(mark.world, seen.world) < JUMP) else
        {
            self.mark = Some(wanted);
            return false;
        };
        let part = 1.0 - (-FOLLOW_SPEED * seconds).exp();
        let nearer = |[from_x, from_y]: [f64; 2], [to_x, to_y]: [f64; 2]| {
            return [from_x + (to_x - from_x) * part, from_y + (to_y - from_y) * part];
        };
        let next = LiveMark {
            world: nearer(mark.world, wanted.world),
            height: mark.height.zip(wanted.height).map(|(from, to)| return from + (to - from) * part).or(wanted.height),
            forward: mark.forward.zip(wanted.forward).map(|(from, to)| return nearer(from, to)).or(wanted.forward),
            is_inside: false,
        };
        let turn = next.forward.zip(wanted.forward).map_or(0.0, |(next, wanted)| return way(next, wanted));
        let has_arrived = way(next.world, wanted.world) < 0.1 && turn < 0.01;
        self.mark = Some(if has_arrived { wanted } else { next });
        return !has_arrived;
    }

    /// The place the lists count from: a new one when the player has gone far enough.
    fn stand(&mut self) -> Option<[f64; 2]>
    {
        let world = self.mark?.world;
        if self.stand.is_none_or(|stand| return way(stand, world) >= NEW_PLACE)
        {
            self.stand = Some(world);
        }
        return self.stand;
    }

    /// What the running game has counted by now, once it was asked.
    pub(crate) fn counts(&self) -> Option<Arc<LiveCounts>>
    {
        return self.counts.clone();
    }

    pub(crate) fn mark(&self) -> Option<LiveMark>
    {
        return self.mark;
    }

    /// The view to open the map with another time: one that goes along with the player
    /// is another one every second, and that is nothing to write down.
    pub(crate) fn view_to_keep(&self, camera: MapCamera) -> MapCamera
    {
        return self.began_at.filter(|_| return self.is_followed).unwrap_or(camera);
    }

    /// A smaller way than this many units is less than a point of the screen.
    pub(crate) fn see_no_less_than(&self, units: f64)
    {
        if let Some(watched) = &self.watched
        {
            watched.lock().unwrap_or_else(PoisonError::into_inner).least = units;
        }
    }
}

impl ShownMap
{
    /// Put the player at this place of the running game, or where the save has them. It is
    /// done in place on a map that nobody else holds, so the markers and the layout are not
    /// copied every time the player has moved a little.
    fn set_player_at(&mut self, live: Option<[f64; 2]>)
    {
        let saved = self.saved_players.take().unwrap_or_else(|| return std::mem::take(&mut self.model.players));
        match live
        {
            Some(world) =>
            {
                let player = self.model.live_player(world);
                self.model.players = vec![player];
                self.saved_players = Some(saved);
            }
            None => self.model.players = saved,
        }
        self.identity = super::next_identity();
    }

    /// What distances count from, in words.
    pub(crate) fn from_where(&self) -> &'static str
    {
        return from_where(&self.model.players);
    }
}

impl MapPanelState
{
    /// Go along with the player of the running game. `root` is the folder of a game that
    /// runs, and nothing when none does.
    pub(in crate::window) fn follow_player(&mut self, context: &egui::Context, root: Option<&Path>)
    {
        let Some(mut map) = self.map.take() else
        {
            return;
        };
        let is_minimized = context.input(|input| return input.viewport().minimized == Some(true));
        let is_looked_at = self.live.is_looked_at_elsewhere || (!self.live_hidden && !is_minimized);
        let root = root.filter(|_| return is_looked_at);
        self.go_on_riding(context, &map);
        let before = self.live.mark().and_then(|mark| return map.place_of(mark.world));
        self.live.follow(context, root, &map.model.layout.live);
        // Somebody who only shows a way is no place that lists count from, but for its beginning.
        let stand = self.shown_way.as_ref().map_or_else(|| return self.live.stand(), |way| return way.ride.start());
        let stands = map.model.players.first().filter(|player| return player.is_live).map(|player| return player.world);
        if stands != stand
        {
            // The last read kept for the next reload holds the same map; let it go for a
            // moment so the map is held once and changes where it is.
            if self.last_read.as_ref().is_some_and(|last| return Arc::ptr_eq(last, &map))
            {
                self.last_read = None;
            }
            if let Some(shown) = Arc::get_mut(&mut map)
            {
                shown.set_player_at(stand);
            }
            else
            {
                let mut shown = (*map).clone();
                shown.set_player_at(stand);
                map = Arc::new(shown);
            }
        }
        self.lead_on(&map);
        // Whoever looks at something else no longer goes along. Closer or farther is no other place.
        if self.camera.take_sent()
        {
            self.live.is_followed = false;
        }
        let now = self.live.mark().and_then(|mark| return map.place_of(mark.world));
        // A planned route and the card of its stop move the map first.
        if self.follow_wanted && now.is_some() && !self.route_wanted && !self.card_opened
        {
            self.follow_wanted = false;
            self.go_along(&map, true);
        }
        if let (true, Some(before), Some(now)) = (self.live.is_followed, before, now)
        {
            self.glide.carry(&mut self.camera, egui::vec2(now.x - before.x, now.y - before.y));
        }
        self.map = Some(map);
    }

    /// Let a planned route lead on from where the player is. A card that shows its stop
    /// goes on with it, and the map stays where it is. In a house the way waits at the door.
    fn lead_on(&mut self, map: &ShownMap)
    {
        let mark = self.live.mark();
        let Some(route) = self.route.as_mut().filter(|_| return !mark.is_some_and(|mark| return mark.is_inside)) else
        {
            return;
        };
        let was_shown = route.next_stop().is_some_and(|stop| {
            return self.selected.as_ref().is_some_and(|selected| return stop.missing.contains(selected));
        });
        if route.lead_from(&map.model, mark.map(|mark| return mark.world)) && was_shown
        {
            self.selected = route.next_stop().and_then(|stop| return stop.missing.first().cloned());
        }
    }

    /// Begin or stop to go along with the player.
    pub(crate) fn go_along(&mut self, map: &ShownMap, is_wanted: bool)
    {
        let place = self.live.mark().and_then(|mark| return map.place_of(mark.world));
        self.live.is_followed = is_wanted && place.is_some();
        if let Some(place) = place.filter(|_| return is_wanted)
        {
            // A card would cover much of the way ahead. A click on a mark still opens one.
            self.selected = None;
            self.pins.selected = None;
            self.notice = None;
            self.camera.look_at(place, MARKER_ZOOM);
            self.camera.take_sent();
            self.live.began_at = Some(self.camera);
        }
    }

    /// Show the player at this place, as in a running game.
    pub(crate) fn pose_player(&mut self, world: [f64; 2], forward: Option<[f64; 2]>)
    {
        self.live.posed = Some(LivePlayer { world, height: None, forward, is_outdoors: true });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::tests::sample_map;

    fn seen(world: [f64; 2]) -> Option<LivePlayer>
    {
        return Some(LivePlayer { world, height: Some(world[0] * 2.0), forward: Some([1.0, 0.0]), is_outdoors: true });
    }

    #[test]
    fn the_mark_glides_to_a_near_place_and_jumps_to_a_far_one()
    {
        let mut live = LiveState { seen: seen([0.0, 0.0]), ..LiveState::default() };
        assert!(!live.go_on(0.03));
        live.seen = seen([10.0, 0.0]);
        assert!(live.go_on(0.03), "it is on the way");
        let [x, _] = live.mark().expect("a mark").world;
        assert!(x > 1.0 && x < 5.0, "{x}");
        assert!(live.mark().and_then(|mark| return mark.height).is_some_and(|height| return (height - x * 2.0).abs() < 1e-9), "it goes up with the player");
        for _ in 0..60
        {
            live.go_on(0.03);
        }
        assert_eq!(live.mark().map(|mark| return mark.world), Some([10.0, 0.0]));
        live.seen = seen([900.0, 0.0]);
        assert!(!live.go_on(0.03));
        assert_eq!(live.mark().map(|mark| return mark.world), Some([900.0, 0.0]));
    }

    #[test]
    fn inside_of_a_house_the_mark_stays_at_the_door()
    {
        let mut live = LiveState { seen: seen([5.0, 5.0]), ..LiveState::default() };
        live.go_on(0.03);
        live.seen = Some(LivePlayer { world: [4000.0, -900.0], height: Some(1000.0), forward: None, is_outdoors: false });
        live.go_on(0.03);
        assert_eq!(live.mark(), Some(LiveMark { world: [5.0, 5.0], height: Some(10.0), forward: None, is_inside: true }));
        live.seen = None;
        live.go_on(0.03);
        assert!(live.mark().is_some(), "nor does a loading screen take it away");
        live.seen = seen([6.0, 5.0]);
        live.go_on(0.03);
        assert_eq!(live.mark().map(|mark| return (mark.world, mark.is_inside)), Some(([6.0, 5.0], false)));
    }

    #[test]
    fn lists_count_from_the_player_and_from_the_save_when_the_game_ends()
    {
        let context = egui::Context::default();
        let mut panel = MapPanelState::default();
        let mut map = sample_map();
        map.model.players = vec![map.model.live_player([-40.0, -40.0])];
        map.model.players.iter_mut().for_each(|player| player.is_live = false);
        panel.show(Ok(map));
        let from = |panel: &MapPanelState| {
            let map = panel.map.as_ref().expect("the map is shown");
            return (map.from_where(), map.model.players.first().map(|player| return player.world));
        };
        assert_eq!(from(&panel), ("where you saved", Some([-40.0, -40.0])));
        panel.pose_player([10.0, 10.0], None);
        let root = Path::new("X:/game");
        panel.follow_player(&context, Some(root));
        assert_eq!(from(&panel), ("where you are", Some([10.0, 10.0])));
        panel.pose_player([15.0, 10.0], None);
        panel.follow_player(&context, Some(root));
        assert_eq!(from(&panel).1, Some([10.0, 10.0]), "a few steps change no list");
        panel.live.posed = None;
        panel.follow_player(&context, None);
        assert_eq!(from(&panel), ("where you saved", Some([-40.0, -40.0])));
        assert!(panel.live.mark().is_none());
    }

    #[test]
    fn the_map_goes_along_until_that_is_stopped()
    {
        let context = egui::Context::default();
        let mut panel = MapPanelState::default();
        panel.show(Ok(sample_map()));
        let root = Path::new("X:/game");
        panel.pose_player([0.0, 0.0], None);
        panel.follow_player(&context, Some(root));
        let map = panel.map.clone().expect("the map is shown");
        panel.go_along(&map, true);
        let before = panel.camera.center;
        panel.pose_player([20.0, 0.0], None);
        std::thread::sleep(Duration::from_millis(20));
        panel.follow_player(&context, Some(root));
        let after = panel.camera.center;
        assert!(after.x > before.x && (after.y - before.y).abs() < 1.0e-5, "{before:?} {after:?}");
        assert_eq!(panel.live.view_to_keep(panel.camera).center, before, "the way is not written down");
        panel.go_along(&map, false);
        std::thread::sleep(Duration::from_millis(20));
        panel.follow_player(&context, Some(root));
        assert_eq!(panel.camera.center, after);
        assert_eq!(panel.live.view_to_keep(panel.camera).center, after);
    }

    #[test]
    fn moving_the_player_changes_a_solely_held_map_in_place()
    {
        let context = egui::Context::default();
        let mut panel = MapPanelState::default();
        panel.show(Ok(sample_map()));
        let root = Path::new("X:/game");
        panel.pose_player([0.0, 0.0], None);
        panel.follow_player(&context, Some(root));
        // As after a load, the map kept for the next read holds the same map.
        panel.last_read = panel.map.clone();
        let before = Arc::as_ptr(panel.map.as_ref().expect("the map"));
        panel.pose_player([300.0, 0.0], None);
        panel.follow_player(&context, Some(root));
        let after = Arc::as_ptr(panel.map.as_ref().expect("the map"));
        assert_eq!(before, after, "the map is changed where it is, not copied");
        assert!(panel.last_read.is_none(), "the old read lets go of the map while it changes");
    }

    #[test]
    fn whoever_looks_at_something_else_no_longer_goes_along()
    {
        let context = egui::Context::default();
        let (canvas, picture) = (egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0)), egui::vec2(100.0, 100.0));
        let mut panel = MapPanelState::default();
        panel.show(Ok(sample_map()));
        let root = Path::new("X:/game");
        panel.pose_player([0.0, 0.0], None);
        panel.follow_player(&context, Some(root));
        let map = panel.map.clone().expect("the map is shown");
        let mut goes_along_after = |act: &dyn Fn(&mut MapPanelState)| {
            panel.go_along(&map, true);
            panel.follow_player(&context, Some(root));
            assert!(panel.live.is_followed, "nothing was done yet");
            act(&mut panel);
            panel.follow_player(&context, Some(root));
            return panel.live.is_followed;
        };
        assert!(goes_along_after(&|panel| panel.camera.zoom_about(canvas, picture, canvas.center(), 1.4)));
        assert!(!goes_along_after(&|panel| panel.camera.look_at(egui::pos2(0.1, 0.1), 2.0)));
        assert!(!goes_along_after(&|panel| panel.camera.drag(canvas, picture, egui::vec2(9.0, 0.0))));
        assert!(!goes_along_after(&MapPanelState::go_home));
        assert!(goes_along_after(&|panel| panel.plan_route(&map, [0.0, 0.0])), "a route begins at the player");
        assert!(panel.route.is_some() && panel.selected.is_none(), "and no card covers the way");
    }

    #[test]
    fn the_player_of_one_game_is_not_on_the_map_of_the_next()
    {
        let context = egui::Context::default();
        let mut panel = MapPanelState::default();
        panel.show(Ok(sample_map()));
        panel.pose_player([10.0, 10.0], None);
        panel.follow_player(&context, Some(Path::new("X:/game")));
        assert!(panel.live.mark().is_some());
        panel.close_game();
        assert!(panel.live.mark().is_none() && !panel.live.is_followed);
    }

    #[test]
    fn a_card_goes_on_with_the_route_and_the_map_stays()
    {
        let context = egui::Context::default();
        context.style_mut(|style| style.animation_time = 0.0);
        let mut map = sample_map();
        for marker in &mut map.model.markers
        {
            marker.state = crate::capabilities::world_map::MarkerState::Missing;
        }
        let mut panel = MapPanelState::default();
        panel.show(Ok(map));
        let map = panel.map.clone().expect("the map is shown");
        panel.plan_route(&map, [0.0, 0.0]);
        let next = |panel: &MapPanelState| return panel.route.as_ref().and_then(|route| return route.next_stop().cloned()).expect("a stop");
        let (first, camera) = (next(&panel), panel.camera.center);
        let [x, y] = first.world;
        let go_to = |panel: &mut MapPanelState, world: [f64; 2]| {
            panel.pose_player(world, None);
            panel.follow_player(&context, Some(Path::new("X:/game")));
        };
        go_to(&mut panel, [x, y]);
        assert_eq!(next(&panel), first);
        go_to(&mut panel, [x + 70.0, y]);
        let second = next(&panel);
        assert_ne!(second, first);
        assert_eq!(panel.selected.as_ref(), second.missing.first());
        assert_eq!(panel.camera.center, camera);
        panel.selected = None;
        go_to(&mut panel, second.world);
        go_to(&mut panel, [x + 70.0, y + 70.0]);
        assert_eq!(panel.selected, None, "a card that was closed stays closed");
    }

    #[test]
    fn only_what_can_be_seen_is_another_place()
    {
        let turned = Some(LivePlayer { world: [0.0, 0.0], height: None, forward: Some([0.0, 1.0]), is_outdoors: true });
        assert!(!is_other(seen([0.0, 0.0]), seen([3.0, 0.0]), 6.0));
        assert!(is_other(seen([0.0, 0.0]), seen([7.0, 0.0]), 6.0));
        assert!(is_other(seen([0.0, 0.0]), turned, 6.0));
        assert!(is_other(None, turned, 6.0) && !is_other(None, None, 6.0));
    }
}
