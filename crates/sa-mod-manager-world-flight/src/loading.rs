//! Reading the world out of the game's files, a set of things after the other: those that are
//! seen from afar first, so that all of the world is there soon, and then what stands around
//! the place that is looked at. When that is more than fits, what is farthest away goes.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use sa_mod_manager_world_scene::{Model, PackedTexture, PixelForm, Placed, Shape, World};

use crate::heights::Heights;
use crate::packed::Packed;
use crate::mesh::{Cover, Mesh, Skin, at, cover_of, places_of};
use crate::plan::{Body, Plan, Set};
use crate::shelf_of_pages::{Page, ShelfOfPages, Slot};
use crate::textures::Prepared;

/// So many things wait at most until the graphics card has taken them.
const WAITING: usize = 96;
/// So many bodies are read at a time.
const AT_A_TIME: usize = 48;
/// The shapes of the things that come and go take at most so much.
const MOST_BYTES: usize = 1150 * 1024 * 1024;
/// Something goes only for what is nearer by this part of its distance and by so many metres,
/// or the two would take turns.
const NEARER: (f32, f32) = (0.8, 60.0);
/// What reaches beyond the ball around its model by this factor and so many metres does not
/// belong to it.
const BEYOND: (f32, f32) = (1.25, 1.0);
/// A reader without work looks again after this long.
const REST: Duration = Duration::from_millis(250);

/// Reads parts of the world.
pub trait WorldParts: Send + Sync
{
    /// Shapes come back in the order of their names, and as many of the first ones as can be
    /// read at once. Triangles that are smaller than `least` can be left out.
    ///
    /// # Errors
    /// When the files of the game cannot be read.
    fn shapes(&self, names: &[&str], least: f32) -> Result<Vec<Shape>, String>;

    /// The textures of all of these places, in their order.
    ///
    /// # Errors
    /// When the files of the game cannot be read.
    fn textures(&self, places: &[&str]) -> Result<Vec<Vec<PackedTexture>>, String>;
}

/// Something the graphics card can take, or is to let go.
pub(crate) enum Ready
{
    Texture { slot: Slot, page: Page, texture: Prepared },
    /// They come and go together.
    Bodies(Packed),
    Gone(Vec<u32>),
}

/// How far the reading is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress
{
    /// So much of what is seen from afar is there, 0 to 1.
    FromAfar(f32),
    /// What stands around the place that is looked at is still coming.
    Near,
    /// All that is wanted is there.
    Done,
}

/// The textures of one place by their names.
type Named = HashMap<String, Skin>;

/// What has become of a set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Standing
{
    #[default]
    Left,
    Taken,
    /// It is there, and takes so many bytes.
    There(usize),
}

/// What the readers agree on.
struct Agreed
{
    /// What stands around this place is wanted first, and what is no farther than this.
    focus: ([f32; 2], f32),
    sets: Vec<Standing>,
    /// So many readers have nothing to do.
    resting: usize,
}

struct Work
{
    world: Arc<World>,
    plan: Arc<Plan>,
    parts: Arc<dyn WorldParts>,
    heights: Arc<Heights>,
    /// Where each body stands, by its number.
    standing: BTreeMap<u32, Vec<Placed>>,
    textures: Mutex<HashMap<String, Arc<OnceLock<Named>>>>,
    shelf: Mutex<ShelfOfPages>,
    agreed: Mutex<Agreed>,
    has_changed: Condvar,
    readers: usize,
    /// How much of what comes and goes may be there.
    most: usize,
    is_over: AtomicBool,
    lasting_done: AtomicUsize,
    failure: Mutex<Option<String>>,
}

/// The reading of one world. It ends when this is dropped.
pub struct Loading
{
    work: Arc<Work>,
    pub(crate) ready: Receiver<Ready>,
}

/// What a reader does next.
#[derive(Debug, PartialEq, Eq)]
enum Turn
{
    Read(usize),
    /// Let this set go, and ask again.
    LetGo(usize),
    Rest,
}

