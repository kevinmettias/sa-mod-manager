//! The map on a phone without the manager's window: one server that follows the
//! save of a game and, where the package says how, the place of the player in
//! the running game. It is what `sa-mod-manager phone` runs, so a PC can play
//! the game with nothing of the manager on its screen.

use std::collections::BTreeMap;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sa_mod_manager_phone_map::content::{Now, Picture, PictureFormat, Player};
use sa_mod_manager_phone_map::PhoneMap;

use super::game_icons::IconSource;
use super::map_picture::MapPicture;
use super::phone_map::png_of;
use super::save_source::{SavePlace, SaveSource};
use super::{MapPanelState, ShownMap};
use crate::capabilities::progress::ManualMarks;
use crate::capabilities::world_map::watcher::SaveWatcher;
use crate::capabilities::world_map::{LiveCounts, LiveProgram};
use crate::game_launch::RunningGame;
use crate::prelude::{AppError, SavePolicyOverrides, log_warn, read_active_profile, resolve_save_policy};
use crate::views::phone_places;

/// The longer side of the picture of the city. A phone can hold no larger one.
const LONGEST: usize = 4096;

/// How often the save and the running game are looked at.
const STEP: Duration = Duration::from_millis(200);

/// How often the save folders are polled for a change.
const WATCH: Duration = Duration::from_millis(500);

/// How soon a save that could not be read is tried again.
const RETRY: Duration = Duration::from_secs(2);

/// How often a running game is looked for when none was found.
const LOOK_FOR_GAME: Duration = Duration::from_secs(3);

/// How often what the running game has counted is looked at.
const COUNT: Duration = Duration::from_secs(1);

/// What the phone map is opened for.
pub struct PhoneMapRequest
{
    /// The folder of the game.
    pub game_root: PathBuf,
    /// The profile whose saves are followed; the active one when none is named.
    pub profile: Option<String>,
    /// One save to follow instead of the newest of the profile.
    pub save: Option<PathBuf>,
    /// The address of this PC that the page answers at.
    pub address: Ipv4Addr,
}

/// Where the player is in the running game, as the phone is told it.
struct LivePlace
{
    world: [f64; 2],
    forward: Option<[f64; 2]>,
    is_inside: bool,
}

/// The phone map without a window, as long as this is kept.
pub struct PhoneMapSession
{
    page: PhoneMap,
    source: SaveSource,
    panel: MapPanelState,
    game_root: PathBuf,
    profile: String,
    save: Option<PathBuf>,
    title: String,
    watcher: Option<SaveWatcher>,
    next_watch: Instant,
    next_retry: Instant,
    is_dirty: bool,
    last_read: Option<Arc<ShownMap>>,
    map: Option<Arc<ShownMap>>,
    picture: Option<Arc<MapPicture>>,
    icons: Option<Arc<IconSource>>,
    numbers: BTreeMap<String, usize>,
    error: Option<String>,
    live: Option<(RunningGame, LiveProgram)>,
    next_game_look: Instant,
    live_place: Option<LivePlace>,
    counts_seen: Option<LiveCounts>,
    counts_applied: Option<LiveCounts>,
    next_count: Instant,
    last_now: Option<Now>,
}

/// The folder the game keeps its saves in, and the saves of its profile.
fn watch_roots(game_root: &Path, profile: &str, save: Option<&Path>) -> Vec<PathBuf>
{
    let policy = resolve_save_policy(game_root, profile, &SavePolicyOverrides::default());
    let mut roots = Vec::new();
    if let Some(root) = policy.save_root.as_ref()
    {
        roots.push(root.clone());
    }
    // The whole save-set folder: switching a set's revision writes only its index.
    let objects = crate::workspace::save_objects_root(game_root);
    roots.push(objects.parent().map_or_else(|| return objects.clone(), Path::to_path_buf));
    if let Some(save) = save
    {
        roots.push(save.to_path_buf());
    }
    roots.sort();
    roots.dedup();
    return roots;
}

/// The name the phone shows for the game.
fn title_of(root: &Path) -> String
{
    let text = root.to_string_lossy();
    let registered = crate::workspace::load_instances()
        .into_iter()
        .find(|instance| return Path::new(&instance.root) == root || instance.root.eq_ignore_ascii_case(&text))
        .map(|instance| return instance.display_name);
    let installed = crate::game::GameContext::resolve(root).install.map(|install| return install.display_name);
    if let Some(name) = registered.or(installed)
    {
        return name;
    }
    return root
        .file_name()
        .map_or_else(|| return "Game".to_string(), |name| return name.to_string_lossy().into_owned());
}

