//! A world that is ready to be read and drawn.

use std::sync::Arc;

use sa_mod_manager_world_scene::World;

use crate::heights::Heights;
use crate::loading::{Loading, WorldParts};
use crate::plan::Plan;
use crate::drawing::corners_of;
use crate::water::{level_at, level_of_sea};

pub struct Scene
{
    pub(crate) world: Arc<World>,
    pub(crate) plan: Arc<Plan>,
}

impl Scene
{
    #[must_use]
    pub fn of(world: World) -> Self
    {
        return Self { plan: Arc::new(Plan::of(&world)), world: Arc::new(world) };
    }

    /// How high the sea is. A game can have its streets below nought and its sea lower still.
    #[must_use]
    pub fn sea_level(&self) -> f32
    {
        return level_of_sea(&self.world, corners_of(&self.world));
    }

    /// The height of the water that a place lies in, where the game has water there.
    #[must_use]
    pub fn water_over(&self, [x, y, height]: [f32; 3]) -> Option<f32>
    {
        let levels = self.world.water.iter().filter_map(|face| return level_at(&face.corners, [x, y]));
        return levels.filter(|level| return *level > height).max_by(f32::total_cmp);
    }

    /// Begin to read what stands in it, with so many threads and around a place. `heights`
    /// learns how high things are, and `tell` is called whenever there is something new.
    pub fn read(&self, parts: Arc<dyn WorldParts>, heights: &Arc<Heights>, around: ([f32; 2], usize), tell: impl Fn() + Clone + Send + 'static) -> Loading
    {
        return Loading::begin(&self.world, &self.plan, parts, heights, around, tell);
    }
}
