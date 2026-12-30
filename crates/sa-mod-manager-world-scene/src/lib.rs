//! The world of a game, in no game's own form: which things stand where and how they
//! are turned, the shape of each, and the textures on it. A package's module reads them
//! out of the game's files and hands them over as bytes; the program paints them.
//!
//! A world is far larger than what one looks at, so it comes in three steps: the list
//! of everything first, then the shapes and the textures of what is near.

mod bytes;
mod shape;
mod sky;
#[cfg(test)]
mod tests;
mod texture;
mod world;

pub use self::shape::{Face, Shape, Surface};
pub use self::sky::{Sky, Weather};
pub use self::texture::{PackedTexture, PixelForm};
pub use self::world::{Model, Placed, WaterFace, World};