/// The running program of the game that speaks the live map, when one runs.
fn find_live_game(root: &Path, programs: &[LiveProgram]) -> Option<(RunningGame, LiveProgram)>
{
    return RunningGame::all_of(root).into_iter().find_map(|game| {
        let program = programs.iter().find(|program| return program.is_it(&game))?.clone();
        return Some((game, program));
    });
}

/// Where the player is in the running game, else where they saved.
#[allow(clippy::arithmetic_side_effects)]
fn player_for(map: &ShownMap, live_place: Option<&LivePlace>) -> Option<Player>
{
    if let Some(place) = live_place
    {
        let at = map.place_of(place.world)?;
        let turned = place.forward.and_then(|[ahead_x, ahead_y]| {
            let [x, y] = place.world;
            let (here, there) = (map.place_of(place.world)?, map.place_of([x + ahead_x, y + ahead_y])?);
            let way = (there - here) * map.picture_size()?;
            return Some(way.x.atan2(-way.y).to_degrees().rem_euclid(360.0)).filter(|turned| return turned.is_finite());
        });
        return Some(Player { at: at.into(), world: place.world, turned, is_inside: place.is_inside, is_live: true });
    }
    let saved = map.model.players.first()?;
    return Some(Player { at: map.place_of(saved.world)?.into(), world: saved.world, ..Player::default() });
}

/// The icons of the game as PNG files, by their names.
fn icon_pictures(source: Option<Arc<IconSource>>) -> Vec<(String, Vec<u8>)>
{
    let Some(source) = source else
    {
        return Vec::new();
    };
    let pictures = match source.pictures()
    {
        Ok(pictures) => pictures,
        Err(err) =>
        {
            log_warn!("the icons of the map for a phone: {err}");
            return Vec::new();
        }
    };
    return pictures
        .into_iter()
        .filter_map(|(name, image)| match png_of(&image)
        {
            Ok(bytes) => Some((name, bytes)),
            Err(err) =>
            {
                log_warn!("an icon of the map for a phone: {err}");
                None
            }
        })
        .collect();
}

impl PhoneMapSession
{
    /// Open the page at `request.address` and read the save for the first time.
    /// A save that cannot be read yet is kept as the session's error, and tried
    /// again while the page stays open for a phone.
    ///
    /// # Errors
    /// When the game folder is not there, or the page cannot be opened.
    pub fn open(request: PhoneMapRequest) -> Result<Self, AppError>
    {
        let PhoneMapRequest { game_root, profile, save, address } = request;
        if !game_root.is_dir()
        {
            return Err(AppError::Usage(format!("the game folder {} is not there", game_root.display())));
        }
        let profile = profile.unwrap_or_else(|| return read_active_profile(&game_root));
        let page = PhoneMap::open(address).map_err(|err| return AppError::Tool(format!("the phone map could not be opened at {address}: {err}")))?;
        let mut source = SaveSource::default();
        source.open_for(&game_root, &profile);
        if let Some(save) = &save
        {
            source.pick(SavePlace::File(save.clone()));
        }
        let now = Instant::now();
        let title = title_of(&game_root);
        let watcher = SaveWatcher::new(watch_roots(&game_root, &profile, save.as_deref())).ok();
        let mut panel = MapPanelState::default();
        panel.pins.follow(&game_root);
        let mut session = Self {
            page,
            source,
            panel,
            game_root,
            profile,
            save,
            title,
            watcher,
            next_watch: now.checked_add(WATCH).unwrap_or(now),
            next_retry: now,
            is_dirty: true,
            last_read: None,
            map: None,
            picture: None,
            icons: None,
            numbers: BTreeMap::new(),
            error: None,
            live: None,
            next_game_look: now,
            live_place: None,
            counts_seen: None,
            counts_applied: None,
            next_count: now,
            last_now: None,
        };
        session.step();
        return Ok(session);
    }

    /// What is typed into the phone.
    #[must_use]
    pub fn address(&self) -> String
    {
        return self.page.address();
    }

    /// The name of the game that the phone shows.
    #[must_use]
    pub fn title(&self) -> &str
    {
        return &self.title;
    }

    /// How long ago a phone asked for something; nothing before the first time.
    #[must_use]
    pub fn asked_ago(&self) -> Option<Duration>
    {
        return self.page.asked_ago();
    }

    /// Why the save could not be read the last time, when it could not.
    #[must_use]
    pub fn error(&self) -> Option<&str>
    {
        return self.error.as_deref();
    }