/// Leave out the triangles that reach far beyond the ball around their model. A few pieces of
/// a city have corners that belong to a movement, and would lie across half of the town.
fn keep_within(shape: &mut Shape, model: Option<&Model>)
{
    let Some(model) = model else
    {
        return;
    };
    let most = model.reach * BEYOND.0 + BEYOND.1;
    let is_within = |[x, y, z]: [f32; 3]| {
        let [a, b, c] = model.middle;
        let (aside, ahead, up) = (x - a, y - b, z - c);
        return aside * aside + ahead * ahead + up * up <= most * most;
    };
    let mut faces = std::mem::take(&mut shape.faces);
    faces.retain(|face| return places_of(shape, face).is_some_and(|places| return places.into_iter().all(is_within)));
    shape.faces = faces;
}

fn locked<T>(what: &Mutex<T>) -> MutexGuard<'_, T>
{
    return what.lock().unwrap_or_else(PoisonError::into_inner);
}

/// A plain white texture for what has none.
fn white() -> PackedTexture
{
    return PackedTexture { name: String::new(), width: 4, height: 4, form: PixelForm::Bgra, is_open: false, sizes: vec![vec![u8::MAX; 64]] };
}

impl Loading
{
    /// Begin to read around a place, with so many threads. `heights` learns how high things
    /// are, and `tell` is called whenever there is something new.
    pub(crate) fn begin(world: &Arc<World>, plan: &Arc<Plan>, parts: Arc<dyn WorldParts>, heights: &Arc<Heights>, (focus, threads): ([f32; 2], usize), tell: impl Fn() + Clone + Send + 'static) -> Self
    {
        return Self::with_room(world, plan, parts, heights, (focus, threads, MOST_BYTES), tell);
    }

    fn with_room(world: &Arc<World>, plan: &Arc<Plan>, parts: Arc<dyn WorldParts>, heights: &Arc<Heights>, (focus, threads, most): ([f32; 2], usize, usize), tell: impl Fn() + Clone + Send + 'static) -> Self
    {
        let mut standing: BTreeMap<u32, Vec<Placed>> = BTreeMap::new();
        for thing in &plan.things
        {
            standing.entry(thing.body).or_default().push(thing.placed);
        }
        let readers = threads.max(1);
        let work = Arc::new(Work {
            world: Arc::clone(world),
            plan: Arc::clone(plan),
            parts,
            heights: Arc::clone(heights),
            standing,
            textures: Mutex::default(),
            shelf: Mutex::default(),
            agreed: Mutex::new(Agreed { focus: (focus, f32::MAX), sets: vec![Standing::Left; plan.sets.len()], resting: 0 }),
            has_changed: Condvar::new(),
            readers,
            most,
            is_over: AtomicBool::new(false),
            lasting_done: AtomicUsize::new(0),
            failure: Mutex::default(),
        });
        let (sender, ready) = sync_channel(WAITING);
        for _ in 0..readers
        {
            let (work, sender, tell) = (Arc::clone(&work), sender.clone(), tell.clone());
            std::thread::spawn(move || {
                // It ends when nobody takes anything any more, or it is told so.
                while work.go_on(&sender, &tell).is_some() {}
            });
        }
        return Self { work, ready };
    }

    /// What stands around this place is wanted first from now on, and nothing that is farther
    /// away than `reach`.
    pub(crate) fn look_at(&self, place: [f32; 2], reach: f32)
    {
        let mut agreed = locked(&self.work.agreed);
        let ([x, y], before) = agreed.focus;
        let is_same = (x - place[0]).hypot(y - place[1]) < 1.0 && before.total_cmp(&reach).is_eq();
        if !is_same
        {
            agreed.focus = (place, reach);
            drop(agreed);
            self.work.has_changed.notify_all();
        }
    }

    #[must_use]
    pub fn progress(&self) -> Progress
    {
        let lasting = self.work.plan.sets.iter().filter(|set| return set.is_lasting).count();
        let done = self.work.lasting_done.load(Ordering::Relaxed);
        if done < lasting
        {
            // cast: allow a world has some thousand sets
            return Progress::FromAfar(done as f32 / lasting as f32);
        }
        return if locked(&self.work.agreed).resting >= self.work.readers { Progress::Done } else { Progress::Near };
    }

    /// Why something could not be read, the first time that happened.
    #[must_use]
    pub fn failure(&self) -> Option<String>
    {
        return locked(&self.work.failure).clone();
    }
}

impl Drop for Loading
{
    fn drop(&mut self)
    {
        self.work.is_over.store(true, Ordering::Relaxed);
        self.work.has_changed.notify_all();
    }
}

impl Set
{
    fn distance(&self, [x, y]: [f32; 2]) -> f32
    {
        return self.places.iter().map(|[a, b]| return (a - x).hypot(b - y)).fold(f32::MAX, f32::min);
    }
}

impl Agreed
{
    /// What is to be done next, with so much room for what comes and goes.
    fn next(&self, sets: &[Set], most: usize) -> Turn
    {
        let (focus, reach) = self.focus;
        let of = |standing: fn(&Standing) -> bool, is_lasting: bool| {
            let those = sets.iter().zip(&self.sets).enumerate().filter(move |(_, (set, own))| return standing(own) && set.is_lasting == is_lasting);
            return those.map(|(number, (set, _))| return (set.distance(focus), number));
        };
        let nearest = |one: &(f32, usize), other: &(f32, usize)| return one.0.total_cmp(&other.0);
        let is_left = |own: &Standing| return *own == Standing::Left;
        if let Some((_, number)) = of(is_left, true).min_by(nearest)
        {
            return Turn::Read(number);
        }
        let Some((distance, number)) = of(is_left, false).min_by(nearest).filter(|(distance, _)| return *distance <= reach) else
        {
            return Turn::Rest;
        };
        let used: usize = self.sets.iter().zip(sets).filter(|(_, set)| return !set.is_lasting).map(|(own, _)| return if let Standing::There(bytes) = own { *bytes } else { 0 }).sum();
        if used < most
        {
            return Turn::Read(number);
        }
        let farthest = of(|own| return matches!(own, Standing::There(_)), false).max_by(nearest);
        return match farthest
        {
            Some((far, gone)) if distance < far * NEARER.0 - NEARER.1 => Turn::LetGo(gone),
            _ => Turn::Rest,
        };
    }
}

impl Work
{
    /// Do what is next. Nothing when it is over.
    fn go_on(&self, sender: &SyncSender<Ready>, tell: &impl Fn()) -> Option<()>
    {
        if self.is_over.load(Ordering::Relaxed)
        {
            return None;
        }
        let mut agreed = locked(&self.agreed);
        let turn = agreed.next(&self.plan.sets, self.most);
        let (number, becomes) = match turn
        {
            Turn::Read(number) => (number, Standing::Taken),
            Turn::LetGo(number) => (number, Standing::Left),
            Turn::Rest =>
            {
                agreed.resting = agreed.resting.saturating_add(1);
                if agreed.resting == self.readers
                {
                    tell();
                }
                let (mut agreed, _) = self.has_changed.wait_timeout(agreed, REST).unwrap_or_else(PoisonError::into_inner);
                agreed.resting = agreed.resting.saturating_sub(1);
                return Some(());
            }
        };
        if let Some(own) = agreed.sets.get_mut(number)
        {
            *own = becomes;
        }
        drop(agreed);
        let set = self.plan.sets.get(number)?;
        if becomes == Standing::Left
        {
            sender.send(Ready::Gone(set.bodies.clone())).ok()?;
            return Some(());
        }
        let bytes = self.read(set, sender, tell)?;
        if let Some(own) = locked(&self.agreed).sets.get_mut(number)
        {
            *own = Standing::There(bytes);
        }
        if set.is_lasting
        {
            self.lasting_done.fetch_add(1, Ordering::Relaxed);
        }
        tell();
        return Some(());
    }

    /// Read a set and hand it over. Returns how many bytes its shapes take, and nothing when
    /// nobody takes them any more.
    fn read(&self, set: &Set, sender: &SyncSender<Ready>, tell: &impl Fn()) -> Option<usize>
    {
        let places: Vec<Arc<OnceLock<Named>>> = set.textures.split(' ').filter(|place| return !place.is_empty()).map(|place| return self.textures_of(place, sender)).collect();
        let plain = self.named(vec![white()], sender).into_values().next()?;
        let mut bytes = 0_usize;
        for numbers in set.bodies.chunks(AT_A_TIME)
        {
            if self.is_over.load(Ordering::Relaxed)
            {
                return None;
            }
            let bodies: Vec<(u32, &Body)> = numbers.iter().filter_map(|number| return Some((*number, self.plan.bodies.get(usize::try_from(*number).ok()?)?))).collect();
            let mut meshes = Vec::with_capacity(bodies.len());
            for ((number, _), mut shape) in bodies.iter().zip(self.shapes_of(&bodies))
            {
                let own = self.named(std::mem::take(&mut shape.textures), sender);
                let skins: Vec<Skin> = shape
                    .surfaces
                    .iter()
                    .map(|surface| {
                        let elsewhere = || return places.iter().find_map(|place| return place.get()?.get(&surface.texture));
                        return own.get(&surface.texture).or_else(elsewhere).copied().unwrap_or(plain);
                    })
                    .collect();
                self.cover_ground(*number, &shape, &skins);
                meshes.push((*number, Mesh::of(&shape, &skins)));
            }
            let packed = Packed::of(meshes);
            bytes = bytes.saturating_add(packed.bytes.len());
            sender.send(Ready::Bodies(packed)).ok()?;
            tell();
        }
        return Some(bytes);
    }

    fn model(&self, number: u32) -> Option<&Model>
    {
        return self.world.models.get(usize::try_from(number).ok()?);
    }

    /// The shapes of some bodies, each put together from its pieces.
    fn shapes_of(&self, bodies: &[(u32, &Body)]) -> Vec<Shape>
    {
        let least = bodies.first().map_or(0.0, |(_, body)| return body.least);
        let pieces: Vec<(usize, u32, Option<Placed>)> = bodies.iter().enumerate().flat_map(|(at, (_, body))| return body.pieces.iter().map(move |(model, placed)| return (at, *model, *placed))).collect();
        let name = |model: u32| return self.model(model).map_or("", |model| return model.shape.as_str());
        let names: Vec<&str> = pieces.iter().map(|(_, model, _)| return name(*model)).collect();
        let mut shapes = vec![Shape::default(); bodies.len()];
        let mut read = 0_usize;
        while let Some(left) = names.get(read..).filter(|left| return !left.is_empty())
        {
            let some = self.parts.shapes(left, least).unwrap_or_else(|reason| {
                locked(&self.failure).get_or_insert(reason);
                return Vec::new();
            });
            if some.is_empty() || self.is_over.load(Ordering::Relaxed)
            {
                break;
            }
            for (mut shape, (at, model, placed)) in some.into_iter().zip(pieces.iter().skip(read))
            {
                if let Some(placed) = placed
                {
                    keep_within(&mut shape, self.model(*model));
                    for place in &mut shape.places
                    {
                        *place = placed.in_world(*place);
                    }
                }
                read = read.saturating_add(1);
                if let Some(whole) = shapes.get_mut(*at)
                {
                    whole.add(shape);
                }
            }
        }
        return shapes;
    }

    /// The textures of a place, read by whoever needs them first.
    fn textures_of(&self, place: &str, sender: &SyncSender<Ready>) -> Arc<OnceLock<Named>>
    {
        let slot = Arc::clone(locked(&self.textures).entry(place.to_string()).or_default());
        slot.get_or_init(|| {
            let textures = self.parts.textures(&[place]).unwrap_or_else(|reason| {
                locked(&self.failure).get_or_insert(reason);
                return Vec::new();
            });
            return self.named(textures.into_iter().flatten().collect(), sender);
        });
        return slot;
    }

    /// Give each texture its place, and hand over the new ones.
    fn named(&self, textures: Vec<PackedTexture>, sender: &SyncSender<Ready>) -> Named
    {
        let mut named = Named::new();
        for texture in textures
        {
            let name = texture.name.clone();
            let Some(texture) = Prepared::of(texture) else
            {
                continue;
            };
            let clear = texture.clear;
            let (slot, page) = {
                let mut shelf = locked(&self.shelf);
                let (slot, is_new) = shelf.place(&texture);
                (slot, shelf.page(slot.page).filter(|_| return is_new))
            };
            if let Some(page) = page
            {
                // Nobody takes it any more when this fails, and the next model says so.
                let _ = sender.send(Ready::Texture { slot, page, texture });
            }
            named.entry(name).or_insert(Skin { slot, clear });
        }
        return named;
    }

    /// Tell the ground how high this body is wherever it stands. Leaves are no ground.
    fn cover_ground(&self, number: u32, shape: &Shape, skins: &[Skin])
    {
        let solid: Vec<[[f32; 3]; 3]> = shape
            .faces
            .iter()
            .filter(|face| return at(skins, face.surface).is_some_and(|skin| return cover_of(shape, face, skin) == Cover::Solid))
            .filter_map(|face| return places_of(shape, face))
            .collect();
        for placed in self.standing.get(&number).into_iter().flatten()
        {
            for corners in &solid
            {
                self.heights.cover(corners.map(|corner| return placed.in_world(corner)));
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use sa_mod_manager_world_scene::{Face, Surface};
    use std::time::Instant;

    /// Every shape is a square of ten by ten metres with the texture "wall". Two come at once.
    struct Plain;

    impl WorldParts for Plain
    {
        fn shapes(&self, names: &[&str], _: f32) -> Result<Vec<Shape>, String>
        {
            if names.contains(&"torn")
            {
                return Err("the archive is torn".to_string());
            }
            let shape = Shape {
                places: vec![[-5.0, -5.0, 2.0], [5.0, -5.0, 2.0], [5.0, 5.0, 2.0], [-5.0, 5.0, 2.0]],
                on_texture: vec![[0.0; 2]; 4],
                light: vec![[255; 4]; 4],
                surfaces: vec![Surface { texture: "wall".to_string(), color: [255; 4], is_solid: false }],
                faces: vec![Face { corners: [0, 1, 2], surface: 0 }, Face { corners: [0, 2, 3], surface: 0 }],
                textures: Vec::new(),
            };
            return Ok(vec![shape; names.len().min(2)]);
        }

        fn textures(&self, places: &[&str]) -> Result<Vec<Vec<PackedTexture>>, String>
        {
            let wall = PackedTexture { name: "wall".to_string(), sizes: vec![vec![7; 64]], ..white() };
            return Ok(places.iter().map(|_| return vec![wall.clone()]).collect());
        }
    }

    /// Each shape stands at one place and has textures of its own. The last is a simple one.
    fn street(shapes: &[(&str, f32)]) -> World
    {
        let model = |name: &str| return Model { shape: name.to_string(), textures: format!("set-{name}"), reach: 8.0, ..Model::default() };
        let placed = |(number, (_, x)): (u32, &(&str, f32))| return Placed { model: number, place: [*x, 0.0, 10.0], turn: [0.0, 0.0, 0.0, 1.0] };
        let mut placed: Vec<Placed> = (0..).zip(shapes).map(placed).collect();
        let far = vec![placed.pop().expect("one is far")];
        return World { models: shapes.iter().map(|(name, _)| return model(name)).collect(), placed, far, ..World::default() };
    }

    struct Read
    {
        loading: Loading,
        heights: Arc<Heights>,
        /// The bodies in the order in which they came.
        came: Vec<u32>,
        gone: Vec<u32>,
        textures: usize,
    }

    impl Read
    {
        fn begin(world: World, most: usize) -> Self
        {
            let heights = Arc::new(Heights::over([0.0, -50.0], [2000.0, 50.0]));
            let (world, plan) = { let plan = Plan::of(&world); (Arc::new(world), Arc::new(plan)) };
            let loading = Loading::with_room(&world, &plan, Arc::new(Plain), &heights, ([1000.0, 0.0], 1, most), || {});
            return Self { loading, heights, came: Vec::new(), gone: Vec::new(), textures: 0 };
        }

        /// Take what comes until there is nothing left to read.
        fn wait(&mut self)
        {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(20)
            {
                match self.loading.ready.recv_timeout(Duration::from_millis(20))
                {
                    Ok(Ready::Bodies(packed)) => self.came.extend(packed.bodies.iter().map(|body| return body.number)),
                    Ok(Ready::Gone(bodies)) => self.gone.extend(bodies),
                    Ok(Ready::Texture { .. }) => self.textures += 1,
                    Err(_) if self.loading.progress() == Progress::Done => return,
                    Err(_) => {}
                }
            }
            panic!("it never came to an end");
        }
    }

    #[test]
    fn what_is_seen_from_afar_comes_first_and_then_what_is_near()
    {
        let mut read = Read::begin(street(&[("a", 100.0), ("b", 1000.0), ("c", 1600.0), ("afar", 0.0)]), usize::MAX);
        read.wait();
        assert_eq!((read.came, read.gone, read.textures), (vec![3, 1, 2, 0], Vec::new(), 2), "the wall and the white one come once each");
        assert!(read.loading.failure().is_none());
        assert!(read.heights.at([1000.0, 0.0]).is_some_and(|height| return (height - 12.0).abs() < 0.1));
    }

    #[test]
    fn without_room_what_is_far_goes_when_somebody_looks_elsewhere()
    {
        // One of them is too much already, so there is room for one.
        let mut read = Read::begin(street(&[("a", 100.0), ("b", 1000.0), ("c", 1600.0), ("afar", 0.0)]), 1);
        read.wait();
        assert_eq!((read.came.as_slice(), read.gone.as_slice()), ([3, 1].as_slice(), [].as_slice()));
        read.loading.look_at([90.0, 0.0], f32::MAX);
        std::thread::sleep(REST);
        read.wait();
        assert_eq!((read.came.as_slice(), read.gone.as_slice()), ([3, 1, 0].as_slice(), [1].as_slice()), "what is seen from afar stays");
    }

    #[test]
    fn nothing_is_read_that_is_too_far_to_be_made_out()
    {
        let world = street(&[("a", 100.0), ("b", 1000.0), ("afar", 0.0)]);
        let (sets, focus) = (Plan::of(&world).sets, ([1000.0, 0.0], 300.0));
        let there = |set: &Set| return if set.is_lasting || set.textures == "set-b" { Standing::There(5) } else { Standing::Left };
        let agreed = Agreed { focus, sets: sets.iter().map(there).collect(), resting: 0 };
        assert_eq!(agreed.next(&sets, usize::MAX), Turn::Rest);
        let farther = Agreed { focus: (focus.0, 1000.0), ..agreed };
        assert!(matches!(farther.next(&sets, usize::MAX), Turn::Read(_)));
    }

    #[test]
    fn the_pieces_of_a_block_come_as_one_however_they_are_handed_over()
    {
        let mut world = street(&[("a", 1000.0), ("b", 1010.0), ("c", 1020.0), ("afar", 0.0)]);
        world.far.clear();
        for model in &mut world.models
        {
            model.textures = "city".to_string();
        }
        let mut read = Read::begin(world, usize::MAX);
        read.wait();
        assert_eq!(read.came, [1, 0], "its simple version first");
        assert!(read.heights.at([1020.0, 0.0]).is_some_and(|height| return (height - 12.0).abs() < 0.1), "the third piece came with the second portion");
    }

    #[test]
    fn a_corner_far_away_from_its_piece_leaves_its_triangle_out()
    {
        let shape = Plain.shapes(&["a"], 0.0).expect("it can be read").remove(0);
        let mut torn = Shape { places: vec![[-5.0, -5.0, 2.0], [5.0, -5.0, 2.0], [5.0, 5.0, 2.0], [900.0, 5.0, 2.0]], ..shape };
        keep_within(&mut torn, Some(&Model { reach: 8.0, ..Model::default() }));
        assert_eq!(torn.faces.iter().map(|face| return face.corners).collect::<Vec<_>>(), [[0, 1, 2]]);
    }

    #[test]
    fn what_cannot_be_read_is_said_and_the_rest_still_comes()
    {
        let mut read = Read::begin(street(&[("torn", 1000.0), ("b", 1200.0), ("afar", 0.0)]), usize::MAX);
        read.wait();
        assert_eq!(read.came, [2, 1], "what could not be read has no triangle");
        assert_eq!(read.loading.failure().as_deref(), Some("the archive is torn"));
    }
}
