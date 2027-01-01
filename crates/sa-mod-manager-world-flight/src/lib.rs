//! The world of a game in three dimensions. What stands in it comes from the game's own files
//! through [`WorldParts`], a set of shapes and textures after the other, those around the
//! place that is looked at first. The graphics card draws it for a camera that can go
//! anywhere, and the heights of the ground say where something on the map lies in it.

mod camera;
mod choice;
mod drawing;
mod ground_paint;
mod heights;
mod levels;
mod loading;
mod mesh;
mod packed;
mod plan;
mod scene;
mod shelf_of_pages;
mod simpler;
mod small_sizes;
mod textures;
mod water;

pub use self::camera::{Camera, LEAST_TILT, MOST_TILT, Seen};
pub use self::drawing::{Drawing, StillPicture, Strip, can_draw, wanted_features};
pub use self::ground_paint::GroundPaint;
pub use self::heights::Heights;
pub use self::loading::{Loading, Progress, WorldParts};
pub use self::scene::Scene;
/// What a world is made of, for whoever hands one over.
pub use sa_mod_manager_world_scene::{PackedTexture, Shape, Sky, Weather, World};