    /// Look at the save and the running game, and tell the phone what changed.
    /// Returns whether the map was read again.
    pub fn step(&mut self) -> bool
    {
        let now = Instant::now();
        let mut is_changed = false;
        if now >= self.next_watch
        {
            self.next_watch = now.checked_add(WATCH).unwrap_or(now);
            if let Some(watcher) = &mut self.watcher
            {
                match watcher.poll()
                {
                    Ok(Some(_)) =>
                    {
                        self.source.read_again();
                        self.is_dirty = true;
                    }
                    Ok(None) => {}
                    Err(err) =>
                    {
                        log_warn!("the save folder of the phone map: {err}");
                        self.watcher = None;
                    }
                }
            }
            if self.watcher.is_none()
            {
                self.watcher = SaveWatcher::new(watch_roots(&self.game_root, &self.profile, self.save.as_deref())).ok();
            }
        }
        if self.error.is_some() && now >= self.next_retry
        {
            self.next_retry = now.checked_add(RETRY).unwrap_or(now);
            self.is_dirty = true;
        }
        if std::mem::take(&mut self.is_dirty)
        {
            is_changed |= self.reread(now);
        }
        is_changed |= self.follow_live(now);
        if let Some(map) = self.map.clone()
        {
            self.publish_now(&map);
        }
        return is_changed;
    }

    /// Read the save again, and keep why it could not be read for the next try.
    fn reread(&mut self, now: Instant) -> bool
    {
        match self.read_save()
        {
            Ok(()) =>
            {
                self.error = None;
                return true;
            }
            Err(message) =>
            {
                if self.error.as_deref() != Some(message.as_str())
                {
                    log_warn!("the phone map: {message}");
                }
                self.error = Some(message);
                self.next_retry = now.checked_add(RETRY).unwrap_or(now);
                return false;
            }
        }
    }

    /// Read the save and tell the page its picture, icons, places and player.
    fn read_save(&mut self) -> Result<(), String>
    {
        let request = self.source.request(&self.game_root);
        let marks = ManualMarks::load(&self.game_root).unwrap_or_default();
        let kept = self.last_read.clone();
        let map = ShownMap::read(&request, &marks, kept.as_deref()).map(ShownMap::once_sharp)?;
        let map = Arc::new(map);
        self.publish_map(&map);
        self.last_read = Some(Arc::clone(&map));
        self.map = Some(map);
        self.last_now = None;
        return Ok(());
    }

    /// Tell the phone the picture, the icons and the places of this map.
    fn publish_map(&mut self, map: &Arc<ShownMap>)
    {
        self.follow_picture(map);
        self.follow_icons(map);
        let places = phone_places(&self.panel, map, &self.title, &self.numbers);
        if let Err(err) = self.page.show_places(&places)
        {
            log_warn!("the places of the map for a phone: {err}");
        }
        // A way through what is missing is planned in the manager window.
        if let Err(err) = self.page.show_way(None)
        {
            log_warn!("the way on the map for a phone: {err}");
        }
    }

    fn follow_picture(&mut self, map: &ShownMap)
    {
        let is_same = match (self.picture.as_ref(), map.picture.as_ref())
        {
            (Some(kept), Some(now)) => Arc::ptr_eq(kept, now),
            (None, None) => true,
            _ => false,
        };
        if is_same
        {
            return;
        }
        self.picture.clone_from(&map.picture);
        let Some(picture) = &map.picture else
        {
            return;
        };
        match crate::map_file::picture_in_memory(picture, LONGEST)
        {
            Ok(bytes) => self.page.show_picture(Picture { bytes, format: PictureFormat::Jpeg }),
            Err(err) => log_warn!("the picture of the map for a phone: {err}"),
        }
    }

    fn follow_icons(&mut self, map: &ShownMap)
    {
        let wanted = map.icons.as_ref();
        if self.icons.as_ref() == wanted
        {
            return;
        }
        self.icons = wanted.cloned();
        let icons = icon_pictures(self.icons.clone());
        self.numbers = icons.iter().enumerate().map(|(number, (name, _))| return (name.clone(), number)).collect();
        self.page.show_icons(icons.into_iter().map(|(_, bytes)| return Picture { bytes, format: PictureFormat::Png }).collect());
    }

