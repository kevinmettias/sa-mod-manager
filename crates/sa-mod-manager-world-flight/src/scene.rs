//! A world that is ready to be read and drawn.

use std::sync::Arc;

use sa_mod_manager_world_scene::World;

use crate::heights::Heights;
use crate::loading::{Loading, WorldParts};
use crate::plan::Plan;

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

    /// Begin to read what stands in it, with so many threads and around a place. `heights`
    /// learns how high things are, and `tell` is called whenever there is something new.
    pub fn read(&self, parts: Arc<dyn WorldParts>, heights: &Arc<Heights>, around: ([f32; 2], usize), tell: impl Fn() + Clone + Send + 'static) -> Loading
    {
        return Loading::begin(&self.world, &self.plan, parts, heights, around, tell);
    }
}
