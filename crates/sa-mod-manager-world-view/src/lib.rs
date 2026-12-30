//! The world of a game as a satellite would see it: from straight above, in the light of
//! an afternoon, with the shadows things throw and the ground showing through shallow
//! water. Any part of it can be painted at any size, so what is far away is painted once
//! and what is close by when somebody looks at it.

mod area;
mod light;
mod samples;
mod skin;
mod solid;
mod spans;
#[cfg(test)]
mod tests;
mod view;

pub use self::area::Area;
pub use self::skin::Skin;
pub use self::solid::{Look, Solid};
pub use self::view::{Solids, paint, paint_in};