    /// Follow the running game for the place of the player, where the package
    /// says how to read it. GTA V has no such entry, so its memory is not touched.
    fn follow_live(&mut self, now: Instant) -> bool
    {
        let programs: Vec<LiveProgram> = self.map.as_ref().map_or_else(Vec::new, |map| return map.model.layout.live.clone());
        let mut is_changed = false;
        if programs.is_empty()
        {
            self.live = None;
            self.live_place = None;
            self.counts_seen = None;
            if self.counts_applied.take().is_some()
            {
                self.source.count_along(None);
                is_changed |= self.reread(now);
            }
            return is_changed;
        }
        let is_cached_ok = self.live.as_ref().is_some_and(|(game, program)| return program.is_it(game));
        if !is_cached_ok
        {
            self.live = None;
        }
        if self.live.is_none() && now >= self.next_game_look
        {
            self.next_game_look = now.checked_add(LOOK_FOR_GAME).unwrap_or(now);
            self.live = find_live_game(&self.game_root, &programs);
        }
        let is_game_gone = self.live.as_ref().is_some_and(|(game, program)| return !program.is_it(game));
        let player = self
            .live
            .as_ref()
            .filter(|_| return !is_game_gone)
            .and_then(|(game, program)| return program.player(game));
        if is_game_gone
        {
            self.live = None;
            self.live_place = None;
        }
        if let Some(player) = player
        {
            if player.is_outdoors
            {
                self.live_place = Some(LivePlace { world: player.world, forward: player.forward, is_inside: false });
            }
            else if let Some(place) = &mut self.live_place
            {
                (place.is_inside, place.forward) = (true, None);
            }
        }
        if now >= self.next_count
        {
            self.next_count = now.checked_add(COUNT).unwrap_or(now);
            let counts = self
                .live
                .as_ref()
                .filter(|_| return !is_game_gone)
                .and_then(|(game, program)| return program.counts(game));
            if let Some(counts) = counts
            {
                let is_settled = self.counts_seen.as_ref() == Some(&counts);
                self.counts_seen = Some(counts.clone());
                if is_settled && self.counts_applied.as_ref() != Some(&counts)
                {
                    self.counts_applied = Some(counts.clone());
                    self.source.count_along(Some(Arc::new(counts)));
                    is_changed |= self.reread(now);
                }
            }
            else
            {
                self.counts_seen = None;
                if self.live.is_none() && self.counts_applied.take().is_some()
                {
                    self.source.count_along(None);
                    is_changed |= self.reread(now);
                }
            }
        }
        return is_changed;
    }

    fn publish_now(&mut self, map: &ShownMap)
    {
        let now = Now { player: player_for(map, self.live_place.as_ref()), unsaved: map.model.beside_save.map_or(0, |beside| return beside.not_saved) };
        if self.last_now.as_ref() == Some(&now)
        {
            return;
        }
        self.page.show_now(now.clone());
        self.last_now = Some(now);
    }
}

/// How long to wait between two looks at a running game and its save.
pub const PHONE_MAP_STEP: Duration = STEP;

#[cfg(test)]
mod tests
{
    use super::*;
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpStream};

    fn fixture_save() -> PathBuf
    {
        return crate::test_support::repository_root().join("packages/gta-sa/fixtures/progress_fixture.b");
    }

    fn place_and_front(address: &str) -> (SocketAddr, String)
    {
        let (place, key) = address.strip_prefix("http://").expect("an address").split_once('/').expect("a key");
        return (place.parse().expect("a place"), format!("/{key}"));
    }

    fn get(place: SocketAddr, path: &str) -> (String, Vec<u8>)
    {
        let mut line = TcpStream::connect_timeout(&place, Duration::from_secs(5)).expect("somebody answers");
        line.set_read_timeout(Some(Duration::from_secs(5))).expect("a time limit");
        write!(line, "GET {path} HTTP/1.1\r\nHost: map\r\n\r\n").expect("a request");
        let mut head = Vec::new();
        let mut byte = [0_u8; 1];
        while !head.ends_with(b"\r\n\r\n") && line.read(&mut byte).unwrap_or(0) == 1
        {
            head.push(byte[0]);
        }
        let head = String::from_utf8(head).expect("a head is text");
        let length = head
            .lines()
            .find_map(|line| return line.strip_prefix("Content-Length: "))
            .map_or(0, |length| return length.parse().expect("a length"));
        let mut body = vec![0_u8; length];
        line.read_exact(&mut body).expect("the whole answer");
        return (head, body);
    }

    #[test]
    fn the_phone_map_runs_without_a_window_and_tells_a_phone_the_save()
    {
        let game_root = crate::test_support::test_fixture_root("phone-headless");
        std::fs::create_dir_all(&game_root).expect("create the game folder");
        let save = fixture_save();
        let session = PhoneMapSession::open(PhoneMapRequest {
            game_root: game_root.clone(),
            profile: None,
            save: Some(save),
            address: Ipv4Addr::LOCALHOST,
        })
        .expect("the phone map opens");
        assert_eq!(session.error(), None);
        let (place, front) = place_and_front(&session.address());
        let (head, places) = get(place, &format!("{front}places.json"));
        assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
        let places: serde_json::Value = serde_json::from_slice(&places).expect("JSON");
        // The fixture game folder has no map picture, so the marks have no
        // place on it; the kinds of the checklist are still told.
        assert!(places.get("marks").is_some_and(serde_json::Value::is_array), "{places}");
        assert!(places.get("kinds").and_then(serde_json::Value::as_array).is_some_and(|kinds| return !kinds.is_empty()), "{places}");
        let (head, _) = get(place, &format!("{front}now.json"));
        assert!(head.starts_with("HTTP/1.1 200 OK"), "{head}");
        let (head, _) = get(place, &format!("{front}way.json"));
        assert!(head.starts_with("HTTP/1.1 200 OK"), "no planned way is still a way: {head}");
        assert!(session.asked_ago().is_some());
        std::fs::remove_dir_all(&game_root).expect("remove the game folder");
    }

    #[test]
    fn a_save_that_is_not_there_is_an_error_and_tried_again()
    {
        let game_root = crate::test_support::test_fixture_root("phone-no-save");
        std::fs::create_dir_all(&game_root).expect("create the game folder");
        let mut session = PhoneMapSession::open(PhoneMapRequest {
            game_root: game_root.clone(),
            profile: None,
            save: Some(game_root.join("missing.b")),
            address: Ipv4Addr::LOCALHOST,
        })
        .expect("the page still opens");
        assert!(session.error().is_some(), "a save that is not there is told");
        assert!(!session.step(), "nothing changed yet");
        assert!(PhoneMapSession::open(PhoneMapRequest {
            game_root: game_root.join("gone"),
            profile: None,
            save: None,
            address: Ipv4Addr::LOCALHOST,
        })
        .is_err());
        std::fs::remove_dir_all(&game_root).expect("remove the game folder");
    }

    #[test]
    fn the_phone_shows_the_saved_player_and_the_running_one_over_it()
    {
        let mut map = crate::window::sample_map();
        let saved = crate::capabilities::world_map::PlayerPlace {
            name: None,
            world: [0.0, 0.0],
            area: None,
            is_start: false,
            is_home: false,
            is_played: true,
            is_live: false,
        };
        assert_eq!(player_for(&map, None), None, "no player yet");
        map.model.players = vec![saved];
        let from_save = player_for(&map, None).expect("where the save has the player");
        let close = |one: f64, other: f64| return (one - other).abs() < 1.0e-6;
        let [saved_x, saved_y] = from_save.world;
        assert!(!from_save.is_live && close(saved_x, 0.0) && close(saved_y, 0.0));
        let [x, y] = from_save.at;
        assert!((x - 0.5).abs() < 1.0e-6 && (y - 0.5).abs() < 1.0e-6);
        let live = LivePlace { world: [50.0, 0.0], forward: Some([0.0, 1.0]), is_inside: false };
        let from_game = player_for(&map, Some(&live)).expect("where the running game has the player");
        let [game_x, game_y] = from_game.world;
        assert!(from_game.is_live && close(game_x, 50.0) && close(game_y, 0.0));
        assert!(from_game.turned.is_some_and(|turned| return turned.is_finite() && (0.0..360.0).contains(&turned)), "{:?}", from_game.turned);
        let inside = LivePlace { world: [50.0, 0.0], forward: None, is_inside: true };
        let in_a_house = player_for(&map, Some(&inside)).expect("the door");
        assert!(in_a_house.is_inside && in_a_house.turned.is_none());
    }

    #[test]
    fn a_changed_save_is_read_again_by_itself()
    {
        let game_root = crate::test_support::test_fixture_root("phone-watch");
        std::fs::create_dir_all(&game_root).expect("create the game folder");
        let save = game_root.join("slot.b");
        std::fs::copy(fixture_save(), &save).expect("copy the fixture save");
        let mut session = PhoneMapSession::open(PhoneMapRequest {
            game_root: game_root.clone(),
            profile: None,
            save: Some(save.clone()),
            address: Ipv4Addr::LOCALHOST,
        })
        .expect("the phone map opens");
        assert_eq!(session.error(), None);
        // The same bytes written again make a new file signature, which the
        // watcher sees and the page reads again.
        std::thread::sleep(Duration::from_millis(50));
        std::fs::write(&save, std::fs::read(&save).expect("read the save")).expect("write the save again");
        let until = Instant::now() + Duration::from_secs(6);
        let mut is_read_again = false;
        while Instant::now() < until && !is_read_again
        {
            is_read_again = session.step();
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(is_read_again, "the save watcher reads the save again");
        std::fs::remove_dir_all(&game_root).expect("remove the game folder");
    }
}
